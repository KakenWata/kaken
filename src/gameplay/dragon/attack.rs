//! ドラゴン攻撃の実体（[P0-1]）。
//!
//! [C1] の原則どおり「挙動」と「見た目」を分離してある:
//!
//! * 挙動 : `DragonBehavior` の状態機械（Idle → Telegraph → Attack → Recover）と
//!          `AttackPattern` の秒数データ。アニメーション長は一切埋め込まない。
//! * 実体 : 攻撃の瞬間に **このモジュールが攻撃エンティティを spawn する**
//!          （ドラゴンのメッシュ自身には判定を持たせない）。よって未リギングでも成立する。
//! * 表現 : 現状はプレースホルダ（発光球・地面マーカー・点滅・サウンド）。
//!          リギング後は RiggedAnimator に差し替えるだけで、
//!          `DragonAct` を介しているためこのファイルの生成ロジックは変更不要。
//!
//! 攻撃の種類ごとの実体:
//!
//! | DragonAct  | 実体                                                        | ダメージ源                        |
//! |------------|-------------------------------------------------------------|-----------------------------------|
//! | Breath     | プレイヤーへ飛ぶ炎弾（前方へ直進）                          | `damage` = `BREATH_DAMAGE`(30)    |
//! | Charge     | 突進中のボディに追従するゾーン                              | `damage` = `CHARGE_DAMAGE`(40)    |
//! | TailSweep  | ロック位置方向へ寄せた扇状の静止ゾーン                      | `damage` = `TAIL_SWEEP_DAMAGE`(25)|
//! | Bite       | ドラゴン足元からロック方向への近接静止ゾーン                | `damage` = `BITE_DAMAGE`(35)      |
//! | Swoop      | ドラゴン自体が弧を描いて飛び、着地点で範囲ダメージ          | `damage` = `SWOOP_DAMAGE`(45)     |
//!
//! **照準の固定**: 全アクションともテレグラフ開始時にプレイヤー位置を
//! `DragonActCues.locked_target` へ固定し、予兆マーカー・攻撃の向き・
//! ゾーン配置はその値だけを使う。テレグラフ中にプレイヤーが動けば
//! 攻撃は空振りする（ホーミングしない＝回避可能性の担保）。
//!
//! ダメージの適用は `character/damage.rs::damage_detection` の1箇所に集約されている。
//! ここは `Character.damage_detection_total` に加算するだけ（[B5] の運用ルール 4）。

use super::{
    DragonAct, DragonActCues, DragonBehavior, DragonBehaviorState, DragonSpawnIntro, TelegraphKind,
};
use crate::gameplay::character::Character;
use crate::gameplay::character::damage::{AttackHits, Team, apply_zone_damage_with_source};
use crate::gameplay::player::animation::collect_descendants;
use crate::gameplay::run_stats::RunStats;
use crate::gameplay::sound::{
    play_combat_wind_cut, play_dragon_breath, play_dragon_fire, play_dragon_footstep,
    play_dragon_roar, play_sword_swing,
};
use crate::gameplay::{Dragon, GameplayEntity, PauseMenuState, Player};
use avian3d::prelude::{Position, SpatialQuery, SpatialQueryFilter};
use bevy::prelude::*;

// ============================================================================
// 攻撃の数値（根拠コメント付き・[C6]）
// ============================================================================

/// 炎弾の見た目／ヒット半径。弾の見た目と判定を一致させる。
pub const BREATH_HIT_RADIUS: f32 = 2.0;

/// 炎弾を口（頭ボーン）から進行方向へ離す距離。
/// 弾は半径 `BREATH_HIT_RADIUS` の球なので、頭のメッシュを
/// 内側から突き抜けない程度に前へ出す。
pub const BREATH_MUZZLE_FORWARD: f32 = 3.0;

/// 口から吐き出す火炎ブラスト（honoo_layers.glb ベースの
/// シェーダー近似メッシュ）のスケール。
/// この値で約6 units の火炎塊になる。
pub const DRAGON_FIRE_SCALE: f32 = 3.0;

/// 火炎ブラストの飛翔速度 [m/s]。
/// プレイヤーへ向かって放たれる。大きな火炎塊が画面に残るよう
/// 見た目の大きさに対して控えめな速度にしている。
pub const DRAGON_FIRE_SPEED: f32 = 16.0;

/// キャプチャ動画で火球を大きく見せるためのビジュアル倍率
/// （`KAKEN_BREATH_SCALE`、既定1.0）。ヒット判定には影響しない。
fn breath_visual_scale_mult() -> f32 {
    static MULT: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *MULT.get_or_init(|| {
        std::env::var("KAKEN_BREATH_SCALE")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(1.0)
    })
}

/// キャプチャ動画で火球の飛翔を遅くする倍率
/// （`KAKEN_BREATH_SPEED`、既定1.0）。ダメージ・射程は変えない。
fn breath_speed_mult() -> f32 {
    static MULT: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *MULT.get_or_init(|| {
        std::env::var("KAKEN_BREATH_SPEED")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(1.0)
    })
}

/// ドラゴンが口から吐く火炎ブラストの一時エンティティ。
/// 見た目は `fx::flame` のシェーダー近似メッシュ3層
/// （honoo_layers.glb の炎板＋flame.wgsl）。
/// `duration` 経過で消える。ダメージ判定は DragonAttack が担う。
#[derive(Component)]
pub(crate) struct DragonFireBlast {
    pub elapsed: f32,
    pub duration: f32,
}

/// 頭ボーンが見つからない場合の発射高さフォールバック。
/// ドラゴン原点（足元）からの高さ[m]。
const BREATH_HEAD_HEIGHT_FALLBACK: f32 = 7.0;

/// 突進ゾーンのヒット半径。ドラゴンの胴体幅（見た目スケールで概ね4〜6）の半分＋余裕。
pub const CHARGE_HIT_RADIUS: f32 = 3.5;

/// 突進でドラゴンが前方へ移動する最大距離。移動は `sin` カーブで往復するので
/// 必ず元の位置に戻る（戻り忘れによる位置ずれを構造的に防ぐ）。
pub const CHARGE_LUNGE_DISTANCE: f32 = 10.0;

/// 地上攻撃ゾーンの高さに使う「ドラゴンの脚」フォールバック値。
///
/// ドラゴンの見た目メッシュは GLB のスキン済みバインドポーズで
/// entity 原点の高さに足元がある（GLB アクセサリとボーン行列から算出）。
/// そのため原点は足元すれすれ（この値分だけ浮かせる）の高さに置く。
/// 実機での微調整は環境変数 `KAKEN_DRAGON_FEET_OFFSET` で上書きできる
/// （`dragon_feet_offset()` を参照）。
pub const DRAGON_FEET_OFFSET: f32 = 0.05;

/// ドラゴン原点から足元までの距離[ m ]。
/// 既定は [`DRAGON_FEET_OFFSET`]。環境変数 `KAKEN_DRAGON_FEET_OFFSET`
/// が有限の f32 として解釈できればそちらを優先する（実機調整用）。
pub fn dragon_feet_offset() -> f32 {
    static OVERRIDE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *OVERRIDE.get_or_init(|| {
        std::env::var("KAKEN_DRAGON_FEET_OFFSET")
            .ok()
            .and_then(|value| value.trim().parse::<f32>().ok())
            .filter(|value| value.is_finite())
            .unwrap_or(DRAGON_FEET_OFFSET)
    })
}

/// 予兆マーカーの地面からの浮かせ量（Zファイティング回避）。
/// 小さくしすぎるとちらつくため 0.03 が下限目安。
pub const TELEGRAPH_MARKER_LIFT: f32 = 0.03;

/// 地面吸着プローブを開始する高さ（現在Yからの上方向オフセット）。
const GROUND_PROBE_UP: f32 = 3.0;
/// 地面吸着プローブの最大距離。
const GROUND_PROBE_DISTANCE: f32 = 80.0;
/// 地面に接する表示物（攻撃ゾーン・予兆マーカー）の地面からの浮かせ量。
/// Zファイティング回避のため 0 にはしない（TELEGRAPH_MARKER_LIFT と同値）。
const GROUND_SURFACE_LIFT: f32 = TELEGRAPH_MARKER_LIFT;

/// Bite（噛みつき）の判定半径。
pub const BITE_HIT_RADIUS: f32 = 3.0;
/// Bite のゾーンをドラゴン足元からプレイヤー方向へ置く最大距離。
/// これより遠い対象は「届かない」として手前にクランプする。
pub const BITE_REACH: f32 = 5.0;
/// TailSweep のゾーン中心をプレイヤー方向へ寄せる最大割合（range に対する比）。
/// ドラゴン足元固定だと遠距離のプレイヤーに当たらず「薙いでいない」ため、
/// ロック位置方向へこの割合まで中心を寄せて扇状の脅威にする。
pub const TAIL_SWEEP_FORWARD_RATIO: f32 = 0.7;
/// Charge 予兆マーカーの帯の片側半径（命中半径＋余裕）。
pub const CHARGE_MARKER_HALF_WIDTH: f32 = CHARGE_HIT_RADIUS + 1.0;

// ============================================================================
// コンポーネント
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragonAttackKind {
    /// ブレス（炎弾）
    Breath,
    /// 突進（ボディアタック）
    Charge,
    /// 尻尾払い（足元の広範囲）
    TailSweep,
    /// 噛みつき（近接の短い予兆を持つ即応技）
    Bite,
}

impl DragonAttackKind {
    /// Silver Palace attack attribute: parryable (yellow telegraph)?
    /// `DragonAct::is_parryable` と同じ対応関係を保つ。
    pub fn is_parryable(self) -> bool {
        matches!(self, DragonAttackKind::TailSweep | DragonAttackKind::Bite)
    }

    /// Telegraph color classification, kept in sync with
    /// `DragonAct::telegraph_kind`.
    pub fn telegraph_kind(self) -> TelegraphKind {
        match self {
            DragonAttackKind::TailSweep | DragonAttackKind::Bite => TelegraphKind::Parryable,
            DragonAttackKind::Breath | DragonAttackKind::Charge => TelegraphKind::Interruptible,
        }
    }
}

/// ドラゴンの攻撃エンティティ。`AttackPattern` の数値をそのまま持つ。
#[derive(Component)]
pub struct DragonAttack {
    pub kind: DragonAttackKind,
    /// 生存時間 = `AttackPattern.attack_duration`。
    pub timer: Timer,
    pub hit_radius: f32,
    pub damage: i32,
    /// 1つの攻撃が敵1体に与えるヒットは1回だけ（[B5] の運用ルール 3）。
    pub hit: AttackHits,
    /// 炎弾などの移動速度。尻尾払いは零。
    pub velocity: Vec3,
    /// 発射地点（移動距離の上限判定に使う）。
    pub origin: Vec3,
    /// 移動できる最大距離（= `AttackPattern.range`）。
    pub max_travel: f32,
}

/// 予兆（テレグラフ）の地面マーカー。アニメーションに依存しない予兆表現。
#[derive(Component)]
pub struct TelegraphMarker {
    pub timer: Timer,
    /// ローカルX方向の半径。
    pub base_scale: f32,
    /// ローカルY方向への伸長率。1.0 で正円、>1 で帯状（Charge の経路表示用）。
    pub stretch: f32,
    /// Telegraph color class: Parryable pulses + glints, Interruptible
    /// shows blue, Unparryable stays static red.
    pub kind: TelegraphKind,
    /// 発動済みグリントの段階（0=未発動, 1=リード点, 2=直前フラッシュ）。
    pub glint_stage: u8,
    /// グリント第1段を発動する残り時間[秒]（攻撃開始のこの秒数前）。
    /// 技ごとに変わる（`parry_glint_lead_secs` 参照）。
    pub glint_lead_secs: f32,
}

/// パリィ可能予兆のタイミング表示用リング（地面マーカーとは別レイヤー）。
/// 外側から収束して「今押す」を示す。
#[derive(Component)]
pub struct TelegraphTimingRing {
    pub timer: Timer,
    pub start_scale: f32,
    pub end_scale: f32,
    pub base_z_scale: f32,
    pub kind: TelegraphKind,
}

/// パリィ可能予兆の外周をなぞるエネルギーリム。
/// 地面マーカーの 縁に沿って明滅し、収束タイミングリングと併せて
/// 「どこを・いつ合わせるか」を二重に読ませる補助レイヤー。
#[derive(Component)]
pub struct TelegraphEnergyRim {
    pub timer: Timer,
    /// マーカー半径（scale.x の基準値）。
    pub radius: f32,
    /// 帯状攻撃の伸縮率（scale.y 係数）。
    pub stretch: f32,
}

/// Lead time [seconds] before the attack release at which the FIRST
/// parryable glint fires (default; per-act overrides below).
/// Synced to the actual parryable impact window: the glint appears
/// right as the attack becomes live.
pub const PARRY_GLINT_LEAD_SECS: f32 = 0.35;

/// 直前フラッシュ・グリントの残り時間[秒]。
/// 第1段グリントからさらに攻撃開始が近づいた時点で2段目を出し、
/// 「今がパリィタイミング」を明確にする。
pub const PARRY_GLINT_FINAL_LEAD_SECS: f32 = 0.12;

/// テレグラフ終盤、攻撃発動のこの秒数前に剣の振り音を予告として鳴らす。
/// 予兆音（咆哮・ブレス等）とは別に「今まさに来る」を聴覚で示す層。
const DRAGON_ATTACK_CUE_LEAD_SECS: f32 = 0.30;

/// パリィ可能技ごとのグリント・リードタイム[秒]。
/// Bite/TailSweep とも音を聞いてからパリィ入力できるよう、
/// 予兆の早い段階で音を鳴らす。
/// それ以外の技は `PARRY_GLINT_LEAD_SECS` を使う。
fn parry_glint_lead_secs(act: DragonAct) -> f32 {
    match act {
        DragonAct::Bite => 0.45,
        DragonAct::TailSweep => 0.55,
        _ => PARRY_GLINT_LEAD_SECS,
    }
}

/// Telegraph/zone tint per color class (alpha applied by caller).
/// パリィ可能の地面表示は赤系に統一（ユーザー要望）。
/// パリィ可否の判別は収束タイミングリングとグリントが担う。
fn telegraph_color(kind: TelegraphKind) -> Color {
    match kind {
        TelegraphKind::Parryable => Color::srgba(1.0, 0.30, 0.16, 1.0),
        TelegraphKind::Unparryable => Color::srgba(1.0, 0.18, 0.12, 1.0),
        TelegraphKind::Interruptible => Color::srgba(0.35, 0.65, 1.0, 1.0),
    }
}

/// 突進中のドラゴンの移動（Behavior 側）。
///
/// `RigidBody::Static` のボディは avian が速度を無視するため、`LinearVelocity` では
/// 動かない（avian のドキュメント: 静的ボディは位置を直接書き換えて動かす）。
/// そこで Transform と avian の `Position` を毎フレーム直接書き換える。
#[derive(Component)]
pub struct DragonLunge {
    pub origin: Vec3,
    pub direction: Vec3,
    pub distance: f32,
    pub duration: f32,
    pub elapsed: f32,
}

/// 急降下（Swoop）中のドラゴンの飛行。
///
/// ロック地点へ向かって宙を弧を描いて飛び、着地時に範囲ダメージを与える。
/// 着地後はその場（プレイヤーに近い位置）に留まるため、
/// 「距離を詰めてくる」圧迫感のある接近技になる。
#[derive(Component)]
pub struct DragonSwoop {
    /// 離陸時のドラゴン原点。
    pub start: Vec3,
    /// 着地時のドラゴン原点（開始時と同じ高さ＝同じ地面を想定）。
    pub land: Vec3,
    /// 着地ダメージ判定の中心（地面高さ）。
    pub damage_center: Vec3,
    pub duration: f32,
    pub elapsed: f32,
    pub damage: i32,
    pub hit_radius: f32,
    /// 1つの急降下が敵1体に与えるヒットは1回だけ。
    pub hit: AttackHits,
    /// 着地ダメージとエフェクトを出したか。
    pub slammed: bool,
    /// 現在の正面ヨー角[rad]。`update_dragon_facing` は急降下中の
    /// ドラゴンをスキップするため、ヨーの追従はこのシステムが担う。
    /// 終了時にピッチ0・目標ヨーへ収束させ、姿勢の不連続を防ぐ。
    pub yaw: f32,
}

// ============================================================================
// 生成システム
// ============================================================================

/// Hero Core VFX event writer + asset readiness, grouped into one
/// `SystemParam` because `spawn_dragon_attacks` sits at Bevy's
/// 16-parameter system limit.
#[derive(bevy::ecs::system::SystemParam)]
pub struct DragonVfxParams<'w> {
    pub events: MessageWriter<'w, crate::vfx::bridge::StylizedVfxEvent>,
    pub assets: Option<Res<'w, crate::vfx::materials::VfxAssets>>,
}

/// 予兆と攻撃の実体を「アクションごとに1回」生成する。
///
/// `DragonActCues` を介して `DragonBehavior` の状態を受け取るだけなので、
/// アニメーション（RiggedAnimator）が入っても変更不要（[C1]）。
pub fn spawn_dragon_attacks(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    sound_assets: Option<Res<crate::gameplay::sound::SoundAssets>>,
    sound_settings: Option<Res<crate::gameplay::sound::SoundSettings>>,
    audio: Option<Res<bevy_kira_audio::Audio>>,
    flame_assets: Res<crate::gameplay::fx::flame::FlameAssets>,
    fx_assets: Option<Res<crate::gameplay::fx::particles::FxAssets>>,
    mut dragon_vfx: DragonVfxParams,
    settings: Option<Res<crate::menu::settings::GameSettings>>,
    pause_menu: Res<PauseMenuState>,
    player_query: Query<&Transform, (With<Player>, Without<Dragon>)>,
    mut dragon_query: Query<
        (Entity, &Transform, &DragonBehavior, &mut DragonActCues),
        (With<Dragon>, Without<DragonSpawnIntro>),
    >,
    // ブレスの発射位置を頭ボーンから取るための子孫走査用。
    children_query: Query<&Children>,
    named_transform_query: Query<(&Name, &GlobalTransform)>,
) {
    // ポーズ中は世界が止まる（[B3]）。
    if pause_menu.open {
        return;
    }

    // サウンド系はテスト環境でも動くよう Option で受け、
    // 3つ揃った時だけ鳴らす（presentation.rs と同じ方式）。
    macro_rules! sfx {
        ($play:expr) => {
            if let (Some(assets), Some(settings), Some(audio)) = (
                sound_assets.as_ref(),
                sound_settings.as_ref(),
                audio.as_ref(),
            ) {
                $play(assets, settings, audio);
            }
        };
    }

    let player_position = player_query.single().ok().map(|t| t.translation);

    for (entity, transform, behavior, mut cues) in dragon_query.iter_mut() {
        let origin = transform.translation;

        match behavior.state {
            DragonBehaviorState::Telegraph(act) => {
                if !cues.telegraph_done {
                    cues.telegraph_done = true;

                    // 全アクションでテレグラフ開始時のプレイヤー位置を固定する。
                    // 攻撃の照準・予兆マーカー・正面追従はこの値だけを使い、
                    // テレグラフ中にプレイヤーが動けば攻撃は空振りする
                    // （＝回避可能性の担保。ホーミングしない）。
                    cues.locked_target = player_position;
                    spawn_telegraph_marker(
                        &mut commands,
                        &mut meshes,
                        &mut materials,
                        act,
                        behavior,
                        origin,
                        cues.locked_target,
                    );
                    // 攻撃発生パーツ（頭・尾先端・脚など）に追従する
                    // 起点グロー。地面マーカーと寿命を揃える。
                    let mut glow_duration = behavior_telegraph_duration(behavior, act, 1.0);
                    if act == DragonAct::Breath {
                        glow_duration += super::BREATH_FIRE_DELAY;
                    }
                    super::origin_glow::spawn_attack_origin_glow(
                        &mut commands,
                        &mut meshes,
                        &mut materials,
                        entity,
                        act,
                        origin,
                        glow_duration,
                    );
                    // 予兆はアニメーション非依存の手段で出す（[C1]）: 地面マーカー＋音。
                    match act {
                        DragonAct::Breath => sfx!(play_dragon_breath),
                        DragonAct::Charge => {
                            // 突進直前は咆哮に地響きを重ねる。
                            sfx!(play_dragon_roar);
                            sfx!(play_dragon_footstep);
                        }
                        // 急降下：咆哮と風切り音を予兆にする。
                        DragonAct::Swoop => {
                            sfx!(play_dragon_roar);
                            sfx!(play_combat_wind_cut);
                        }
                        // 尻尾払いは足音（地響き）を予兆にする。
                        _ => sfx!(play_dragon_footstep),
                    }
                }

                // 攻撃発動の少し前に剣の振り音を重ね、
                // 「今まさに来る」を聴覚で予告する（視覚マーカーとは別層）。
                if !cues.attack_cue_done && behavior.state_timer <= DRAGON_ATTACK_CUE_LEAD_SECS {
                    cues.attack_cue_done = true;
                    sfx!(play_sword_swing);
                }
            }
            DragonBehaviorState::Attack(act) => {
                // ブレスは頭が着弾地点へ向ききるまで発射を遅らせる。
                // state_timer は attack_duration から減算されるため、
                // 経過時間 = attack_duration - state_timer で求める。
                // カスタムパターンで attack_duration が短い場合に備え、
                // 遅延は attack_duration の半分を上限とする。
                if act == DragonAct::Breath {
                    let duration =
                        behavior_attack_duration(behavior, act, super::BREATH_ATTACK_DURATION);
                    let delay = super::BREATH_FIRE_DELAY.min(duration * 0.5);
                    let elapsed = duration - behavior.state_timer;
                    if elapsed < delay {
                        continue;
                    }
                }

                if cues.attack_done {
                    continue;
                }
                cues.attack_done = true;

                // テレグラフで固定した位置を使う（ホーミングしない）。
                // テレグラフを経ずに攻撃が始まった場合のみ現在位置にフォールバック。
                let attack_player_position = cues.locked_target.or(player_position);

                if act == DragonAct::Swoop {
                    let (land_root, damage_center) = swoop_landing(origin, attack_player_position);
                    let duration = behavior_attack_duration(behavior, act, 1.1);
                    let forward = transform.rotation * Vec3::Z;
                    let yaw = forward.x.atan2(forward.z);
                    commands.entity(entity).insert(DragonSwoop {
                        start: origin,
                        land: land_root,
                        damage_center,
                        duration,
                        elapsed: 0.0,
                        damage: pattern_values(behavior, act).0,
                        hit_radius: super::SWOOP_HIT_RADIUS,
                        hit: AttackHits {
                            targets: Vec::new(),
                        },
                        slammed: false,
                        yaw,
                    });
                    sfx!(play_dragon_roar);
                    sfx!(play_combat_wind_cut);
                    continue;
                }

                // ブレスは口（頭ボーン）から発射する。
                // ボーンが取れない環境では原点+フォールバック高さを使う。
                let breath_origin = (act == DragonAct::Breath).then(|| {
                    dragon_head_position(entity, &children_query, &named_transform_query)
                        .unwrap_or(origin + Vec3::Y * BREATH_HEAD_HEIGHT_FALLBACK)
                });

                spawn_attack_entity(
                    &mut commands,
                    &asset_server,
                    &mut meshes,
                    &mut materials,
                    &flame_assets,
                    fx_assets.as_deref(),
                    &mut dragon_vfx.events,
                    dragon_vfx
                        .assets
                        .as_deref()
                        .is_some_and(|assets| assets.vat_fire_ready),
                    settings
                        .as_deref()
                        .map(|settings| settings.dragon_flame_method)
                        .unwrap_or_default(),
                    act,
                    behavior,
                    origin,
                    attack_player_position,
                    breath_origin,
                    settings
                        .as_deref()
                        .is_none_or(|s| s.fx_hit_particles_enabled),
                );

                match act {
                    DragonAct::Breath => sfx!(play_dragon_fire),
                    DragonAct::Charge => {
                        sfx!(play_dragon_footstep);
                        let direction =
                            lunge_direction(origin, cues.locked_target.or(player_position));
                        let duration = behavior_attack_duration(behavior, act, 1.5);
                        commands.entity(entity).insert(DragonLunge {
                            origin,
                            direction,
                            distance: CHARGE_LUNGE_DISTANCE,
                            duration,
                            elapsed: 0.0,
                        });
                    }
                    // 尻尾の風切り音。
                    _ => sfx!(play_combat_wind_cut),
                }
            }
            _ => {}
        }
    }
}

/// ドラゴンの頭ボーン（`head` / `head.*`）のワールド座標を返す。
/// ブレスの発射位置・頭の地中めり込み補正に使う。
/// ボーンが見つからなければ None（呼び出し側でフォールバックする）。
pub(crate) fn dragon_head_position(
    dragon: Entity,
    children_query: &Query<&Children>,
    named_transform_query: &Query<(&Name, &GlobalTransform)>,
) -> Option<Vec3> {
    let children = children_query.get(dragon).ok()?;
    let mut descendants = Vec::new();
    collect_descendants(children, children_query, &mut descendants);

    // "head" 完全一致を優先し、無ければ "head.*" の先頭を使う。
    let mut fallback = None;
    for entity in descendants {
        let Ok((name, global_transform)) = named_transform_query.get(entity) else {
            continue;
        };
        let name = name.as_str();
        if name == "head" {
            return Some(global_transform.translation());
        }
        if name.starts_with("head") && fallback.is_none() {
            fallback = Some(global_transform.translation());
        }
    }
    fallback
}

/// 突進の向き（水平）。プレイヤーがいなければドラゴンの -Z。
fn lunge_direction(origin: Vec3, player_position: Option<Vec3>) -> Vec3 {
    let Some(target) = player_position else {
        return Vec3::NEG_Z;
    };
    let to_target = Vec3::new(target.x - origin.x, 0.0, target.z - origin.z);
    to_target.normalize_or_zero()
}

/// 地上攻撃ゾーンの中心（[DRAGON_FEET_OFFSET] の説明を参照）。
fn ground_level_center(origin: Vec3, player_position: Option<Vec3>) -> Vec3 {
    let y = player_position
        .map(|target| target.y)
        .unwrap_or(origin.y - dragon_feet_offset());
    Vec3::new(origin.x, y, origin.z)
}

/// ドラゴンが突進方向に `max_dist` m 以内で壁に当たるか調べ、
/// ぶつかる前に止まれる距離を返す。壁がなければ `max_dist` を返す。
/// レイは原点より少し上（高さ 2m）から撃ち、足元や地面に当たらないようにする。
fn wall_safe_lunge_distance(
    spatial_query: &SpatialQuery,
    excluded: &[Entity],
    origin: Vec3,
    direction: Vec3,
    max_dist: f32,
) -> f32 {
    let filter = SpatialQueryFilter::from_excluded_entities(excluded.iter().copied());
    let ray_origin = origin + Vec3::Y * 2.0;
    if let Some(hit) = spatial_query.cast_ray(
        ray_origin,
        Dir3::new(direction).unwrap_or(Dir3::NEG_Z),
        max_dist,
        true,
        &filter,
    ) {
        // 壁の手前 1.5m で止まるよう距離をクランプ（衝突面に刺さらないよう）。
        (hit.distance - 1.5).max(0.1)
    } else {
        max_dist
    }
}

/// 指定XZの地面高さを真下へのレイで求める。
///
/// プレイヤー／ドラゴンの `Transform.y` はカプセル中心（足元より約0.5m上）
/// なので、そのままゾーンや予兆マーカーの高さに使うと表示物が宙に浮く。
/// ここで実際の地面を取り直して「地面に接する」見た目にする。
/// `from_y` の `GROUND_PROBE_UP` 上から `GROUND_PROBE_DISTANCE` まで探し、
/// 上向きの面（`MIN_GROUND_NORMAL_Y` 以上）だけを地面とみなす。
/// 地面が見つからない場合は None（呼び出し側は元のYを維持する）。
pub(crate) fn probe_ground_y(
    spatial_query: &SpatialQuery,
    excluded: &[Entity],
    x: f32,
    z: f32,
    from_y: f32,
) -> Option<f32> {
    let origin = Vec3::new(x, from_y + GROUND_PROBE_UP, z);
    crate::gameplay::ray_debug::cast_ray(
        spatial_query,
        origin,
        Dir3::NEG_Y,
        GROUND_PROBE_DISTANCE,
        true,
        &SpatialQueryFilter::from_excluded_entities(excluded.iter().copied()),
    )
    .filter(|hit| hit.normal.y >= crate::gameplay::MIN_GROUND_NORMAL_Y)
    .map(|hit| origin.y - hit.distance)
}

/// ブレスはテレグラフが最初に表示された時点で選ばれた地点を狙う。
fn breath_target(origin: Vec3, player_position: Option<Vec3>) -> Vec3 {
    player_position.unwrap_or_else(|| ground_level_center(origin, None))
}

fn breath_aim_position(target: Vec3) -> Vec3 {
    target + Vec3::Y * 0.9
}

/// `AttackPattern` の攻撃持続時間（見つからなければ既定値）。
fn behavior_attack_duration(behavior: &DragonBehavior, act: DragonAct, fallback: f32) -> f32 {
    super::get_pattern_by_act(behavior, act)
        .map(|pattern| pattern.attack_duration)
        .unwrap_or(fallback)
}

/// `AttackPattern` の予兆時間（見つからなければ既定値）。
fn behavior_telegraph_duration(behavior: &DragonBehavior, act: DragonAct, fallback: f32) -> f32 {
    super::get_pattern_by_act(behavior, act)
        .map(|pattern| pattern.telegraph_duration)
        .unwrap_or(fallback)
}

/// 予兆マーカーの形状指定。
struct TelegraphSpec {
    center: Vec3,
    /// ローカルX方向の半径。
    radius: f32,
    /// ローカルY方向への伸長率（Charge の帯状予兆用）。
    stretch: f32,
    /// 帯の向き（ラジアン）。None なら回転なしの正円。
    yaw: Option<f32>,
}

/// 予兆マーカーを置く場所と形。`player_position` には
/// テレグラフで固定した `locked_target` が渡される前提。
///
/// * Breath   : 炎弾が飛んでくる先（プレイヤーの足元）
/// * Charge   : 突進経路全体を覆う帯（ドラゴン→ロック方向に伸びる楕円）
/// * TailSweep: ロック位置方向へ寄せた扇状の範囲
/// * Bite     : 噛みつきの届く範囲（ドラゴン足元からロック方向へ）
fn telegraph_target(
    act: DragonAct,
    behavior: &DragonBehavior,
    origin: Vec3,
    player_position: Option<Vec3>,
) -> TelegraphSpec {
    let ground_center = ground_level_center(origin, player_position);
    match act {
        DragonAct::Breath => TelegraphSpec {
            center: breath_target(origin, player_position),
            radius: BREATH_HIT_RADIUS + 1.0,
            stretch: 1.0,
            yaw: None,
        },
        DragonAct::Charge => {
            // 突進はロック方向へ往復するので、経路全体を帯で示す。
            // 帯のローカル+Yを突進方向に合わせるヨー角。
            let direction = lunge_direction(origin, player_position);
            let half_length = CHARGE_LUNGE_DISTANCE * 0.5 + CHARGE_HIT_RADIUS;
            let center = Vec3::new(
                origin.x + direction.x * (CHARGE_LUNGE_DISTANCE * 0.5),
                ground_center.y,
                origin.z + direction.z * (CHARGE_LUNGE_DISTANCE * 0.5),
            );
            TelegraphSpec {
                center,
                radius: CHARGE_MARKER_HALF_WIDTH,
                stretch: half_length / CHARGE_MARKER_HALF_WIDTH,
                yaw: Some((-direction.x).atan2(-direction.z)),
            }
        }
        DragonAct::Bite => {
            let center = ground_attack_center(origin, player_position, BITE_REACH, true);
            TelegraphSpec {
                center,
                radius: BITE_HIT_RADIUS + 1.0,
                stretch: 1.0,
                yaw: None,
            }
        }
        DragonAct::Swoop => {
            // 着地地点（＝実際に降りてくる場所）を円で示す。
            let center = ground_attack_center(origin, player_position, super::SWOOP_TRAVEL, false);
            TelegraphSpec {
                center,
                radius: super::SWOOP_HIT_RADIUS + 1.0,
                stretch: 1.0,
                yaw: None,
            }
        }
        DragonAct::TailSweep => {
            // 薙ぎ払いの実際の判定円（攻撃ゾーンと同じ中心・半径）を
            // 他の技と同じく「範囲+1mの余裕」で表示する。
            // ゾーン中心はロック位置方向へ range*TAIL_SWEEP_FORWARD_RATIO
            // 寄るため、ドラゴン足元ではなくプレイヤー側寄りに円が出る。
            let radius = super::get_pattern_by_act(behavior, act)
                .map(|pattern| pattern.range)
                .unwrap_or(TAIL_SWEEP_FALLBACK_RADIUS);
            let center = ground_attack_center(
                origin,
                player_position,
                radius * TAIL_SWEEP_FORWARD_RATIO,
                false,
            );
            TelegraphSpec {
                center,
                radius: radius + 1.0,
                stretch: 1.0,
                yaw: None,
            }
        }
        _ => {
            let radius = super::get_pattern_by_act(behavior, act)
                .map(|pattern| pattern.range)
                .unwrap_or(TAIL_SWEEP_FALLBACK_RADIUS);
            let center = ground_attack_center(
                origin,
                player_position,
                radius * TAIL_SWEEP_FORWARD_RATIO,
                false,
            );
            TelegraphSpec {
                center,
                radius,
                stretch: 1.0,
                yaw: None,
            }
        }
    }
}

/// ドラゴン足元を基点に、ロック位置方向へ `reach` だけ寄せた
/// 地上攻撃ゾーンの中心を返す。`use_target_y` が true なら高さは
/// ロック位置（プレイヤー）の Y、false なら地面基準の Y を使う。
fn ground_attack_center(
    origin: Vec3,
    player_position: Option<Vec3>,
    reach: f32,
    use_target_y: bool,
) -> Vec3 {
    let ground_y = ground_level_center(origin, player_position).y;
    let feet = Vec3::new(origin.x, ground_y, origin.z);
    let Some(target) = player_position else {
        return feet;
    };
    let to_target = Vec3::new(target.x - origin.x, 0.0, target.z - origin.z);
    let dist = to_target.length();
    if dist < f32::EPSILON {
        return feet;
    }
    let offset = to_target / dist * dist.min(reach);
    Vec3::new(
        origin.x + offset.x,
        if use_target_y { target.y } else { ground_y },
        origin.z + offset.z,
    )
}

/// 急降下（Swoop）の着地点。
/// ロック位置方向へ水平に最大 `SWOOP_TRAVEL` まで進む。
/// ドラゴンは飛行しながら戦うため、着地原点の高さは推定地面へ下ろす。
/// ただし現在地より上にはならない（接地済みなら従来通り現在地を維持）。
/// 戻り値は (ドラゴン原点としての着地位置, ダメージ判定中心)。
fn swoop_landing(origin: Vec3, player_position: Option<Vec3>) -> (Vec3, Vec3) {
    // ground_attack_center は地面高さの中心を返す。
    let ground = ground_attack_center(origin, player_position, super::SWOOP_TRAVEL, false);
    let land_y = origin.y.min(ground.y + dragon_feet_offset());
    let land_root = Vec3::new(ground.x, land_y, ground.z);
    (land_root, ground)
}

/// `AttackPattern` が見つからない場合の尻尾払い半径（`TAIL_SWEEP_RANGE` 相当）。
const TAIL_SWEEP_FALLBACK_RADIUS: f32 = 8.0;

/// 地面に置く円盤の Transform（Bevy の `Circle` は XY 平面なので X で倒す）。
/// `stretch`/`yaw` で帯状の楕円にもできる（Charge の経路予兆用）。
fn ground_disc_transform(spec: &TelegraphSpec) -> Transform {
    let rotation = match spec.yaw {
        Some(yaw) => {
            Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
        }
        None => Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
    };
    Transform::from_translation(spec.center + Vec3::Y * TELEGRAPH_MARKER_LIFT)
        .with_rotation(rotation)
        .with_scale(Vec3::new(spec.radius, spec.radius * spec.stretch, 1.0))
}

/// 予兆の地面マーカー（アニメーション非依存の予兆表現・[C1]）。
fn spawn_telegraph_marker(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    act: DragonAct,
    behavior: &DragonBehavior,
    origin: Vec3,
    player_position: Option<Vec3>,
) {
    let spec = telegraph_target(act, behavior, origin, player_position);

    // Silver Palace color language: yellow = parryable, blue =
    // interruptible, red = dodge/just-evade only. Players read the
    // color alone to decide "time the R_Click parry or just evade".
    let base_color = telegraph_color(act.telegraph_kind());
    let material = materials.add(StandardMaterial {
        base_color: base_color.with_alpha(if act.telegraph_kind() == TelegraphKind::Unparryable {
            0.4
        } else {
            0.35
        }),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });

    let mut marker_duration = behavior_telegraph_duration(behavior, act, 1.0);
    // Breathは予兆終了後に発射遅延があるため、マーカーが先に消えないよう延長する。
    if act == DragonAct::Breath {
        marker_duration += super::BREATH_FIRE_DELAY;
    }
    let marker_kind = act.telegraph_kind();
    let marker_center = spec.center;

    commands.spawn((
        GameplayEntity,
        TelegraphMarker {
            timer: Timer::from_seconds(marker_duration, TimerMode::Once),
            base_scale: spec.radius,
            stretch: spec.stretch,
            kind: marker_kind,
            glint_stage: 0,
            glint_lead_secs: parry_glint_lead_secs(act),
        },
        Mesh3d(meshes.add(Circle::new(1.0))),
        MeshMaterial3d(material),
        ground_disc_transform(&spec),
    ));

    // パリィ可能攻撃のみ: 収束リング（タイミング層）を追加。
    // 地面の危険範囲表示とは別に「いつ合わせるか」を示す。
    if marker_kind == TelegraphKind::Parryable {
        let ring_mat = materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.42, 0.28, 0.55),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        });
        let ring_start = spec.radius * 1.8;
        let ring_end = spec.radius * 0.95;
        commands.spawn((
            GameplayEntity,
            TelegraphTimingRing {
                timer: Timer::from_seconds(marker_duration, TimerMode::Once),
                start_scale: ring_start,
                end_scale: ring_end,
                base_z_scale: spec.stretch,
                kind: marker_kind,
            },
            Mesh3d(meshes.add(Annulus::new(0.78, 1.0))),
            MeshMaterial3d(ring_mat),
            Transform::from_translation(marker_center + Vec3::Y * (TELEGRAPH_MARKER_LIFT + 0.05))
                .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
                .with_scale(Vec3::new(ring_start, ring_start * spec.stretch, 1.0)),
        ));

        // エネルギーリム：マーカー外周をなぞる細い発光帯。
        // 終盤ほど速く明滅して「今」のタイミングを補強する。
        let rim_mat = materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.82, 0.45, 0.0),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        });
        commands.spawn((
            GameplayEntity,
            TelegraphEnergyRim {
                timer: Timer::from_seconds(marker_duration, TimerMode::Once),
                radius: spec.radius,
                stretch: spec.stretch,
            },
            Mesh3d(meshes.add(Annulus::new(0.90, 1.0))),
            MeshMaterial3d(rim_mat),
            Transform::from_translation(marker_center + Vec3::Y * (TELEGRAPH_MARKER_LIFT + 0.09))
                .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
                .with_scale(Vec3::new(
                    spec.radius * 1.06,
                    spec.radius * spec.stretch * 1.06,
                    1.0,
                )),
        ));
    }
}

// ============================================================================
// 攻撃エンティティの生成
// ============================================================================

/// 突進ゾーンをボディの前方どれだけに置くか（体の前半分）。
pub const CHARGE_FOLLOW_OFFSET: f32 = 2.5;

/// 攻撃パターンの数値（`damage`, `range`, `attack_duration`）。
/// `AttackPattern` が無い場合はそのアクションの既定定数を使う。
fn pattern_values(behavior: &DragonBehavior, act: DragonAct) -> (i32, f32, f32) {
    let fallback = match act {
        DragonAct::Breath => (
            super::BREATH_DAMAGE,
            super::BREATH_RANGE,
            super::BREATH_ATTACK_DURATION,
        ),
        DragonAct::Charge => (
            super::CHARGE_DAMAGE,
            super::CHARGE_RANGE,
            super::CHARGE_ATTACK_DURATION,
        ),
        DragonAct::Bite => (
            super::BITE_DAMAGE,
            super::BITE_SELECT_RANGE,
            super::BITE_ATTACK_DURATION,
        ),
        DragonAct::Swoop => (
            super::SWOOP_DAMAGE,
            super::SWOOP_TRAVEL,
            super::SWOOP_ATTACK_DURATION,
        ),
        _ => (
            super::TAIL_SWEEP_DAMAGE,
            super::TAIL_SWEEP_RANGE,
            super::TAIL_SWEEP_ATTACK_DURATION,
        ),
    };

    super::get_pattern_by_act(behavior, act)
        .map(|pattern| (pattern.damage, pattern.range, pattern.attack_duration))
        .unwrap_or(fallback)
}

/// 攻撃の実体を spawn する（[P0-1] の中心）。
fn spawn_attack_entity(
    commands: &mut Commands,
    asset_server: &Res<AssetServer>,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    flame_assets: &crate::gameplay::fx::flame::FlameAssets,
    fx_assets: Option<&crate::gameplay::fx::particles::FxAssets>,
    vfx_events: &mut MessageWriter<crate::vfx::bridge::StylizedVfxEvent>,
    vat_fire_ready: bool,
    flame_method: crate::menu::settings::DragonFlameMethod,
    act: DragonAct,
    behavior: &DragonBehavior,
    origin: Vec3,
    player_position: Option<Vec3>,
    // ブレスの発射原点（頭ボーン位置）。Breath 以外では None。
    breath_origin: Option<Vec3>,
    // 火の粉などの装飾パーティクルを出してよいか（設定値を呼び出し側で解決済み）。
    particles_enabled: bool,
) {
    let (damage, range, attack_duration) = pattern_values(behavior, act);
    let timer = Timer::from_seconds(attack_duration, TimerMode::Once);
    let ground_center = ground_level_center(origin, player_position);

    let kind = match act {
        DragonAct::Breath => DragonAttackKind::Breath,
        DragonAct::Charge => DragonAttackKind::Charge,
        DragonAct::Bite => DragonAttackKind::Bite,
        _ => DragonAttackKind::TailSweep,
    };

    match kind {
        DragonAttackKind::Breath => {
            // 発射位置は口（頭ボーン）。取れない場合はドラゴン原点。
            let launch_origin = breath_origin.unwrap_or(origin);
            let aim = player_position
                .map(breath_aim_position)
                .unwrap_or(origin + Vec3::NEG_Z);
            let base_direction = (aim - launch_origin).normalize_or_zero();
            let base_direction = if base_direction == Vec3::ZERO {
                Vec3::NEG_Z
            } else {
                base_direction
            };

            // phase 3（HP25%以下）は激昂し、左右へ拡散した3方向に吐く。
            // それ以外は従来どおり正面1方向。
            let spread_angles: &[f32] = if behavior.phase >= 3 {
                &[
                    -super::BREATH_ENRAGE_SPREAD_ANGLE,
                    0.0,
                    super::BREATH_ENRAGE_SPREAD_ANGLE,
                ]
            } else {
                &[0.0]
            };

            for &angle in spread_angles {
                let direction = Quat::from_rotation_y(angle) * base_direction;
                let spawn_position = launch_origin + direction * BREATH_MUZZLE_FORWARD;

                // 口から火炎ブラストをプレイヤーへ向かって放つ。
                // 1エンティティに炎ビジュアル＋ダメージ判定（DragonAttack）を
                // まとめ、移動は DragonAttack 側が担う（速度・寿命が一致する）。
                // モデルの +Z を飛翔方向へ合わせる。
                // 見た目は Dev 設定でレイヤーシェーダー方式か Hanabi 方式を選ぶ。
                let fire_blast = commands
                    .spawn((
                        GameplayEntity,
                        DragonFireBlast {
                            elapsed: 0.0,
                            duration: attack_duration,
                        },
                        DragonAttack {
                            kind,
                            timer: timer.clone(),
                            hit_radius: BREATH_HIT_RADIUS,
                            damage,
                            hit: AttackHits {
                                targets: Vec::new(),
                            },
                            velocity: direction * DRAGON_FIRE_SPEED * breath_speed_mult(),
                            origin: spawn_position,
                            max_travel: range,
                        },
                        Transform::from_translation(spawn_position)
                            .with_rotation(Quat::from_rotation_arc(Vec3::Z, direction))
                            .with_scale(Vec3::splat(
                                DRAGON_FIRE_SCALE * breath_visual_scale_mult(),
                            )),
                        GlobalTransform::default(),
                        // 炎カード等の可視子を正しく継承させるためのアンカー。
                        // Visibility が無いと子の InheritedVisibility が
                        // 親を辿れず B0004 警告になる。
                        Visibility::Inherited,
                    ))
                    .id();
                match flame_method {
                    crate::menu::settings::DragonFlameMethod::LayeredShader => {
                        crate::gameplay::fx::flame::spawn_flame_blast_visual(
                            commands,
                            asset_server,
                            flame_assets,
                            fire_blast,
                        );
                        // 炎.blend の動きの正体はパーティクル（1000個）なので、
                        // 静的な炎カードに火の粉層を重ねて .blend の
                        // 「カード＋昇る火の粉」構成を再現する。
                        // パーティクル演出OFF設定では出さない。
                        if let Some(fx_assets) = fx_assets
                            && particles_enabled
                        {
                            let embers = crate::gameplay::fx::particles::spawn_effect_lifetime(
                                commands,
                                fx_assets,
                                crate::gameplay::fx::particles::FxKind::FlameEmber,
                                Vec3::ZERO,
                                attack_duration,
                            );
                            commands.entity(embers).insert(ChildOf(fire_blast));
                        }
                    }
                    crate::menu::settings::DragonFlameMethod::HanabiParticles => {
                        if let Some(fx_assets) = fx_assets {
                            let visual = crate::gameplay::fx::particles::spawn_effect_lifetime(
                                commands,
                                fx_assets,
                                crate::gameplay::fx::particles::FxKind::Breath,
                                Vec3::ZERO,
                                attack_duration,
                            );
                            commands.entity(visual).insert(ChildOf(fire_blast));
                        } else {
                            warn!("Hanabi 炎エフェクト用の FxAssets が利用できません");
                        }
                    }
                    crate::menu::settings::DragonFlameMethod::HybridCards => {
                        crate::gameplay::fx::flame::spawn_hybrid_flame_cards(
                            commands,
                            asset_server,
                            flame_assets,
                            fire_blast,
                        );
                    }
                    crate::menu::settings::DragonFlameMethod::BakedGlb => {
                        crate::gameplay::fx::flame::spawn_baked_flame_blast_visual(
                            commands,
                            asset_server,
                            fire_blast,
                        );
                    }
                    crate::menu::settings::DragonFlameMethod::Flipbook
                    | crate::menu::settings::DragonFlameMethod::PackedTexture
                    | crate::menu::settings::DragonFlameMethod::VolumeRaymarch => {
                        crate::gameplay::fx::flame::spawn_comparison_flame_blast_visual(
                            commands,
                            meshes,
                            flame_assets,
                            fire_blast,
                            flame_method,
                        );
                    }
                    crate::menu::settings::DragonFlameMethod::StylizedVat => {
                        // Hero Core fire cards parented to the moving blast
                        // so the stylized fire travels with it. Uses the
                        // baked FlameCard VAT textures once loaded
                        // (`vat_fire_ready`), otherwise procedural FBM.
                        // Parent scale is ~DRAGON_FIRE_SCALE (3.0, growing);
                        // scale 0.5 keeps the world-space card ~2.4m.
                        vfx_events.write(crate::vfx::bridge::StylizedVfxEvent::Fire {
                            position: Vec3::ZERO,
                            rotation: Quat::IDENTITY,
                            scale: 0.5,
                            mode: if vat_fire_ready {
                                crate::vfx::materials::FireMode::Vat
                            } else {
                                crate::vfx::materials::FireMode::Procedural
                            },
                            duration: attack_duration,
                            attach_to: Some(fire_blast),
                        });
                    }
                }
            }
        }
        DragonAttackKind::Charge => {
            // 突進中のボディ（足元）に追従するゾーン。位置は update_dragon_attacks が更新する。
            let direction = lunge_direction(origin, player_position);
            let center = ground_center + direction * CHARGE_FOLLOW_OFFSET;

            // ゾーン色もテレグラフと同じ意味分け：
            // 黄＝パリィ可能、青＝割り込み可、赤系＝回避のみ。
            let zone_color = telegraph_color(kind.telegraph_kind());
            let material = materials.add(StandardMaterial {
                base_color: zone_color.with_alpha(match kind.telegraph_kind() {
                    TelegraphKind::Unparryable => 0.45,
                    _ => 0.4,
                }),
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                ..default()
            });

            commands.spawn((
                GameplayEntity,
                DragonAttack {
                    kind,
                    timer,
                    hit_radius: CHARGE_HIT_RADIUS,
                    damage,
                    hit: AttackHits {
                        targets: Vec::new(),
                    },
                    velocity: Vec3::ZERO,
                    origin: center,
                    max_travel: range,
                },
                Mesh3d(meshes.add(Circle::new(1.0))),
                MeshMaterial3d(material),
                disc_transform(center, CHARGE_HIT_RADIUS),
            ));
        }
        DragonAttackKind::TailSweep | DragonAttackKind::Bite => {
            // ロック位置方向へ寄せた静止ゾーン。
            // TailSweep は扇状の広域、Bite は届く範囲の狭域。
            let (reach, radius) = if kind == DragonAttackKind::Bite {
                (BITE_REACH, BITE_HIT_RADIUS)
            } else {
                (range * TAIL_SWEEP_FORWARD_RATIO, range)
            };
            let center = ground_attack_center(
                origin,
                player_position,
                reach,
                kind == DragonAttackKind::Bite,
            );

            // ゾーン色もテレグラフと同じ意味分け
            // （黄＝パリィ可、青＝割り込み可、赤＝回避のみ）。
            let zone_color = telegraph_color(kind.telegraph_kind());
            let material = materials.add(StandardMaterial {
                base_color: zone_color.with_alpha(match kind.telegraph_kind() {
                    TelegraphKind::Unparryable => 0.35,
                    _ => 0.38,
                }),
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                ..default()
            });

            commands.spawn((
                GameplayEntity,
                DragonAttack {
                    kind,
                    timer,
                    hit_radius: radius,
                    damage,
                    hit: AttackHits {
                        targets: Vec::new(),
                    },
                    velocity: Vec3::ZERO,
                    origin: center,
                    max_travel: 0.0,
                },
                Mesh3d(meshes.add(Circle::new(1.0))),
                MeshMaterial3d(material),
                disc_transform(center, radius),
            ));
        }
    }
}

/// 攻撃ゾーン用の正円ディスク Transform（予兆の楕円版と対になる簡易版）。
fn disc_transform(center: Vec3, radius: f32) -> Transform {
    ground_disc_transform(&TelegraphSpec {
        center,
        radius,
        stretch: 1.0,
        yaw: None,
    })
}

// ============================================================================
// 更新システム
// ============================================================================

/// 攻撃の実体を動かし、ゾーン判定を行い、寿命で消す。
///
/// ダメージは `apply_zone_damage`（`character/damage.rs`）に一本化されている（[B5]）。
pub fn update_dragon_attacks(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    spatial_query: SpatialQuery,
    dragon_query: Query<(Entity, &Transform, Option<&DragonLunge>), With<Dragon>>,
    player_query: Query<(Entity, &Transform), (With<Player>, Without<Dragon>)>,
    mut attack_query: Query<
        (Entity, &mut DragonAttack, &mut Transform),
        (Without<Dragon>, Without<Player>),
    >,
    mut characters: Query<(Entity, &mut Character, &GlobalTransform)>,
    mut run_stats: Option<ResMut<RunStats>>,
    mut hit_stop: Option<ResMut<crate::gameplay::fx::hit_stop::HitStop>>,
    settings: Option<Res<crate::menu::settings::GameSettings>>,
    ui_font: Option<Res<crate::UiFont>>,
    mut vfx_events: MessageWriter<crate::vfx::bridge::StylizedVfxEvent>,
) {
    // ポーズ中は世界が止まる（[B3]）。
    if pause_menu.open {
        return;
    }

    let dt = time.delta_secs();
    let player_state = player_query
        .single()
        .ok()
        .map(|(entity, t)| (entity, t.translation));
    let player_position = player_state.map(|(_, translation)| translation);
    // 地面プローブでドラゴン／プレイヤー自身のコライダーを除外するための一覧。
    let mut excluded = Vec::with_capacity(2);
    if let Some((entity, _)) = player_state {
        excluded.push(entity);
    }
    // 突進ゾーンの追従に使うドラゴン姿勢はループ外で1回だけ取得する。
    let dragon_pose = dragon_query
        .single()
        .ok()
        .map(|(entity, transform, lunge)| {
            excluded.push(entity);
            (
                entity,
                transform.translation,
                lunge.map(|lunge| lunge.direction).unwrap_or(Vec3::NEG_Z),
            )
        });
    // パリィ反射・接触面法線の推定に使う攻撃元（ドラゴン本体）。
    let dragon_entity = dragon_pose.map(|(entity, _, _)| entity);

    for (entity, mut attack, mut transform) in attack_query.iter_mut() {
        attack.timer.tick(time.delta());

        match attack.kind {
            DragonAttackKind::Breath => {
                // 炎弾は直進する。
                transform.translation += attack.velocity * dt;
            }
            DragonAttackKind::Charge => {
                // 突進ゾーンはドラゴンの足元に追従する（ボディアタック）。
                if let Some((_, dragon_translation, direction)) = dragon_pose {
                    transform.translation =
                        ground_level_center(dragon_translation, player_position)
                            + direction * CHARGE_FOLLOW_OFFSET;
                }
            }
            // 尻尾払い・噛みつきは発生位置に固定。
            DragonAttackKind::TailSweep | DragonAttackKind::Bite => {}
        }

        // 地上の攻撃ゾーンは地面へ吸着させる。
        // Transform.y はプレイヤーのカプセル中心由来で約0.5m浮くため、
        // 実際の地面をレイで取り直す（炎弾は空中を飛ぶので対象外）。
        if matches!(
            attack.kind,
            DragonAttackKind::Charge | DragonAttackKind::TailSweep | DragonAttackKind::Bite
        ) {
            if let Some(y) = probe_ground_y(
                &spatial_query,
                &excluded,
                transform.translation.x,
                transform.translation.z,
                transform.translation.y,
            ) {
                transform.translation.y = y + GROUND_SURFACE_LIFT;
            }
        }

        let center = transform.translation;
        // 1つの攻撃が敵1体に与えるヒットは1回だけ（AttackHits が管理）。
        let (hit_radius, damage) = (attack.hit_radius, attack.damage);
        let parryable = attack.kind.is_parryable();
        let just_dodges = apply_zone_damage_with_source(
            &mut attack.hit,
            center,
            hit_radius,
            damage,
            Team::Enemy,
            None,
            None,
            Some(parryable),
            dragon_entity,
            &mut characters,
        );
        if let Some(stats) = run_stats.as_deref_mut() {
            stats.record_dodge_successes(just_dodges);
        }
        // JUST回避のスローモーション（白銀の城式）。
        // fx_hitstop 設定が有効な時だけ発動する。
        if just_dodges > 0
            && settings.as_deref().is_none_or(|s| s.fx_hitstop_enabled)
            && let Some(hit_stop) = hit_stop.as_deref_mut()
        {
            crate::gameplay::fx::hit_stop::trigger_just_dodge(hit_stop);
        }
        // JUST回避の専用フィードバック：頭上ポップアップ＋小さな衝撃リング。
        // 通常回避（ロール後半）では出ないので「ジャスト成功」が一目で分かる。
        if just_dodges > 0
            && let Some((_, player_pos)) = player_state
        {
            if let Some(ui_font) = ui_font.as_deref() {
                crate::gameplay::character::damage::spawn_defense_popup(
                    &mut commands,
                    &ui_font.0,
                    player_pos,
                    "JUST DODGE!",
                    Color::srgb(0.45, 0.85, 1.0),
                );
            }
            vfx_events.write(crate::vfx::bridge::StylizedVfxEvent::Ring {
                position: player_pos,
                radius: 1.2,
            });
        }

        let traveled = (center - attack.origin).length();
        let out_of_range = attack.kind == DragonAttackKind::Breath && traveled > attack.max_travel;

        if attack.timer.is_finished() || out_of_range {
            commands.entity(entity).despawn();
        }
    }
}

/// 突進中のドラゴンの移動。
///
/// `RigidBody::Static` は avian が速度を適用しないため `LinearVelocity` ではなく
/// Transform と avian の `Position` を直接書き換える（avian のドキュメント:
/// 静的ボディを動かす唯一の方法は位置を手で変えること）。
/// 移動量は `sin` カーブなので必ず元の位置に戻る。
pub fn update_dragon_lunge(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut query: Query<(Entity, &mut DragonLunge, &mut Transform, &mut Position), With<Dragon>>,
) {
    if pause_menu.open {
        return;
    }

    let dt = time.delta_secs();

    for (entity, mut lunge, mut transform, mut position) in query.iter_mut() {
        lunge.elapsed += dt;

        let progress = if lunge.duration > 0.0 {
            (lunge.elapsed / lunge.duration).clamp(0.0, 1.0)
        } else {
            1.0
        };

        let offset = lunge.direction * lunge.distance * (std::f32::consts::PI * progress).sin();
        let translation = lunge.origin + offset;

        transform.translation = translation;
        position.0 = translation;

        if progress >= 1.0 {
            commands.entity(entity).remove::<DragonLunge>();
        }
    }
}

/// 突進開始直後（`elapsed == 0` の最初のティック）に、壁へめり込まないよう
/// `DragonLunge::distance` を進行方向の安全距離へクランプする。
///
/// `update_dragon_lunge` とは別システムにしている：`SpatialQuery` が内部で
/// 物理コンポーネントを読むため、`Position`/`Transform` を可変で触る
/// クエリと同じシステムに置くと B0001 の競合になる。
/// 予兆マーカーは最大射程を示す上限表示なので、実距離が縮んでも
/// プレイヤーに不利にはならない（予告より実際の攻撃範囲が狭くなるだけ）。
pub fn clamp_dragon_lunge_distance(
    pause_menu: Res<PauseMenuState>,
    spatial_query: SpatialQuery,
    mut query: Query<(Entity, &mut DragonLunge), With<Dragon>>,
) {
    if pause_menu.open {
        return;
    }
    for (entity, mut lunge) in query.iter_mut() {
        if lunge.elapsed == 0.0 {
            lunge.distance = wall_safe_lunge_distance(
                &spatial_query,
                &[entity],
                lunge.origin,
                lunge.direction,
                lunge.distance,
            );
        }
    }
}

/// 急降下中のドラゴンの飛行と着地ダメージ。
///
/// `DragonLunge` と同じく `RigidBody::Static` の位置を直接書き換える。
/// 動作は「上昇→ピッチ→直線急降下→着地」の4段階で、全て進行度に
/// 対する連続関数なので位置・角度に不連続は無い：
///
/// * `0.0〜SWOOP_CLIMB_END` : 開始原点から真上へ `SWOOP_CLIMB_HEIGHT`
///   だけ上昇する（cos 補間で両端の速度を0にする）。
/// * `〜SWOOP_PITCH_END`    : 頂点に留まり、身体全体が着地点へ向く
///   ようピッチだけを回す（位置は動かさない）。
/// * `〜SWOOP_LAND_END`     : 頂点と着地点を結ぶ直線を等速で降りる。
/// * `〜1.0`                : 着地位置に留まり、ピッチを0へ戻す
///   （終了後は `update_dragon_facing` が yaw のみを担当するため、
///   ここで姿勢をニュートラルへ収束させておく）。
///
/// ヨーは `DragonSwoop::yaw` が保持し、着地点方向へ緩やかに追従する
/// （`update_dragon_facing` は急降下中のドラゴンをスキップする）。
/// 着地時に範囲ダメージと砂埃エフェクトを一度だけ出す。
pub fn update_dragon_swoop(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut query: Query<(Entity, &mut DragonSwoop, &mut Transform, &mut Position), With<Dragon>>,
    mut characters: Query<(Entity, &mut Character, &GlobalTransform)>,
    mut run_stats: Option<ResMut<RunStats>>,
    fx_assets: Option<Res<crate::gameplay::fx::particles::FxAssets>>,
    mut hit_stop: Option<ResMut<crate::gameplay::fx::hit_stop::HitStop>>,
    settings: Option<Res<crate::menu::settings::GameSettings>>,
    ui_font: Option<Res<crate::UiFont>>,
    mut vfx_events: MessageWriter<crate::vfx::bridge::StylizedVfxEvent>,
) {
    if pause_menu.open {
        return;
    }

    let dt = time.delta_secs();

    for (entity, mut swoop, mut transform, mut position) in query.iter_mut() {
        swoop.elapsed += dt;

        let progress = if swoop.duration > 0.0 {
            (swoop.elapsed / swoop.duration).clamp(0.0, 1.0)
        } else {
            1.0
        };

        // 頂点：上昇しきった位置。ここから着地点へ向けて急降下する。
        let apex = Vec3::new(
            swoop.start.x,
            swoop.start.y + super::SWOOP_CLIMB_HEIGHT,
            swoop.start.z,
        );

        // --- 位置：4フェーズの連続補間 ---
        let climb_t = (progress / super::SWOOP_CLIMB_END).clamp(0.0, 1.0);
        let climb_ease = 0.5 - 0.5 * (std::f32::consts::PI * climb_t).cos();
        let dive_t = ((progress - super::SWOOP_PITCH_END)
            / (super::SWOOP_LAND_END - super::SWOOP_PITCH_END))
            .clamp(0.0, 1.0);
        let land_t =
            ((progress - super::SWOOP_LAND_END) / (1.0 - super::SWOOP_LAND_END)).clamp(0.0, 1.0);

        let pos = if progress < super::SWOOP_CLIMB_END {
            // 真上への上昇（cos 補間で両端の速度を0にする）。
            swoop.start + Vec3::Y * (super::SWOOP_CLIMB_HEIGHT * climb_ease)
        } else if progress < super::SWOOP_PITCH_END {
            // ピッチ中は頂点に静止（回転だけが進む）。
            apex
        } else if progress < super::SWOOP_LAND_END {
            // 頂点→着地を結ぶ直線を等速で降下。
            apex.lerp(swoop.land, dive_t)
        } else {
            // 着地後はその場に留まる。
            swoop.land
        };

        // --- 角度：ヨー追従＋ピッチの位相制御 ---
        // 急降下の角度：頂点→着地の仰角（水平からの降下角）。
        // 真下に近い急角度でも破綻しないよう 80° で頭打ちにする。
        let run = Vec2::new(swoop.land.x - apex.x, swoop.land.z - apex.z).length();
        let drop = (apex.y - swoop.land.y).max(0.0);
        let dive_pitch = (drop / run.max(0.001)).atan().clamp(0.0, 1.4);

        // ピッチ角[rad]。+X回転は +Z 正面を下へ向ける＝機首下げ。
        // 上昇中はわずかに上向き(-0.25rad)→ピッチフェーズで急降下角へ
        // 一気に向け→降下中は一定→着地後に0へ戻す。
        let pitch_up = -0.25f32;
        let pitch_t = if progress < super::SWOOP_CLIMB_END {
            let u = (progress / super::SWOOP_CLIMB_END).clamp(0.0, 1.0);
            let u = u * u * (3.0 - 2.0 * u);
            pitch_up * u
        } else if progress < super::SWOOP_PITCH_END {
            let u = ((progress - super::SWOOP_CLIMB_END)
                / (super::SWOOP_PITCH_END - super::SWOOP_CLIMB_END))
                .clamp(0.0, 1.0);
            let u = u * u * (3.0 - 2.0 * u);
            pitch_up + (dive_pitch - pitch_up) * u
        } else if progress < super::SWOOP_LAND_END {
            dive_pitch
        } else {
            let u = land_t * land_t * (3.0 - 2.0 * land_t);
            dive_pitch * (1.0 - u)
        };

        // ヨー：着地点方向へ緩やかに追従（水平距離がほぼ0なら現状維持）。
        let to_land = Vec3::new(swoop.land.x - pos.x, 0.0, swoop.land.z - pos.z);
        if to_land.length_squared() > f32::EPSILON {
            let target_yaw = to_land.x.atan2(to_land.z);
            // [-π, π) の最小角差へ正規化してから追従する。
            let diff =
                (target_yaw - swoop.yaw).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            swoop.yaw += diff * (dt * 8.0).min(1.0);
        }

        transform.translation = pos;
        position.0 = pos;
        transform.rotation = Quat::from_rotation_y(swoop.yaw) * Quat::from_rotation_x(pitch_t);

        // 着地：範囲ダメージと砂埃を一度だけ出す。
        if !swoop.slammed && progress >= super::SWOOP_SLAM_PROGRESS {
            swoop.slammed = true;
            let center = swoop.damage_center;
            let damage = swoop.damage;
            let radius = swoop.hit_radius;
            let just_dodges = apply_zone_damage_with_source(
                &mut swoop.hit,
                center,
                radius,
                damage,
                Team::Enemy,
                None,
                None,
                // 急降下の着地衝撃は範囲攻撃＝パリィ不可（赤）。
                Some(false),
                Some(entity),
                &mut characters,
            );
            if let Some(stats) = run_stats.as_deref_mut() {
                stats.record_dodge_successes(just_dodges);
            }
            // JUST回避のスローモーション（update_dragon_attacks と同じ）。
            if just_dodges > 0
                && settings.as_deref().is_none_or(|s| s.fx_hitstop_enabled)
                && let Some(hit_stop) = hit_stop.as_deref_mut()
            {
                crate::gameplay::fx::hit_stop::trigger_just_dodge(hit_stop);
            }
            // JUST回避ポップアップ＋リング（update_dragon_attacks と同じ）。
            // 着地点の被害者はほぼプレイヤーなので、着地点基準で出す。
            if just_dodges > 0 {
                let popup_pos = center + Vec3::Y * 0.5;
                if let Some(ui_font) = ui_font.as_deref() {
                    crate::gameplay::character::damage::spawn_defense_popup(
                        &mut commands,
                        &ui_font.0,
                        popup_pos,
                        "JUST DODGE!",
                        Color::srgb(0.45, 0.85, 1.0),
                    );
                }
                vfx_events.write(crate::vfx::bridge::StylizedVfxEvent::Ring {
                    position: center,
                    radius: 1.6,
                });
            }
            if let Some(fx) = &fx_assets {
                crate::gameplay::fx::particles::spawn_effect(
                    &mut commands,
                    fx,
                    crate::gameplay::fx::particles::FxKind::Dust,
                    center + Vec3::Y * 0.5,
                );
            }
        }

        if progress >= 1.0 {
            commands.entity(entity).remove::<DragonSwoop>();
        }
    }
}

/// 予兆マーカーを進行に合わせて拡大し、予兆時間の経過で消す。
/// パリィ可能（黄）は明滅＋終了直前に黄色グリントを同期発生させ、
/// 割り込み可（青）は明滅のみ、回避のみ（赤）は静止のままにする。
pub fn update_telegraph_markers(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    spatial_query: SpatialQuery,
    anchors: Query<Entity, Or<(With<Dragon>, With<Player>)>>,
    mut query: Query<(
        Entity,
        &mut TelegraphMarker,
        &mut Transform,
        &MeshMaterial3d<StandardMaterial>,
    )>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    fx_assets: Option<Res<crate::gameplay::fx::particles::FxAssets>>,
    settings: Option<Res<crate::menu::settings::GameSettings>>,
    sound_assets: Option<Res<crate::gameplay::sound::SoundAssets>>,
    sound_settings: Option<Res<crate::gameplay::sound::SoundSettings>>,
    audio: Option<Res<bevy_kira_audio::Audio>>,
) {
    if pause_menu.open {
        return;
    }

    // 地面プローブでドラゴン／プレイヤー自身のコライダーを除外するための一覧。
    let excluded: Vec<Entity> = anchors.iter().collect();

    for (entity, mut marker, mut transform, mesh_material) in query.iter_mut() {
        marker.timer.tick(time.delta());

        // 予兆マーカーは地面に接するよう毎フレーム吸着させる。
        // スポーン時のYはプレイヤーのカプセル中心由来で約0.5m浮くため、
        // 実際の地面をレイで取り直す。
        let pos = transform.translation;
        if let Some(y) = probe_ground_y(&spatial_query, &excluded, pos.x, pos.z, pos.y) {
            transform.translation.y = y + GROUND_SURFACE_LIFT;
        }

        // 予兆の進行に合わせてわずかに広げ「これから来る」ことを示す。
        // stretch を掛けて帯状（Charge）にも対応する。
        let progress = marker.timer.fraction();
        let remaining_ratio = (1.0 - progress).clamp(0.0, 1.0);
        let urgency = (1.0 - remaining_ratio).clamp(0.0, 1.0);
        let grow = if marker.kind == TelegraphKind::Parryable {
            // パリィ可能攻撃: 終盤にわずかに収束して「今合わせる」タイミングを示す。
            let base = 0.92 + 0.10 * progress.min(0.75);
            let close = if remaining_ratio < 0.35 {
                1.0 - (0.35 - remaining_ratio) * 0.35
            } else {
                1.0
            };
            base * close
        } else {
            0.9 + 0.1 * progress
        };
        transform.scale = Vec3::new(
            marker.base_scale * grow,
            marker.base_scale * marker.stretch * grow,
            1.0,
        );

        // Color-class animation:
        // - Parryable (yellow): alpha pulses AND a synced glint fires
        //   PARRY_GLINT_LEAD_SECS before the attack goes live.
        // - Interruptible (blue): gentle pulse so it reads as "hittable".
        // - Unparryable (red): static — "evade only".
        match marker.kind {
            TelegraphKind::Parryable | TelegraphKind::Interruptible
                if let Some(mut material) = materials.get_mut(&mesh_material.0) =>
            {
                // Pulse frequency ramps up as impact approaches: the
                // telegraph "ticks" faster in the last stretch so the
                // player can read the remaining window at a glance.
                let freq = 7.0 + 26.0 * urgency * urgency;
                let pulse = 0.5 + 0.5 * (time.elapsed_secs() * freq).sin();
                if marker.kind == TelegraphKind::Parryable {
                    // パリィ可能（赤系）: 終盤ほど明るく・速く・はっきり点滅。
                    // 直前は明るい橙寄りに寄せて「今」が分かるようにする。
                    let min_a = 0.22 + 0.18 * urgency;
                    let alpha = min_a + (0.20 + 0.10 * urgency) * pulse;
                    let hot = (urgency * 1.15).clamp(0.0, 1.0);
                    material.base_color = Color::srgba(
                        1.0,
                        0.30 + 0.35 * hot * (0.6 + 0.4 * pulse),
                        0.14 + 0.22 * hot * (0.6 + 0.4 * pulse),
                        alpha.clamp(0.18, 0.78),
                    );
                } else {
                    let min_a = 0.22 + 0.08 * urgency;
                    let span = 0.15;
                    material.base_color.set_alpha(min_a + span * pulse);
                }
            }
            _ => {}
        }

        // Synced glints: stage 1 fires `glint_lead_secs` before the
        // attack goes live, stage 2 (final flash) fires
        // PARRY_GLINT_FINAL_LEAD_SECS before — a double-blink that reads
        // as "press parry NOW". Lead times differ per attack act.
        if marker.kind == TelegraphKind::Parryable {
            let remaining = marker.timer.remaining_secs();
            let next_stage = if remaining <= PARRY_GLINT_FINAL_LEAD_SECS {
                2
            } else if remaining <= marker.glint_lead_secs {
                1
            } else {
                0
            };
            if next_stage > marker.glint_stage {
                let prev_stage = marker.glint_stage;
                marker.glint_stage = next_stage;
                // パリィ予測音は第1段グリント（攻撃開始の
                // glint_lead_secs 前）で鳴らす。直前フラッシュ(0.12s)では
                // 着弾SEに埋もれて「鳴っていない」ように聞こえるため、
                // 反応時間を確保できる早い段階を聴覚キューにする。
                if prev_stage < 1 && next_stage >= 1 {
                    if let (Some(sa), Some(ss), Some(au)) = (
                        sound_assets.as_ref(),
                        sound_settings.as_ref(),
                        audio.as_ref(),
                    ) {
                        crate::gameplay::sound::play_parry_cue(sa, ss, au);
                    }
                }
                if let (Some(fx), Some(settings)) = (fx_assets.as_deref(), settings.as_deref())
                    && settings.fx_hit_particles_enabled
                {
                    crate::gameplay::fx::particles::spawn_effect(
                        &mut commands,
                        fx,
                        crate::gameplay::fx::particles::FxKind::TelegraphGlint,
                        transform.translation + Vec3::Y * 0.4,
                    );
                }
                let _ = prev_stage;
            }
        }

        if marker.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

// ============================================================================
// ブレス火炎ブラスト（honoo_layers.glb ＋ flame.wgsl）
// ============================================================================

/// ブレスで吐き出した火炎ブラストの寿命管理。
/// 移動は DragonAttack 側が担い、ここでは寿命に沿った拡大と
/// 寿命終了時の despawn だけを行う（見た目は fx::flame の
/// シェーダーアニメーションが時間で進む）。
pub(crate) fn update_dragon_fire_blasts(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut blasts: Query<(Entity, &mut DragonFireBlast, &mut Transform)>,
) {
    // ポーズ中は火炎の経過時間も止める。
    if pause_menu.open {
        return;
    }

    let delta = time.delta_secs();

    for (entity, mut blast, mut transform) in &mut blasts {
        blast.elapsed += delta;

        // 寿命に沿ってゆっくり膨らませて「噴き出し→拡散」を表現する。
        let t = (blast.elapsed / blast.duration).clamp(0.0, 1.0);
        let grow = 0.7 + 0.6 * t;
        transform.scale = Vec3::splat(DRAGON_FIRE_SCALE * grow * breath_visual_scale_mult());

        if blast.elapsed >= blast.duration {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{SWOOP_DAMAGE, SWOOP_HIT_RADIUS, SWOOP_TRAVEL};
    use super::*;
    use crate::gameplay::combat::PARRY_WINDOW_SECS;

    #[test]
    fn parry_cue_leaves_time_to_react_before_parryable_attacks() {
        assert!(parry_glint_lead_secs(DragonAct::Bite) > PARRY_WINDOW_SECS);
        assert!(parry_glint_lead_secs(DragonAct::TailSweep) > PARRY_WINDOW_SECS);
        assert!(parry_glint_lead_secs(DragonAct::Bite) < super::super::BITE_TELEGRAPH_DURATION);
        assert!(
            parry_glint_lead_secs(DragonAct::TailSweep)
                < super::super::TAIL_SWEEP_TELEGRAPH_DURATION
        );
    }

    #[test]
    fn breath_projectile_keeps_the_telegraphed_target_when_player_moves() {
        let origin = Vec3::new(2.0, 10.0, -3.0);
        let player_at_telegraph = Vec3::new(12.0, 0.0, 8.0);
        let player_at_launch = Vec3::new(-7.0, 0.0, 4.0);
        let behavior = DragonBehavior::default();

        // テレグラフ時に locked_target へ固定され、攻撃時はそれを使う
        // （= breath_attack_target の旧仕様を呼び出し側で `locked.or(current)` に統一）。
        let locked_target = breath_target(origin, Some(player_at_telegraph));
        let (marker_center, _) = {
            let spec = telegraph_target(DragonAct::Breath, &behavior, origin, Some(locked_target));
            (spec.center, spec.radius)
        };
        let projectile_target = Some(locked_target).or(Some(player_at_launch)).unwrap();
        let projectile_aim = breath_aim_position(projectile_target);

        assert_eq!(marker_center, player_at_telegraph);
        assert_eq!(projectile_target, marker_center);
        assert_eq!(projectile_aim.x, marker_center.x);
        assert_eq!(projectile_aim.z, marker_center.z);
        assert_ne!(projectile_target, player_at_launch);
    }

    #[test]
    fn tail_sweep_center_shifts_toward_locked_player() {
        let origin = Vec3::new(0.0, 20.0, 0.0);
        // プレイヤーがドラゴンの8m先にいる → reach(5.6) だけ寄る。
        let target = Vec3::new(8.0, 1.0, 0.0);
        let center =
            ground_attack_center(origin, Some(target), 8.0 * TAIL_SWEEP_FORWARD_RATIO, false);
        assert!((center.x - 8.0 * TAIL_SWEEP_FORWARD_RATIO).abs() < 0.001);
        assert_eq!(center.z, 0.0);

        // プレイヤーが真上/真下にいても水平距離0ならドラゴン足元。
        let above = Vec3::new(0.0, 30.0, 0.0);
        let center = ground_attack_center(origin, Some(above), 5.0, false);
        assert_eq!(center.x, 0.0);
        assert_eq!(center.z, 0.0);
    }

    #[test]
    fn bite_center_is_clamped_to_reach() {
        let origin = Vec3::new(0.0, 20.0, 0.0);
        // 遠い対象 → BITE_REACH でクランプ。
        let far = Vec3::new(20.0, 1.0, 0.0);
        let center = ground_attack_center(origin, Some(far), BITE_REACH, true);
        assert!((center.x - BITE_REACH).abs() < 0.001);
        assert_eq!(center.y, 1.0); // use_target_y でプレイヤー高さ
        // 近い対象 → そのまま。
        let near = Vec3::new(3.0, 1.0, 0.0);
        let center = ground_attack_center(origin, Some(near), BITE_REACH, true);
        assert!((center.x - 3.0).abs() < 0.001);
    }

    #[test]
    fn charge_telegraph_is_an_ellipse_covering_the_lunge_path() {
        let behavior = DragonBehavior::default();
        let origin = Vec3::new(0.0, 20.0, 0.0);
        // ロック位置は +X 方向。
        let locked = Vec3::new(10.0, 1.0, 0.0);
        let spec = telegraph_target(DragonAct::Charge, &behavior, origin, Some(locked));

        // 中心はドラゴンから突進距離の半分先、帯は経路長をカバーする伸長率。
        assert!((spec.center.x - CHARGE_LUNGE_DISTANCE * 0.5).abs() < 0.001);
        assert!(spec.stretch > 1.5);
        assert!(spec.yaw.is_some());
        // 帯のローカル+Yが +X を向くヨー角であること
        // （atan2(-dx,-dz): dir=(1,0) → atan2(-1,0) = -PI/2）。
        assert!((spec.yaw.unwrap() - (-std::f32::consts::FRAC_PI_2)).abs() < 0.001);
    }

    /// 急降下の着地点：ロック位置方向へ最大 SWOOP_TRAVEL まで進み、
    /// 高さは推定地面まで下ろす（飛行中のドラゴンが実際に着地する）。
    #[test]
    fn swoop_landing_moves_toward_locked_target() {
        let origin = Vec3::new(0.0, 20.0, 0.0);
        // プレイヤーが30m先 → TRAVEL(10) でクランプ。
        let far = Vec3::new(30.0, 1.0, 0.0);
        let (land, damage_center) = swoop_landing(origin, Some(far));
        assert!((land.x - SWOOP_TRAVEL).abs() < 0.001);
        // 着地高さはプレイヤーの地面推定 + 足元オフセットまで降りる。
        let expected_land_y = 1.0 + dragon_feet_offset();
        assert!((land.y - expected_land_y).abs() < 0.001);
        assert_eq!(damage_center.x, land.x);

        // 近い対象 → そのままの距離。
        let near = Vec3::new(6.0, 1.0, 0.0);
        let (land, _) = swoop_landing(origin, Some(near));
        assert!((land.x - 6.0).abs() < 0.001);
    }

    /// 急降下が「跳んで→降りて→着地ダメージ→消える」まで実際に動くことを検証。
    /// 「ドラゴンが降りてこない」不具合の回帰テスト。
    #[test]
    fn swoop_flies_up_lands_and_damages() {
        let mut app = App::new();
        app.insert_resource(PauseMenuState::default())
            // update_dragon_swoop が JUST回避VFXイベントを書き込むため必要。
            .add_message::<crate::vfx::bridge::StylizedVfxEvent>()
            // Time プラグインを入れないため手動で進める。
            .init_resource::<Time<()>>()
            .add_systems(Update, update_dragon_swoop);

        // プレイヤー：着地点の真下に立つ。
        app.world_mut().spawn((
            Player,
            Transform::from_xyz(10.0, 1.0, 0.0),
            GlobalTransform::from_xyz(10.0, 1.0, 0.0),
            Character::new(100, 100, 0, 0, 2, Vec3::ONE, Team::Player),
        ));

        // ドラゴン：原点 (0,20,0) から (10,20,0) へ飛ぶ急降下中。
        app.world_mut().spawn((
            Dragon,
            DragonSwoop {
                start: Vec3::new(0.0, 20.0, 0.0),
                land: Vec3::new(10.0, 20.0, 0.0),
                damage_center: Vec3::new(10.0, 1.0, 0.0),
                duration: 1.0,
                elapsed: 0.0,
                damage: SWOOP_DAMAGE,
                hit_radius: SWOOP_HIT_RADIUS,
                hit: AttackHits {
                    targets: Vec::new(),
                },
                slammed: false,
                yaw: 0.0,
            },
            Transform::from_xyz(0.0, 20.0, 0.0),
            Position(Vec3::new(0.0, 20.0, 0.0)),
        ));

        let mut max_y = 20.0f32;
        // 約1.5秒分（16ms × 95フレーム）進める。
        for _ in 0..95 {
            app.world_mut()
                .resource_mut::<Time<()>>()
                .advance_by(std::time::Duration::from_millis(16));
            app.update();
            let y = {
                let world = app.world_mut();
                let mut query = world.query_filtered::<&Transform, With<Dragon>>();
                query.single(world).unwrap().translation.y
            };
            max_y = max_y.max(y);
        }

        // 上昇フェーズで SWOOP_CLIMB_HEIGHT(6m) だけ高くなる
        // （頂点は start.y+6 = 26）。
        assert!(max_y > 23.0, "急降下が上昇していない: max_y={max_y}");

        // 着地して着地点に留まり、コンポーネントが外れていること。
        let world = app.world_mut();
        let transform = {
            let mut query = world.query_filtered::<&Transform, With<Dragon>>();
            query.single(world).unwrap().translation
        };
        assert!(
            (transform.x - 10.0).abs() < 0.5 && (transform.y - 20.0).abs() < 0.5,
            "着地点に着地していない: {transform:?}"
        );
        assert!(
            world
                .query_filtered::<Entity, With<DragonSwoop>>()
                .iter(world)
                .next()
                .is_none(),
            "DragonSwoop が終了後も残っている"
        );

        // 着地ダメージがプレイヤーへ1回だけ入っていること。
        let player_damage = {
            let mut query = world.query_filtered::<&Character, With<Player>>();
            query.single(world).unwrap().damage_detection_total
        };
        assert_eq!(player_damage, SWOOP_DAMAGE);
    }

    /// 平らな地面の上で、実際のドラゴンAIシステム群
    /// （行動→ステアリング→攻撃生成→突進/急降下/攻撃更新）を
    /// フレームごとに回し、ドラゴンがプレイヤーへ近づき、
    /// 攻撃を繰り出し、プレイヤーにダメージを与えることを検証する
    /// 結合テスト。「ドラゴンが動かない/降りてこない」不具合の回帰テスト。
    #[test]
    fn dragon_battle_on_flat_ground() {
        use crate::gameplay::dragon::{
            DragonSteerPlan, apply_dragon_steering, plan_dragon_steering, update_dragon_behavior,
            update_dragon_stagger,
        };
        use crate::gameplay::fx::particles::build_fx_assets;
        use avian3d::prelude::{Collider, PhysicsPlugins, RigidBody, Rotation};
        use bevy::MinimalPlugins;
        use bevy::asset::AssetApp;
        use bevy::ecs::system::RunSystemOnce;
        use bevy_hanabi::prelude::EffectAsset;

        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            PhysicsPlugins::default(),
        ))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_asset::<Image>()
        .init_asset::<WorldAsset>()
        .init_asset::<EffectAsset>()
        .add_message::<crate::vfx::bridge::StylizedVfxEvent>()
        .insert_resource(PauseMenuState::default())
        .init_resource::<crate::gameplay::fx::flame::FlameAssets>()
        .add_systems(Startup, build_fx_assets);

        // 平らな床（天面 y=0）。
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(80.0, 2.0, 80.0),
            Transform::from_xyz(0.0, -1.0, 0.0),
            GlobalTransform::from_xyz(0.0, -1.0, 0.0),
            Position(Vec3::new(0.0, -1.0, 0.0)),
            Rotation::IDENTITY,
        ));

        // プレイヤー：ドラゴンの +X 15m 先に静止して立つ。
        let player_pos = Vec3::new(15.0, 1.0, 0.0);
        app.world_mut().spawn((
            Player,
            Character::new(200, 200, 0, 0, 0, Vec3::ONE, Team::Player),
            Transform::from_translation(player_pos),
            GlobalTransform::from_translation(player_pos),
        ));

        // ドラゴン：原点は足元より約9.5m上（DRAGON_FEET_OFFSET）。
        let dragon_pos = Vec3::new(0.0, 9.5, 0.0);
        app.world_mut().spawn((
            Dragon,
            Character::new(1000, 1000, 0, 0, 0, Vec3::splat(6.0), Team::Enemy),
            DragonBehavior::default(),
            DragonActCues::default(),
            DragonSteerPlan::default(),
            Transform::from_translation(dragon_pos),
            GlobalTransform::from_translation(dragon_pos),
            Position(dragon_pos),
            Rotation::IDENTITY,
        ));

        // 物理と FxAssets の初期化を数フレーム待つ。
        for _ in 0..5 {
            app.update();
        }

        // 実際のゲーム（gameplay/mod.rs）と同じ順序でシステムを回す。
        // app.update() は time_system が Time<()> を実時間で上書きするため、
        // システムを直接実行し Time<()> を手動で進める。
        let mut saw_combat_state = false;
        for _ in 0..900 {
            app.world_mut()
                .resource_mut::<Time<()>>()
                .advance_by(std::time::Duration::from_millis(16));
            let _ = app.world_mut().run_system_once(update_dragon_behavior);
            let _ = app.world_mut().run_system_once(update_dragon_stagger);
            let _ = app.world_mut().run_system_once(plan_dragon_steering);
            let _ = app.world_mut().run_system_once(apply_dragon_steering);
            app.world_mut()
                .run_system_once(spawn_dragon_attacks)
                .expect("spawn_dragon_attacks failed");
            let _ = app.world_mut().run_system_once(clamp_dragon_lunge_distance);
            let _ = app.world_mut().run_system_once(update_dragon_lunge);
            let _ = app.world_mut().run_system_once(update_dragon_swoop);
            let _ = app.world_mut().run_system_once(update_dragon_attacks);

            let in_combat = app
                .world_mut()
                .query_filtered::<&DragonBehavior, With<Dragon>>()
                .single(app.world())
                .is_ok_and(|behavior| !matches!(behavior.state, DragonBehaviorState::Idle));
            saw_combat_state |= in_combat;
        }

        let world = app.world_mut();

        // 1) ドラゴンがプレイヤーへ近づいた（水平距離が縮んでいる）。
        let dragon_pos = {
            let mut query = world.query_filtered::<&Transform, With<Dragon>>();
            query.single(world).unwrap().translation
        };
        let horizontal =
            Vec2::new(dragon_pos.x - player_pos.x, dragon_pos.z - player_pos.z).length();
        assert!(
            horizontal < 10.0,
            "ドラゴンがプレイヤーへ近づいていない: dist={horizontal}, pos={dragon_pos:?}"
        );

        // 2) 戦闘状態（テレグラフ/攻撃/硬直/怯み）に一度は入った。
        assert!(saw_combat_state, "ドラゴンが一度も攻撃態勢に入らなかった");

        // 3) プレイヤーがダメージを受けた。
        //    damage_detection（HP反映）はこのテストでは回さないため、
        //    damage_detection_total が蓄積したまま残る。
        let player_damage = {
            let mut query = world.query_filtered::<&Character, With<Player>>();
            query.single(world).unwrap().damage_detection_total
        };
        assert!(
            player_damage > 0,
            "ドラゴンの攻撃がプレイヤーに一度も当たっていない"
        );
    }
}

/// パリィ可能予兆の収束リングを更新する（タイミング層）。
pub fn update_telegraph_timing_rings(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    // B0001 回避: 両クエリとも &mut Transform を触るため
    // Without で互いを排他にする。
    mut query: Query<
        (
            Entity,
            &mut TelegraphTimingRing,
            &mut Transform,
            &MeshMaterial3d<StandardMaterial>,
        ),
        Without<TelegraphEnergyRim>,
    >,
    mut rims: Query<
        (
            Entity,
            &mut TelegraphEnergyRim,
            &mut Transform,
            &MeshMaterial3d<StandardMaterial>,
        ),
        Without<TelegraphTimingRing>,
    >,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if pause_menu.open {
        return;
    }
    for (entity, mut ring, mut transform, mat) in &mut query {
        ring.timer.tick(time.delta());
        let progress = ring.timer.fraction();
        let remaining = (1.0 - progress).clamp(0.0, 1.0);
        let scale = ring.end_scale + (ring.start_scale - ring.end_scale) * remaining;
        transform.scale = Vec3::new(scale, scale * ring.base_z_scale, 1.0);

        if let Some(mut material) = materials.get_mut(&mat.0) {
            let urgency = progress.clamp(0.0, 1.0);
            let alpha = 0.20 + 0.60 * urgency;
            material.base_color =
                Color::srgba(1.0, 0.30 + 0.15 * urgency, 0.15 + 0.12 * urgency, alpha);
        }

        if ring.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }

    // エネルギーリム：脈動しながらマーカー外周をなぞる。
    // 予兆終盤ほど明滅が速く・明るくなる（タイミングリングと同じ
    // urgency カーブを共有する）。
    for (entity, mut rim, mut transform, mat) in &mut rims {
        rim.timer.tick(time.delta());
        let progress = rim.timer.fraction();
        let urgency = progress.clamp(0.0, 1.0);

        let freq = 6.0 + 30.0 * urgency * urgency;
        let pulse = 0.5 + 0.5 * (rim.timer.elapsed_secs() * freq).sin();
        let breathe = 1.0 + 0.045 * pulse;
        transform.scale = Vec3::new(
            rim.radius * 1.06 * breathe,
            rim.radius * rim.stretch * 1.06 * breathe,
            1.0,
        );

        if let Some(mut material) = materials.get_mut(&mat.0) {
            let alpha = (0.12 + 0.50 * urgency) * (0.55 + 0.45 * pulse);
            material.base_color = Color::srgba(
                1.0,
                0.80 + 0.12 * pulse,
                0.42 + 0.18 * urgency,
                alpha.clamp(0.0, 0.85),
            );
        }

        if rim.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}
