use crate::gameplay::breakable::{BreakableBarrel, BreakableLifetime};
use crate::gameplay::character::Character;
use crate::gameplay::character::damage::{AttackHits, Team, ZoneFacing, apply_zone_damage};
use crate::gameplay::combat::CombatState;
use crate::gameplay::constants::{
    ATTACK_ANIM_VARIETY, GREAT_SWORD_ATTACK_ANIMS, SWORD_ATTACK_BLADE_ALIGN,
};
use crate::gameplay::dragon::crystal::BreakableCrystal;
use crate::gameplay::fx::particles::{FxKind, spawn_effect};
use crate::gameplay::run_stats::RunStats;
use crate::gameplay::sound::{play_ice_sword_fly, play_sword_swing};
use crate::gameplay::{Difficulty, Dragon, GameplayEntity};
use bevy::prelude::*;
use rand::Rng;
use std::collections::HashMap;

// ============================================================================
// 攻撃定数
// ============================================================================

// 弱体化：1発あたりのダメージを下げ、クールダウンも combat.rs 側で
// 3.0→4.5秒に延長。終盤の追尾停止（HOMING_SWORD_TRACK_END）と合わせて
// 「当たれば強いが、避ければ完全に空振りする」リスクのある技にする。
pub const HOMING_SWORD_DAMAGE: i32 = 18;
pub const SWORD_ATTACK_DAMAGE: i32 = 15;
/// スイングを4倍に遅くした分、コンボ入力の猶予も伸ばす。
pub const COMBO_WINDOW: f32 = 3.6;
/// コンボの最大段数。これを超えても 20 で頭打ちになる。
pub const COMBO_MAX_STEP: u8 = 20;
/// コンボのキャンセル余裕（クリップ進行度）。ヒットウィンドウ終了後に
/// この分だけ回復モーションを残してから、バッファ入力があれば
/// 攻撃を早期終了して次の振りへ繋ぐ。アニメーションが
/// 止まったポーズで滞留せず、動いたまま次のクリップへ
/// クロスフェードできるようにするための値。
const ATTACK_CANCEL_MARGIN: f32 = 0.12;
/// 早期キャンセルが可能になる最大のアニメーション進行度。
/// ヒットウィンドウ終了 + ATTACK_CANCEL_MARGIN がこの値を超える
/// クリップ（slash5=1.07, jump=1.02, slide=0.97 等）でも、
/// タイマー終了まで待たずに回復末尾を残して次の振りへ繋げる
/// よう上限で丸める。これが無いと slash5（コンボ2段目の基本）
/// は構造上キャンセル不能で、毎回フルの回復モーションを
/// 再生してから次の攻撃に入っていた。
const ATTACK_CANCEL_MAX_PROGRESS: f32 = 0.97;
/// 高段コンボのダメージ上限。
const COMBO_DAMAGE_CAP: i32 = 50;

/// コンボ段階(1〜COMBO_MAX_STEP)に対応する攻撃ダメージ。
/// HUDのコンボ表示でも同じ値を使うため共有化している。
/// 3段目以降は1段ごとに+2ずつ上昇し、COMBO_DAMAGE_CAP で頭打ち。
pub(crate) fn combo_attack_damage(combo_step: u8) -> i32 {
    match combo_step {
        1 => SWORD_ATTACK_DAMAGE,
        2 => 18,
        _ => (22 + (combo_step.saturating_sub(3) as i32) * 2).min(COMBO_DAMAGE_CAP),
    }
}
pub const HOMING_SWORD_DURATION: f32 = 1.2;
/// ホーミング剣がターゲットを追尾し続ける進行度の上限。
/// これ以降は飛行終点を凍結し、ターゲットが動けば空振りする。
/// 終盤まで完全追尾だと「発動さえすれば必中」でリスクが無かったため、
/// 後半は慣性で飛ぶだけの挙動にして回避可能性を持たせる。
pub const HOMING_SWORD_TRACK_END: f32 = 0.55;
/// 近接攻撃1振りの全体尺（秒）。
/// 従来の0.45秒から4倍にし、剣を振る速度を1/4にする。
/// GREAT_SWORD_ATTACK_ANIMS 有効時は使わず、クリップ実尺
/// （`attack_clip_duration`）に合わせる。
pub const SWORD_ATTACK_DURATION: f32 = 1.8;

/// 近接攻撃で再生するスラッシュクリップ（GreatSwordPack 由来）。
/// 状況（空中/移動速度）とコンボ段階に応じて `select_attack_clip` が選ぶ。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AttackClip {
    /// 水平斬撃（1段目の基本）。
    Slash1,
    /// 別方向の斬撃。
    Slash3,
    /// 溜めからの斬撃。
    Slash4,
    /// 回転斬り（2段目の基本）。
    Slash5,
    /// 溜め叩きつけ（3段目の基本）。
    Heavy,
    /// 短い打突。
    Impact,
    /// 回転突進（ダッシュ攻撃・3段目の変化球）。
    Spin,
    /// 滑り込み斬り（ダッシュ攻撃）。
    Slide,
    /// 跳躍叩きつけ（空中攻撃）。
    Jump,
}

impl AttackClip {
    /// 全バリエーション。攻撃キャプチャ（attack_capture）で
    /// 1クリップずつ強制再生するために使う。
    pub const ALL: [Self; 9] = [
        Self::Slash1,
        Self::Slash3,
        Self::Slash4,
        Self::Slash5,
        Self::Heavy,
        Self::Impact,
        Self::Spin,
        Self::Slide,
        Self::Jump,
    ];

    /// コンボ段階だけで決まる基本クリップ（バリエーション無しの既定）。
    pub fn for_step(step: u8) -> Self {
        match step {
            1 => Self::Slash1,
            2 => Self::Slash5,
            _ => Self::Heavy,
        }
    }

    /// クリップの実尺（秒）。`tmp_anim/dump_glb.py` の実測値。
    pub fn duration(self) -> f32 {
        match self {
            Self::Slash1 => 1.30,
            Self::Slash3 => 1.87,
            Self::Slash4 => 1.83,
            Self::Slash5 => 1.47,
            Self::Heavy => 1.23,
            Self::Impact => 0.90,
            Self::Spin => 1.90,
            Self::Slide => 2.17,
            Self::Jump => 2.20,
        }
    }

    /// ヒット判定を有効にするアニメーション進行度 (start, end)。
    /// `tmp_anim/analyze_swing.py` で Hand_R の速度プロファイルを実測し、
    /// 剣が実際に振られる区間だけを残している（溜め・戻りは除外）。
    pub fn hit_window(self) -> (f32, f32) {
        match self {
            // slash1: 溜め(~0.36)の後 0.40-0.56 が斬撃ピーク
            Self::Slash1 => (0.34, 0.66),
            Self::Slash3 => (0.15, 0.65),
            Self::Slash4 => (0.15, 0.75),
            // slash5: 回転斬りで刃が長く触れる（0.18-0.32 と 0.76-0.93 の二山）
            Self::Slash5 => (0.14, 0.95),
            // heavy: 溜め(~0.30)の後 0.34-0.46 が叩きつけ
            Self::Heavy => (0.28, 0.58),
            Self::Impact => (0.30, 0.62),
            Self::Spin => (0.15, 0.70),
            Self::Slide => (0.20, 0.85),
            Self::Jump => (0.35, 0.90),
        }
    }

    /// バッファ入力による早期キャンセルが可能になる進行度。
    /// ヒットウィンドウ終了 + ATTACK_CANCEL_MARGIN を
    /// ATTACK_CANCEL_MAX_PROGRESS で丸めた値。ヒット判定を
    /// 削らずに回復モーションの末尾だけを省略できる地点。
    pub fn cancel_progress(self) -> f32 {
        (self.hit_window().1 + ATTACK_CANCEL_MARGIN).min(ATTACK_CANCEL_MAX_PROGRESS)
    }

    /// 踏み込み距離（メートル）。root_motion.rs が使う。
    /// アーマチュアのルートモーションで既に大きく前進するクリップ
    /// （spin/slide/jump/slash4）は見た目側が動くので小さくする。
    pub fn lunge_distance(self) -> f32 {
        match self {
            Self::Slash1 => ATTACK_LUNGE_DISTANCE_STEP1,
            Self::Slash3 => 0.60,
            Self::Slash4 => 0.30,
            Self::Slash5 => ATTACK_LUNGE_DISTANCE_STEP2,
            Self::Heavy => ATTACK_LUNGE_DISTANCE_STEP3,
            Self::Impact => 0.30,
            Self::Spin => 0.40,
            Self::Slide => 0.30,
            Self::Jump => 0.0,
        }
    }

    /// ヒット判定の半径（剣のグリップ＝Hand_R 位置中心）。
    /// 回転・滑り込み系は刃が大きく回るので広めに取る。
    pub fn hit_radius(self) -> f32 {
        match self {
            Self::Spin => 2.6,
            Self::Slide => 2.4,
            Self::Jump => 2.2,
            _ => SWORD_BLADE_HIT_RADIUS,
        }
    }

    /// 正面コーンの半角（ラジアン）。回転突進は周囲を薙ぐので全方向。
    pub fn hit_angle(self) -> f32 {
        match self {
            Self::Spin => std::f32::consts::PI,
            Self::Slide => 1.4,
            _ => SWORD_ATTACK_FACING_ANGLE,
        }
    }
}

/// 検証用：次の通常攻撃に強制するクリップ。
/// `attack_capture`（KAKEN_ATTACK_CAPTURE）が全パターンを
/// 順に再生するために設定する。None なら状況別のランダム選択。
#[derive(Resource, Default)]
pub struct ForcedAttackClip(pub Option<AttackClip>);

/// 攻撃アニメーションの状況別選択で使う移動速度の閾値（m/s）。
/// MOVE_SPEED=8.0 / DASH_SPEED=12.0 基準：
/// 1.5未満=静止、1.5〜10=移動中、10超=ダッシュ級。
const ATTACK_STILL_SPEED: f32 = 1.5;
const ATTACK_RUSH_SPEED: f32 = 10.0;

/// 状況に応じて攻撃クリップを選ぶ。
///
/// - `ATTACK_ANIM_VARIETY` 無効時：コンボ段階固定（`AttackClip::for_step`）
/// - 空中：必ず跳躍叩きつけ
/// - ダッシュ級の高速移動中：回転突進/滑り込み斬り
/// - 移動中：移動向け斬撃プールからランダム
/// - 静止：コンボ段階ごとのプールからランダム（毎振り変化）
///
/// `exclude` に直前の攻撃クリップを渡すと、同じクリップの
/// 連続選択を避ける。アニメーションノードは1本しかないため
/// 同一クリップの連続再生は巻き戻し＝ポーズの瞬間移動になり、
/// コンボの繋がりが不自然に見える。プールが1種しかない
/// （空中など）場合は除外せずそのまま返す。
pub(crate) fn select_attack_clip(
    step: u8,
    grounded: bool,
    horizontal_speed: f32,
    exclude: Option<AttackClip>,
) -> AttackClip {
    if !ATTACK_ANIM_VARIETY {
        return AttackClip::for_step(step);
    }
    if !grounded {
        return AttackClip::Jump;
    }
    let pool: &[AttackClip] = if horizontal_speed > ATTACK_RUSH_SPEED {
        &[AttackClip::Spin, AttackClip::Slide]
    } else if horizontal_speed > ATTACK_STILL_SPEED {
        &[AttackClip::Slash3, AttackClip::Slash4, AttackClip::Slash5]
    } else {
        match step {
            1 => &[AttackClip::Slash1, AttackClip::Impact],
            2 => &[AttackClip::Slash5, AttackClip::Slash3],
            // 3段目は heavy 主体＋時々回転突進の変化球。
            _ => &[AttackClip::Heavy, AttackClip::Heavy, AttackClip::Spin],
        }
    };
    let mut rng = rand::thread_rng();
    let filtered: Vec<AttackClip> = pool
        .iter()
        .copied()
        .filter(|clip| Some(*clip) != exclude)
        .collect();
    // 除外で空になった場合（プール1種など）は pool 全体から選ぶ。
    if filtered.is_empty() {
        return pool[rng.gen_range(0..pool.len())];
    }
    filtered[rng.gen_range(0..filtered.len())]
}

const ATTACK_LUNGE_DISTANCE_STEP1: f32 = 0.45;
const ATTACK_LUNGE_DISTANCE_STEP2: f32 = 0.55;
const ATTACK_LUNGE_DISTANCE_STEP3: f32 = 0.75;

/// アニメーション攻撃時の敵ヒット半径（剣のグリップ＝Hand_R 位置中心）。
/// 従来の手前ゾーン（半径2.5・中心はプレイヤー前方1.9m）より実測の
/// リーチに寄せつつ、当たり判定の取りこぼしを防ぐためやや広めに取る。
const SWORD_BLADE_HIT_RADIUS: f32 = 2.0;

/// 近接攻撃ゾーンのヒット半径（剣の位置を中心とする）。
pub const SWORD_ATTACK_RADIUS: f32 = 2.5;
/// 近接攻撃が命中する正面コーンの半角（ラジアン）。
/// これを超えて背後・真横にいる敵には当たらない（向きを変えれば届く）。
pub const SWORD_ATTACK_FACING_ANGLE: f32 = 1.1;
/// 近接ゾーン（と剣メッシュ）をプレイヤーの前方に配置する距離。
pub const SWORD_ATTACK_FORWARD_OFFSET: f32 = 1.0;
pub const SWORD_ATTACK_HEIGHT_OFFSET: f32 = 1.0;
const SWORD_ATTACK_SIDE_OFFSET: f32 = 1.25;
/// スイングが終わり手元へ戻り始める進行度。
/// 0.8 だと戻りが全体の2割（0.06s）しかなく一瞬で戻って見えたため、
/// 0.6 にして戻りフェーズを全体の4割（約0.18s）確保する。
pub(crate) const SWORD_ATTACK_RETURN_START: f32 = 0.6;
const SWORD_SWING_PEAK: f32 = 0.48;
pub(super) const SWORD_BLADE_SWING_ANGLE: f32 = 0.75;

/// 滑らかな加減速カーブ（smoothstep）。
/// 振り始め・戻り終わりで速度0になるよう両端を緩やかにする。
fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// 各追尾剣のヒット半径（剣の位置を中心とする）。
pub const HOMING_SWORD_HIT_RADIUS: f32 = 1.5;
/// ホーミング剣が敵ではなく木箱を優先して狙う距離（対象位置からの半径）。
pub const HOMING_SWORD_BARREL_PRIORITY_RADIUS: f32 = 3.0;
/// ロック対象がいない時に剣が飛んでいく「視線の先」の距離。
pub const HOMING_SWORD_FREE_RANGE: f32 = 15.0;
/// ホーミング剣がドラゴンを狙う時の照準高さ（ドラゴン原点=足元からのオフセット）。
/// 胴体中央あたりを指すようにする。
const HOMING_DRAGON_AIM_HEIGHT: f32 = 5.0;
/// ホーミング剣がクリスタルを狙う時の照準高さ（底面原点からのオフセット）。
const HOMING_CRYSTAL_AIM_HEIGHT: f32 = 2.0;

// 剣エンティティはトランスフォーム駆動のヒットゾーン表示であり、物理ボディではない。

#[derive(Component)]
pub struct HomingSword {
    pub target: Entity,

    /// ロック対象がいない時の飛行終点（ワールド座標）。
    /// Some の場合はエンティティを追わずこの点へ向かって
    /// 弧を描かず一直線に飛ぶ（ダメージは `target`＝プレイヤーに
    /// 限定されるため実質不発）。
    pub free_flight_target: Option<Vec3>,

    /// 追尾終了時に凍結した飛行終点。
    /// 進行度が HOMING_SWORD_TRACK_END を超えた時点のターゲット位置を
    /// 記録し、以降はターゲットが動いても追わない（回避可能性）。
    pub frozen_target: Option<Vec3>,

    /// アニメーションタイマー
    pub timer: Timer,

    /// 弧の高さ
    pub arc_radius: f32,

    /// 剣がスポーンした位置
    pub start_position: Vec3,

    /// ベジェ曲線に使う制御点
    pub control_position: Vec3,

    /// 左右のオフセット（-1 / 0 / +1）
    pub side_offset: f32,

    /// ダメージ値
    pub damage: i32,

    /// この剣がすでにヒットした敵（対象ごとに1回のみ）。
    pub hit: AttackHits,
}

#[derive(Component)]
pub struct SwordAttack {
    pub timer: Timer,
    pub damage: i32,

    /// 実際に再生するスラッシュクリップ。状況別選択の結果で、
    /// アニメーション・ヒットウィンドウ・踏み込みはこちらを見る。
    pub clip: AttackClip,

    /// 前フレームの剣（グリップ）ワールド位置。刃をスイング方向へ
    /// 合わせる速度推定に使う。攻撃開始時は None。
    pub sword_prev_pos: Option<Vec3>,

    /// この攻撃がすでにヒットした敵（対象ごとに1回のみ）。
    pub hit: AttackHits,

    /// この振りでコンボを進め済みか（1振りにつき1回だけ）。
    /// 空振りではコンボが増えないよう、実際にダメージが入った時だけ立てる。
    pub combo_registered: bool,

    /// パリィ／JUST回避後のカウンター攻撃フラグ（演出・ログ・統計用）。
    pub is_counter_strike: bool,
    /// ???????????????/?????????????????????
    pub started_while_lmb_held: bool,
    /// ???????????????????????????????????
    pub release_cancel_armed: bool,
}

/// 近接攻撃のヒットゾーン `(中心, 半径)` を返す。無効区間は None。
///
/// - GREAT_SWORD_ATTACK_ANIMS 有効時：剣エンティティ（Hand_R の子）の
///   ワールド位置＝実際の刃の位置を中心にし、アニメの速度プロファイル
///   実測に基づくヒットウィンドウ（`AttackClip::hit_window`）の間だけ有効。
/// - 無効時（従来）：`sword_attack_offset` の手前ゾーンを
///   スイング中（RETURN_START まで）だけ有効にする。
pub(crate) fn sword_attack_zone(
    attack: &SwordAttack,
    sword_world_position: Vec3,
    player_transform: &Transform,
) -> Option<(Vec3, f32)> {
    let progress = attack.timer.fraction();
    if GREAT_SWORD_ATTACK_ANIMS {
        let (start, end) = attack.clip.hit_window();
        if !(start..=end).contains(&progress) {
            return None;
        }
        return Some((sword_world_position, attack.clip.hit_radius()));
    }
    if progress > SWORD_ATTACK_RETURN_START {
        return None;
    }
    Some((
        player_transform.translation + player_transform.rotation * sword_attack_offset(progress),
        SWORD_ATTACK_RADIUS,
    ))
}

pub(crate) fn sword_attack_offset(progress: f32) -> Vec3 {
    let return_start = SWORD_ATTACK_RETURN_START;
    if progress <= return_start {
        let swing_progress = ease_in_out((progress / return_start).clamp(0.0, 1.0));
        let side = -SWORD_ATTACK_SIDE_OFFSET + 2.0 * SWORD_ATTACK_SIDE_OFFSET * swing_progress;
        let forward =
            SWORD_ATTACK_FORWARD_OFFSET + 0.9 * (std::f32::consts::PI * swing_progress).sin();

        Vec3::new(side, SWORD_ATTACK_HEIGHT_OFFSET, -forward)
    } else {
        let return_progress =
            ease_in_out(((progress - return_start) / (1.0 - return_start)).clamp(0.0, 1.0));
        let slash_end = Vec3::new(
            SWORD_ATTACK_SIDE_OFFSET,
            SWORD_ATTACK_HEIGHT_OFFSET,
            -SWORD_ATTACK_FORWARD_OFFSET,
        );
        let hand_position = Vec3::new(0.45, SWORD_ATTACK_HEIGHT_OFFSET, -0.2);
        slash_end.lerp(hand_position, return_progress)
    }
}

/// 追尾する氷の剣を1本スポーンする。
///
/// 剣は：
/// 1. プレイヤーの後方に現れる。
/// 2. インデックスに応じて左右にわずかにオフセットされる。
/// 3. 曲線のベジェ軌道に沿って移動する。
/// 4. ターゲットで終わる。
///
pub fn spawn_homing_sword(
    commands: &mut Commands,
    asset_server: &Res<AssetServer>,
    player_transform: &Transform,
    target_entity: Entity,
    sword_index: usize,
    free_flight_target: Option<Vec3>,
) {
    let sword_scene = asset_server.load(GltfAssetLabel::Scene(0).from_asset("3d/sword.glb"));

    // ------------------------------------------------------------
    // プレイヤー周りの剣の位置
    // ------------------------------------------------------------

    let side_offset = match sword_index {
        0 => -0.8,
        1 => 0.0,
        2 => 0.8,
        _ => 0.0,
    };

    // プレイヤーの後方にスポーン
    let spawn_position = player_transform.translation
        + player_transform.back() * 1.5
        + player_transform.right() * side_offset
        + player_transform.up() * 0.6;
    commands.spawn((
        // 重要：
        // これがないとGLTFシーンは読み込まれるが、
        // スポーンしたエンティティに実際には取り付けられない。
        WorldAssetRoot(sword_scene),
        GameplayEntity,
        Transform {
            translation: spawn_position,
            scale: Vec3::splat(0.5),
            ..default()
        },
        GlobalTransform::default(),
        HomingSword {
            target: target_entity,
            free_flight_target,
            frozen_target: None,

            timer: Timer::from_seconds(HOMING_SWORD_DURATION, TimerMode::Once),

            // 弧の高さ
            arc_radius: 2.5,

            start_position: spawn_position,

            // 一時的な制御位置。
            //
            // 実際のターゲット位置は更新時に計算される。
            control_position: spawn_position,

            side_offset,

            damage: HOMING_SWORD_DAMAGE,

            // ダメージは物理コリジョンではなく update_homing_swords 内の
            // 攻撃ゾーンチェック（apply_zone_damage）で適用される。damage.rs を参照。
            hit: AttackHits {
                targets: Vec::new(),
            },
        },
    ));
}

/// すべての追尾する氷の剣を更新する。
///
/// 二次ベジェ曲線を使う：
///
/// P0 = 開始位置
/// P1 = 制御点
/// P2 = ターゲット位置
///
/// これにより、ターゲットへ直進するのではなく
/// 見た目の弧を描く動きになる。
pub fn update_homing_swords(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    difficulty: Res<Difficulty>,
    mut sword_query: Query<(Entity, &mut Transform, &mut HomingSword)>,
    transform_query: Query<&Transform, Without<HomingSword>>,
    mut characters: Query<(Entity, &mut Character, &GlobalTransform)>,
    barrels: Query<(&GlobalTransform, &BreakableBarrel), Without<BreakableLifetime>>,
    dragon_marker: Query<&Dragon>,
    crystals: Query<&BreakableCrystal>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
) {
    // 追尾剣は他のゲームワールドと共に凍結する（[B3]）。
    if pause_menu.open {
        return;
    }

    for (entity, mut transform, mut homing) in sword_query.iter_mut() {
        homing.timer.tick(time.delta());

        // --------------------------------------------------------
        // 進行度：0.0 -> 1.0
        // --------------------------------------------------------

        let progress = homing.timer.fraction();

        // ロック対象がいない剣は、発動時に決めた「視線の先」の
        // 固定点まで一直線に飛ぶ（追尾も木箱優先もホーミングもなし）。
        // 追尾中の剣も終盤は飛行終点を凍結し、ターゲットの回避を
        // 許す（HOMING_SWORD_TRACK_END 以降は追わない）。
        // 一直線飛行は「ロックなし」の剣だけ。凍結済みの剣は
        // ベジェ曲線のまま固定終点へ向かう（軌道の不連続を防ぐ）。
        let free_flight = homing.free_flight_target.is_some();
        let target_position = if let Some(frozen) = homing.frozen_target {
            frozen
        } else if let Some(point) = homing.free_flight_target {
            point
        } else {
            // --------------------------------------------------------
            // ターゲットのトランスフォームを取得
            // --------------------------------------------------------

            let Ok(target_transform) = transform_query.get(homing.target) else {
                commands.entity(entity).despawn();
                continue;
            };

            let mut target_position = target_transform.translation;

            // 照準の高さ補正：ドラゴンは原点=足元なので胴体中央へ、
            // クリスタルは底面原点なので少し上へ狙う。
            // （そのままだとドラゴンの足元の地面を狙っているように見える）
            if dragon_marker.get(homing.target).is_ok() {
                target_position.y += HOMING_DRAGON_AIM_HEIGHT;
            } else if crystals.get(homing.target).is_ok() {
                target_position.y += HOMING_CRYSTAL_AIM_HEIGHT;
            }

            // ホーミング対象の近くに破壊可能な木箱があれば、そちらを優先して狙う。
            let mut best_barrel: Option<(f32, Vec3)> = None;
            for (barrel_transform, barrel) in &barrels {
                if barrel.broken {
                    continue;
                }
                let barrel_position = barrel_transform.translation() + Vec3::Y * 0.5;
                let distance = barrel_position.distance(target_position);
                if distance <= HOMING_SWORD_BARREL_PRIORITY_RADIUS
                    && best_barrel.is_none_or(|(best, _)| distance < best)
                {
                    best_barrel = Some((distance, barrel_position));
                }
            }
            if let Some((_, barrel_position)) = best_barrel {
                target_position = barrel_position;
            }

            // 追尾終了：この時点の照準位置を飛行終点として凍結する。
            // 以降ターゲットが動けば剣は旧位置へ着き、範囲外なら空振り。
            if progress >= HOMING_SWORD_TRACK_END {
                homing.frozen_target = Some(target_position);
            }
            target_position
        };

        // --------------------------------------------------------
        // ベジェの制御点を構築
        // --------------------------------------------------------

        //
        // 剣の開始位置からターゲットへの方向。
        //
        let travel_direction = (target_position - homing.start_position).normalize_or_zero();

        // 上方向
        let up = Vec3::Y;

        // 横方向。
        //
        // 3本の剣がわずかに異なる軌道を描くようにするために使う。
        let side = if travel_direction.length_squared() > 0.001 {
            travel_direction.cross(up).normalize_or_zero()
        } else {
            Vec3::X
        };

        // 開始とターゲットの中間点
        let middle = homing.start_position + (target_position - homing.start_position) * 0.5;

        // 弧を作る。
        //
        // 中央の剣は主に上向きに進む。
        // 両側の剣にはさらに横方向のオフセットが加わる。
        homing.control_position = middle + up * homing.arc_radius + side * homing.side_offset * 1.5;

        // --------------------------------------------------------
        // 二次ベジェ
        // --------------------------------------------------------

        let p0 = homing.start_position;
        let p1 = homing.control_position;
        let p2 = target_position;

        // 自由飛行（ロックなし）は開始点→目標点の一直線。
        // ロック時は従来通り二次ベジェで弧を描く。
        let position = if free_flight {
            p0.lerp(p2, progress)
        } else {
            let one_minus_t = 1.0 - progress;
            one_minus_t * one_minus_t * p0
                + 2.0 * one_minus_t * progress * p1
                + progress * progress * p2
        };

        transform.translation = position;

        // --------------------------------------------------------
        // 攻撃ゾーンチェック
        // --------------------------------------------------------
        // 剣の位置の届く範囲にいる敵にダメージ。
        // 剣ごとに対象1体につき1回（damage.rs の apply_zone_damage を参照）。
        // 難易度によるダメージ補正（適用時に一括で行う）。
        let damage = difficulty.player_damage(homing.damage);
        let target = homing.target;
        // 追尾剣は「狙った対象にだけ」ダメージを与える。
        // 狙っていない敵（ドラゴンの巨大なヒットボックスに
        // 剣の経路がかかった場合など）には当たらない。
        apply_zone_damage(
            &mut homing.hit,
            position,
            HOMING_SWORD_HIT_RADIUS,
            damage,
            Team::Player,
            None,
            Some(target),
            None,
            &mut characters,
        );

        // --------------------------------------------------------
        // 剣の回転
        // --------------------------------------------------------

        // 曲線上の次の点を計算する。
        //
        // これにより剣は実際に飛んでいる方向へ回転できる。
        let next_progress = (progress + 0.01).min(1.0);

        let next_position = if free_flight {
            p0.lerp(p2, next_progress)
        } else {
            let next_one_minus_t = 1.0 - next_progress;
            next_one_minus_t * next_one_minus_t * p0
                + 2.0 * next_one_minus_t * next_progress * p1
                + next_progress * next_progress * p2
        };

        let direction = (next_position - position).normalize_or_zero();

        if direction.length_squared() > 0.001 {
            transform.look_to(direction, Vec3::Y);
        }

        // --------------------------------------------------------
        // 完了
        // --------------------------------------------------------

        if homing.timer.is_finished() {
            // 剣がターゲットに正確に到達するようにする。
            transform.translation = target_position;

            play_ice_sword_fly(&sound_assets, &sound_settings, &audio);

            commands.entity(entity).despawn();
        }
    }
}

/// 左クリックで剣を前方に振り、正面の敵を斬る。
pub fn handle_normal_attack(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    time: Res<Time>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    capture_lock: Res<crate::gameplay::CaptureInputLock>,
    mut query: Query<
        (
            Entity,
            &mut Character,
            &avian3d::prelude::LinearVelocity,
            &crate::gameplay::ik::IkState,
            &Transform,
        ),
        With<crate::gameplay::Player>,
    >,
    mut commands: Commands,
    held_swords: Query<(Entity, &super::weapon::HeldSword)>,
    forced_clip: Option<Res<ForcedAttackClip>>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Option<Res<bevy_kira_audio::Audio>>,
    mut vfx_events: MessageWriter<crate::vfx::bridge::StylizedVfxEvent>,
    // プレイヤーEntity → 直前に選んだ攻撃クリップ。
    // 次の攻撃で同じクリップを避け、アニメーションの
    // 巻き戻し（ポーズの瞬間移動）を防ぐために使う。
    mut last_attack_clips: Local<HashMap<Entity, AttackClip>>,
) {
    // ポーズメニュー中・キャプチャ中は攻撃しない（[B3]）。
    if pause_menu.open || capture_lock.is_locked() {
        return;
    }

    // ??????????????????????
    let dt = time.delta_secs();

    // 検証用の強制クリップ指定（attack_capture が全パターンを順に再生）。
    let forced_clip = forced_clip.and_then(|forced| forced.0);

    for (player, mut character, velocity, ik_state, player_transform) in &mut query {
        if character.attack_input_buffer_remaining > 0.0 {
            character.attack_input_buffer_remaining =
                (character.attack_input_buffer_remaining - dt).max(0.0);
            if character.attack_input_buffer_remaining == 0.0
                && character.attack_input_buffer_last_event
                    == crate::gameplay::combat::AttackBufferEvent::Buffered
            {
                character.attack_input_buffer_last_event =
                    crate::gameplay::combat::AttackBufferEvent::Expired;
            }
        }

        let attack_pressed = mouse_buttons.just_pressed(MouseButton::Left);
        let attack_held = mouse_buttons.pressed(MouseButton::Left);

        if character.combat_state == CombatState::Attacking {
            // 攻撃中の追加入力、または押しっぱなしをバッファして、
            // 回復の構えで止まらず次の攻撃へ繋げる。
            // just_pressed も見る：押下と離上が同一フレームに収まる
            // 高速タップでは pressed() が false になり、エッジだけの
            // 入力がこぼれてコンボが切れていた（フレームタイミング依存の
            // 入力ロスト）。
            // ??????: just_pressed??????????????????????????????????
            // ??????: pressed/just_pressed ??????????????????
            // ????? tick ? 160ms ???????????????
            if attack_pressed || attack_held {
                let was_active = character.attack_input_buffer_remaining > 0.0;
                character.attack_input_buffer_remaining =
                    crate::gameplay::combat::ATTACK_INPUT_BUFFER_SECS;
                if attack_pressed {
                    character.attack_input_buffer_last_event = if was_active {
                        crate::gameplay::combat::AttackBufferEvent::Replaced
                    } else {
                        crate::gameplay::combat::AttackBufferEvent::Buffered
                    };
                } else if !was_active {
                    character.attack_input_buffer_last_event =
                        crate::gameplay::combat::AttackBufferEvent::Buffered;
                }
            }
            continue;
        }
        if character.combat_state != CombatState::Idle
            || character.parry_recovery > 0.0
            || (character.parry_window > 0.0 && character.parry_counter_timer <= 0.0)
        {
            // ガード・回避・詠唱中、またはパリィ窓中／空振り硬直中は
            // バッファを破棄し、意図しない追撃やパリィ上書きを防ぐ。
            character.attack_input_buffer_remaining = 0.0;
            character.attack_input_buffer_last_event =
                crate::gameplay::combat::AttackBufferEvent::Canceled;
            continue;
        }

        // スheath状態の時は攻撃不可（スラッシュが出ない）。
        // 手動で「納刀状態」フラグが立っているときだけ攻撃不可。
        // 通常の背面シース（自動収納）は攻撃入力時に抜刀されるため、ここではブロックしない。
        if character.sheathed_sword {
            character.attack_input_buffer_remaining = 0.0;
            character.attack_input_buffer_last_event =
                crate::gameplay::combat::AttackBufferEvent::Canceled;
            continue;
        }

        // バッファ済み入力の消化＝連撃の継続。
        // 通常攻撃にクールタイムや連撃回数の上限は設けない。
        let chained = character.attack_input_buffer_remaining > 0.0;
        if chained {
            character.attack_input_buffer_remaining = 0.0;
            character.attack_input_buffer_last_event =
                crate::gameplay::combat::AttackBufferEvent::Consumed;
            character.attack_chain_count = character.attack_chain_count.saturating_add(1);
        } else if attack_pressed {
            // 新規の攻撃開始で連撃カウントをリセット。
            character.attack_chain_count = 1;
        } else {
            continue;
        }

        let Some((sword, _)) = held_swords.iter().find(|(_, held)| held.player == player) else {
            warn!("[Attack] Cannot attack before the right-hand sword is attached");
            continue;
        };

        // コンボは「実際に敵へ当たった時」に update_sword_attacks が
        // 進める。ここでは次段階のダメージだけを先に決めておく。
        let next_step = (character.combo_step + 1).min(COMBO_MAX_STEP).max(1);
        character.combat_state = CombatState::Attacking;
        character.attack_cooldown = character.attack_max_cooldown;

        // 剣を振る音を再生
        if let Some(audio) = audio.as_ref() {
            play_sword_swing(&sound_assets, &sound_settings, audio);
        }

        // アニメーション攻撃はクリップ実尺に合わせ、
        // ヒットウィンドウとアニメの速度プロファイルを同期させる。
        // クリップは空中/移動速度/コンボ段階で状況別に選ぶ。
        let horizontal_speed = Vec3::new(velocity.x, 0.0, velocity.z).length();
        // 検証用の強制指定があればそちらを優先する。
        let exclude = last_attack_clips.get(&player).copied();
        let clip = forced_clip.unwrap_or_else(|| {
            if GREAT_SWORD_ATTACK_ANIMS {
                select_attack_clip(next_step, ik_state.grounded, horizontal_speed, exclude)
            } else {
                AttackClip::for_step(next_step)
            }
        });
        last_attack_clips.insert(player, clip);
        let duration = if GREAT_SWORD_ATTACK_ANIMS {
            clip.duration()
        } else {
            SWORD_ATTACK_DURATION
        };

        // パリィ成功／JUST回避成功後の反撃窓：
        // - パリィ反撃: ×1.6（初撃 counter_strike_ready 消費で専用演出）
        // - 回避反撃: ×1.4（ENABLE_DODGE_COUNTER 有効時）
        let parry_counter = character.parry_counter_timer > 0.0;
        let dodge_counter =
            crate::gameplay::combat::ENABLE_DODGE_COUNTER && character.dodge_counter_timer > 0.0;
        let is_counter_strike = (parry_counter || dodge_counter) && character.counter_strike_ready;
        let counter_bonus = if parry_counter {
            if character.counter_strike_ready {
                character.counter_strike_ready = false;
            }
            super::super::combat::PARRY_COUNTER_DAMAGE_MULTIPLIER
        } else if dodge_counter {
            if character.counter_strike_ready {
                character.counter_strike_ready = false;
            }
            super::super::combat::DODGE_COUNTER_DAMAGE_MULTIPLIER
        } else {
            1.0
        };

        let lmb_held_now = attack_pressed || attack_held;
        commands.entity(sword).insert(SwordAttack {
            timer: Timer::from_seconds(duration, TimerMode::Once),
            damage: (combo_attack_damage(next_step) as f32 * counter_bonus).round() as i32,
            clip,
            sword_prev_pos: None,
            hit: AttackHits {
                targets: Vec::new(),
            },
            combo_registered: false,
            is_counter_strike,
            started_while_lmb_held: lmb_held_now,
            release_cancel_armed: false,
        });

        // Hero Core slash: crescent ribbon arc swung across the facing
        // direction. The ribbon's local XY plane is rotated so its normal
        // points along the player's forward (RotY(PI) maps +Z -> -Z local,
        // i.e. the direction the player faces), keeping the card readable
        // for the behind-the-shoulder camera.
        let forward = player_transform.rotation * Vec3::NEG_Z;
        let slash_pos = player_transform.translation + Vec3::Y * 1.25 + forward * 1.35;
        let slash_scale = if is_counter_strike {
            1.35
        } else if next_step >= COMBO_MAX_STEP {
            1.25
        } else {
            1.0
        };
        vfx_events.write(crate::vfx::bridge::StylizedVfxEvent::Slash {
            position: slash_pos,
            rotation: player_transform.rotation * Quat::from_rotation_y(std::f32::consts::PI),
            scale: slash_scale,
        });
    }
}

/// 剣を前方へ振って敵に当て、振り終わりに手元へ戻す。
///
/// 剣のピボットは手ボーンの子に保ち、柄を支点に刃を振る。
/// 肩から手首までの関節運動も重ね、剣の位置を手からずらさない。
/// ダメージ判定と斬撃エフェクトだけを `sword_attack_offset` の軌道に置く。
pub fn update_sword_attacks(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    settings: Res<crate::menu::settings::GameSettings>,
    difficulty: Res<Difficulty>,
    mut attack_query: Query<
        (
            Entity,
            &mut Transform,
            &GlobalTransform,
            &mut SwordAttack,
            &super::weapon::HeldSword,
        ),
        Without<HomingSword>,
    >,
    player_query: Query<
        &Transform,
        (
            With<crate::gameplay::Player>,
            Without<SwordAttack>,
            Without<super::weapon::HeldSword>,
        ),
    >,
    mut characters: Query<(Entity, &mut Character, &GlobalTransform)>,
    mut run_stats: Option<ResMut<RunStats>>,
    mut vfx_events: MessageWriter<crate::vfx::bridge::StylizedVfxEvent>,
) {
    // ポーズメニュー中はゲームワールド時間が止まる（[B3]）：
    // 攻撃タイマーを動かし続けてはいけない（振りモーションが
    // ポーズメニューの裏で期限切れになる）。
    if pause_menu.open {
        return;
    }

    for (entity, mut sword_transform, sword_global, mut attack, held_sword) in
        attack_query.iter_mut()
    {
        // パリィ／回避キャンセル等で Attacking から抜けていたら
        // 残存ヒットゾーンを即座に破棄する。
        if let Ok((_, character, _)) = characters.get(held_sword.player)
            && character.combat_state != CombatState::Attacking
        {
            sword_transform.rotation = Quat::IDENTITY;
            commands.entity(entity).remove::<SwordAttack>();
            continue;
        }

        // 開発設定: 通常攻撃アニメーション中に左クリックを離すとキャンセル（既定ON）。
        // タップ攻撃を潰さないよう開始直後の猶予を設ける。
        // 次段コンボがバッファ済みの場合はキャンセルしない（既存コンボ連携を優先）。
        // ????: ???????????????ON??
        // - ??????LMB??????????????????????????????????
        // - ?????????????arm??????????????????
        // - ??????????????????????????
        // - ??????????????????????
        const ATTACK_CANCEL_ARM_SECS: f32 = 0.12;
        if settings.attack_cancel_on_release && attack.started_while_lmb_held {
            let lmb_pressed = mouse_buttons.pressed(MouseButton::Left);
            if lmb_pressed && attack.timer.elapsed_secs() >= ATTACK_CANCEL_ARM_SECS {
                attack.release_cancel_armed = true;
            }
            if attack.release_cancel_armed && !lmb_pressed {
                let progress = attack.timer.fraction();
                let (hit_start, hit_end) = attack.clip.hit_window();
                let in_hit_window = progress >= hit_start && progress <= hit_end;
                let buffered = characters
                    .get(held_sword.player)
                    .map(|(_, c, _)| c.attack_input_buffer_remaining > 0.0)
                    .unwrap_or(false);
                if !in_hit_window && !buffered {
                    if let Ok((_, mut character, _)) = characters.get_mut(held_sword.player) {
                        character.combat_state = CombatState::Idle;
                        character.attack_input_buffer_remaining = 0.0;
                        character.attack_input_buffer_last_event =
                            crate::gameplay::combat::AttackBufferEvent::Canceled;
                    }
                    sword_transform.rotation = Quat::IDENTITY;
                    commands.entity(entity).remove::<SwordAttack>();
                    continue;
                }
            }
        }

        attack.timer.tick(time.delta());

        let progress = attack.timer.fraction();
        if GREAT_SWORD_ATTACK_ANIMS {
            // 剣の見た目は Hand_R のアニメーションが動かす。
            // それに加えて、刃先を手のスイング方向へ合わせる
            // プロシージャルな向き補正だけを掛ける（トグル可能）。
            if SWORD_ATTACK_BLADE_ALIGN {
                align_sword_to_swing(
                    &mut sword_transform,
                    sword_global,
                    &mut attack,
                    time.delta_secs(),
                );
            }
        } else {
            sword_transform.rotation =
                Quat::from_rotation_z(SWORD_BLADE_SWING_ANGLE * sword_sweep(progress));
        }

        // ヒットゾーン：アニメーション攻撃は剣の実位置＋実測ウィンドウ、
        // 従来はプレイヤー前方のオフセットゾーン（sword_attack_zone 参照）。
        let zone = player_query
            .get(held_sword.player)
            .ok()
            .and_then(|player_transform| {
                sword_attack_zone(&attack, sword_global.translation(), player_transform)
                    .map(|(center, radius)| (center, radius, *player_transform))
            });

        if let Some((zone_center, zone_radius, player_transform)) = zone {
            // 斬撃中に剣の届く範囲にいる敵全員に、それぞれ一度だけダメージを与える。
            // 正面コーン外の敵は対象外（向きを変えれば当てられる）。
            // 難易度によるダメージ補正（適用時に一括で行う）。
            let damage = difficulty.player_damage(attack.damage);
            let facing = Some(ZoneFacing {
                origin: player_transform.translation,
                forward: player_transform.rotation * Vec3::NEG_Z,
                max_angle: attack.clip.hit_angle(),
            });
            let hits_before = attack.hit.targets.len();
            apply_zone_damage(
                &mut attack.hit,
                zone_center,
                zone_radius,
                damage,
                Team::Player,
                facing,
                None,
                None,
                &mut characters,
            );

            // この振りで初めて敵へ当たった時だけコンボを進める。
            // 空振りでは combo_step/combo_timer を更新しないので、
            // HUDのコンボ表示も最大コンボ記録も「当たり」だけを数える。
            if !attack.combo_registered && attack.hit.targets.len() > hits_before {
                attack.combo_registered = true;
                // Hero Core impact flare at the blade's contact zone.
                // Heavy/finisher clips get an 8-point burst.
                let points = if matches!(attack.clip, AttackClip::Heavy | AttackClip::Spin) {
                    8.0
                } else {
                    4.0
                };
                vfx_events.write(crate::vfx::bridge::StylizedVfxEvent::Impact {
                    position: zone_center + Vec3::Y * 0.9,
                    scale: 0.9,
                    points,
                });
                if let Ok((_, mut character, _)) = characters.get_mut(held_sword.player) {
                    character.combo_step = (character.combo_step + 1).min(COMBO_MAX_STEP);
                    character.combo_timer = COMBO_WINDOW;
                    if attack.is_counter_strike {
                        character.last_defense_result =
                            Some(crate::gameplay::combat::DefenseResultKind::CounterHit);
                        character.last_defense_timer =
                            crate::gameplay::character::damage::DEFENSE_RESULT_DISPLAY_SECS;
                    }
                    if let Some(stats) = run_stats.as_deref_mut() {
                        stats.record_max_combo(character.combo_step);
                    }
                }
            }
        }

        // バッファされたコンボ入力があり、ヒットウィンドウを抜けた
        // 回復フェーズに入っていれば攻撃を早期終了する。
        // 次の攻撃が直後に始まるため、アニメーションクリップが
        // 動いたまま次のクリップへクロスフェードし、
        // 攻撃と攻撃の間が止まって見えない。
        // チェイン上限に達している場合は次の攻撃が始まらないので
        // 通常通り最後まで再生する。
        let chain_ready = characters
            .get(held_sword.player)
            .map(|(_, character, _)| character.attack_input_buffer_remaining > 0.0)
            .unwrap_or(false);
        let cancel_early = GREAT_SWORD_ATTACK_ANIMS
            && chain_ready
            && attack.timer.fraction() > attack.clip.cancel_progress();

        if attack.timer.is_finished() || cancel_early {
            // スイング用の追加回転（プロシージャル／刃方向合わせ）を
            // 手元のキャリブレーション姿勢へ戻す。
            sword_transform.rotation = Quat::IDENTITY;
            commands.entity(entity).remove::<SwordAttack>();
            // 戦闘状態をIdleにリセットする。
            if let Ok((_, mut character, _)) = characters.get_mut(held_sword.player) {
                if character.combat_state == CombatState::Attacking {
                    character.combat_state = CombatState::Idle;
                }
            }
        }
    }
}

// ============================================================================
// 剣をスイング方向へ合わせる
// ============================================================================
//
// アニメーション攻撃では Hand_R の動きが剣を運ぶが、柄に対する刃の向きは
// ロコモーション用キャリビレーションのままなので、溜め斬撃や回転斬りで
// 刃が振り方向を向かず不自然に見える。手（＝剣グリップ）の速度方向を
// スイングの接線とみなし、速度に比例して刃先をその方向へ回す。

/// この速度（m/s）未満では向きを更新しない（溜め・戻りで刃が暴れないように）。
const SWORD_ALIGN_MIN_SPEED: f32 = 0.6;
/// この速度で刃の向き合わせが最大になる（m/s）。
const SWORD_ALIGN_MAX_SPEED: f32 = 3.0;

/// アニメーション攻撃中、剣ピボットのローカル回転を更新して
/// 刃先をスイング方向へ合わせる。`sword_prev_pos` に前フレームの
/// ワールド位置を記録して速度を推定する。
fn align_sword_to_swing(
    sword_transform: &mut Transform,
    sword_global: &GlobalTransform,
    attack: &mut SwordAttack,
    dt: f32,
) {
    let position = sword_global.translation();
    let Some(previous) = attack.sword_prev_pos.replace(position) else {
        return;
    };
    let velocity = (position - previous) / dt.max(f32::EPSILON);
    let speed = velocity.length();
    if speed < SWORD_ALIGN_MIN_SPEED {
        return;
    }

    // ピボット空間での刃方向（weapon.rs のキャリブレーション済み姿勢）。
    let blade_local = super::weapon::sword_model_rotation() * Vec3::NEG_Z;
    let world_rotation = sword_global.rotation();
    let current_blade = world_rotation * blade_local;

    // 速度が速いほど刃をスイング方向へ強く合わせる。
    let align = (speed / SWORD_ALIGN_MAX_SPEED).clamp(0.0, 1.0);
    let desired = current_blade
        .slerp(velocity.normalize_or_zero(), align)
        .normalize_or_zero();
    if desired.length_squared() < 0.5 {
        return;
    }

    // ワールド空間で current_blade → desired へ回す回転を、
    // ハンドボーンのローカル空間に変換してピボットへ適用する。
    // 剣は Hand_R の直下なので hand_world_rot = world_rot * local_rot⁻¹。
    let delta = Quat::from_rotation_arc(current_blade, desired);
    let local = sword_transform.rotation;
    let hand_world_rot = world_rotation * local.inverse();
    sword_transform.rotation = hand_world_rot.inverse() * (delta * world_rotation);
}

// ============================================================================
// 剣振りに連動する腕振り
// ============================================================================
//
// 既存アニメーションの後に関節ごとのローカル回転を加え、握りをずらさずに振る。

/// 腕振りに使う右腕ボーン。標準アニメーションで回転が更新される関節のみ保持する。
#[derive(Component)]
pub struct SwordArmBones {
    pub shoulder: Entity,
    pub upper_arm: Entity,
    pub lower_arm: Entity,
    pub hand: Entity,
}

/// 右肩から手までのボーンをプレイヤーの子孫から探して登録する。
/// 未キーの twist ボーンは毎フレーム回転が蓄積しうるため、前腕回旋は LowerArm_R の
/// 長軸（モデルのローカル Y）に加える。
/// GLTFの子階層は非同期で揃うため、見つかるまで毎フレーム再試行する
/// （attach_sword_to_right_hand と同じ方式）。
pub fn resolve_sword_arm_bones(
    mut commands: Commands,
    players: Query<(Entity, &Children), (With<crate::gameplay::Player>, Without<SwordArmBones>)>,
    children_query: Query<&Children>,
    name_query: Query<&Name>,
) {
    let find_one = |wanted: &str, roots: &[Entity]| -> Option<Entity> {
        let found = super::weapon::find_named_descendants(
            roots,
            wanted,
            |entity| {
                children_query
                    .get(entity)
                    .map(|children| children.iter().collect())
                    .unwrap_or_default()
            },
            |entity, name| name_query.get(entity).is_ok_and(|n| n.as_str() == name),
        );
        (found.len() == 1).then(|| found[0])
    };

    for (player, children) in &players {
        let roots: Vec<Entity> = children.iter().collect();
        let (Some(shoulder), Some(upper_arm), Some(lower_arm), Some(hand)) = (
            find_one("Shoulder_R", &roots),
            find_one("UpperArm_R", &roots),
            find_one("LowerArm_R", &roots),
            find_one("Hand_R", &roots),
        ) else {
            continue;
        };
        commands.entity(player).insert(SwordArmBones {
            shoulder,
            upper_arm,
            lower_arm,
            hand,
        });
    }
}

/// 肩帯の補助回旋は小さくし、上腕が主にスイングするようにする。
const SHOULDER_SWEEP_ANGLE: f32 = 0.20;
const SHOULDER_LIFT_ANGLE: f32 = 0.12;
const UPPER_ARM_SWEEP_ANGLE: f32 = 0.85;
const UPPER_ARM_LIFT_ANGLE: f32 = 0.26;
const UPPER_ARM_TWIST_ANGLE: f32 = 0.18;
const ELBOW_WINDUP_FLEX: f32 = 0.50;
const ELBOW_STRIKE_EXTENSION: f32 = 0.52;
const ELBOW_FOLLOW_FLEX: f32 = 0.18;
const FOREARM_PRONATION_ANGLE: f32 = 0.38;
const WRIST_FLEX_ANGLE: f32 = 0.20;
const WRIST_DEVIATION_ANGLE: f32 = 0.06;
/// 振り始めに短い溜めを作る進行度。
const ARM_WINDUP_END: f32 = 0.16;

#[derive(Clone, Copy)]
struct SwordArmPose {
    shoulder: Quat,
    upper_arm: Quat,
    elbow: Quat,
    forearm_rotation: Quat,
    wrist: Quat,
}

fn sword_sweep(progress: f32) -> f32 {
    let progress = progress.clamp(0.0, 1.0);
    if progress <= ARM_WINDUP_END {
        -ease_in_out(progress / ARM_WINDUP_END)
    } else if progress <= SWORD_SWING_PEAK {
        let swing_progress =
            ease_in_out((progress - ARM_WINDUP_END) / (SWORD_SWING_PEAK - ARM_WINDUP_END));
        2.0 * swing_progress - 1.0
    } else if progress <= SWORD_ATTACK_RETURN_START {
        1.0
    } else {
        let return_progress =
            ease_in_out((progress - SWORD_ATTACK_RETURN_START) / (1.0 - SWORD_ATTACK_RETURN_START));
        1.0 - return_progress
    }
}

fn sword_arm_pose(progress: f32) -> SwordArmPose {
    let progress = progress.clamp(0.0, 1.0);
    let sweep = sword_sweep(progress);
    let lift = (std::f32::consts::PI * progress).sin().max(0.0);

    let strike = ease_in_out(((progress - 0.18) / 0.42).clamp(0.0, 1.0));
    let follow = ease_in_out(((progress - 0.60) / 0.18).clamp(0.0, 1.0));
    let recover = ease_in_out(((progress - 0.78) / 0.22).clamp(0.0, 1.0));
    let recovery = 1.0 - recover;
    let windup = ease_in_out((progress / 0.18).clamp(0.0, 1.0));

    let elbow_flex = (ELBOW_WINDUP_FLEX * windup - ELBOW_STRIKE_EXTENSION * strike
        + ELBOW_FOLLOW_FLEX * follow)
        * recovery;
    let forearm_rotation =
        (0.10 * windup + FOREARM_PRONATION_ANGLE * strike + 0.12 * follow) * recovery;
    let wrist_flex = (0.04 * windup + 0.08 * strike + WRIST_FLEX_ANGLE * follow) * recovery;

    SwordArmPose {
        shoulder: Quat::from_rotation_z(SHOULDER_SWEEP_ANGLE * sweep)
            * Quat::from_rotation_x(-SHOULDER_LIFT_ANGLE * lift),
        upper_arm: Quat::from_rotation_z(UPPER_ARM_SWEEP_ANGLE * sweep)
            * Quat::from_rotation_x(-UPPER_ARM_LIFT_ANGLE * lift)
            * Quat::from_rotation_y(UPPER_ARM_TWIST_ANGLE * sweep),
        elbow: Quat::from_rotation_z(elbow_flex),
        forearm_rotation: Quat::from_rotation_y(forearm_rotation),
        wrist: Quat::from_rotation_z(wrist_flex)
            * Quat::from_rotation_x(WRIST_DEVIATION_ANGLE * sweep * recovery),
    }
}

/// 剣の振りに合わせて右腕を追加回転させる。
/// 呼び出しは PostUpdate の AnimationSystems 以降・
/// TransformSystems::Propagate 以前に行うこと。
pub fn animate_sword_arm_swing(
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    attacks: Query<(&SwordAttack, &super::weapon::HeldSword)>,
    arm_bones: Query<&SwordArmBones>,
    mut bones: Query<&mut Transform, Without<crate::gameplay::Player>>,
) {
    // アニメーション攻撃では腕は実クリップが動かすので補正を掛けない。
    if pause_menu.open || GREAT_SWORD_ATTACK_ANIMS {
        return;
    }

    for (attack, held) in &attacks {
        let Ok(arm) = arm_bones.get(held.player) else {
            continue;
        };

        let pose = sword_arm_pose(attack.timer.fraction());
        for (bone, delta) in [
            (Some(arm.shoulder), pose.shoulder),
            (Some(arm.upper_arm), pose.upper_arm),
            (Some(arm.lower_arm), pose.elbow * pose.forearm_rotation),
            (Some(arm.hand), pose.wrist),
        ] {
            let Some(bone) = bone else {
                continue;
            };
            let Ok(mut transform) = bones.get_mut(bone) else {
                continue;
            };
            transform.rotation *= delta;
        }
    }
}

#[cfg(test)]
mod sword_attack_tests {
    use super::*;
    use crate::gameplay::PauseMenuState;

    #[test]
    fn sword_sweeps_across_the_front_and_returns_to_the_hand() {
        let start = sword_attack_offset(0.0);
        let middle = sword_attack_offset(SWORD_ATTACK_RETURN_START / 2.0);
        let end = sword_attack_offset(SWORD_ATTACK_RETURN_START);
        let hand = sword_attack_offset(1.0);

        assert!(start.x < 0.0);
        assert!(middle.x.abs() < f32::EPSILON);
        assert!(end.x > 0.0);
        assert!(middle.z < start.z);
        assert!(middle.z < end.z);
        assert_eq!(hand, Vec3::new(0.45, SWORD_ATTACK_HEIGHT_OFFSET, -0.2));
    }

    #[test]
    fn sword_blade_draws_back_then_holds_a_slow_follow_through() {
        assert!(sword_sweep(ARM_WINDUP_END) < -0.99);
        assert!(sword_sweep(0.4) > 0.5);
        assert!(sword_sweep(SWORD_SWING_PEAK) > 0.99);
        assert!(sword_sweep(SWORD_ATTACK_RETURN_START) > 0.99);
        assert!(sword_sweep(1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn sword_arm_pose_uses_separate_hinge_and_forearm_axes() {
        let start = sword_arm_pose(0.0);
        let middle = sword_arm_pose(0.4);
        let end = sword_arm_pose(1.0);

        assert!(start.shoulder.abs_diff_eq(Quat::IDENTITY, 1e-5));
        assert!(start.upper_arm.abs_diff_eq(Quat::IDENTITY, 1e-5));
        assert!(start.elbow.abs_diff_eq(Quat::IDENTITY, 1e-5));
        assert!(start.wrist.abs_diff_eq(Quat::IDENTITY, 1e-5));
        assert!(!middle.upper_arm.abs_diff_eq(Quat::IDENTITY, 0.1));
        assert!(!middle.elbow.abs_diff_eq(Quat::IDENTITY, 0.1));
        assert!(!middle.forearm_rotation.abs_diff_eq(Quat::IDENTITY, 0.1));
        assert!(middle.elbow.x.abs() < 1e-5);
        assert!(middle.elbow.y.abs() < 1e-5);
        assert!(middle.forearm_rotation.x.abs() < 1e-5);
        assert!(middle.forearm_rotation.z.abs() < 1e-5);
        assert!(end.shoulder.abs_diff_eq(Quat::IDENTITY, 1e-5));
        assert!(end.upper_arm.abs_diff_eq(Quat::IDENTITY, 1e-5));
        assert!(end.elbow.abs_diff_eq(Quat::IDENTITY, 1e-5));
        assert!(end.forearm_rotation.abs_diff_eq(Quat::IDENTITY, 1e-5));
        assert!(end.wrist.abs_diff_eq(Quat::IDENTITY, 1e-5));
    }

    #[test]
    fn sword_arm_animation_moves_the_chain_without_offsetting_the_grip() {
        let mut app = App::new();
        app.insert_resource(PauseMenuState::default())
            .add_systems(Update, animate_sword_arm_swing);

        let shoulder = app.world_mut().spawn(Transform::default()).id();
        let upper_arm = app
            .world_mut()
            .spawn((Transform::default(), ChildOf(shoulder)))
            .id();
        let lower_arm = app
            .world_mut()
            .spawn((Transform::default(), ChildOf(upper_arm)))
            .id();
        let hand = app
            .world_mut()
            .spawn((Transform::default(), ChildOf(lower_arm)))
            .id();
        let player = app
            .world_mut()
            .spawn(SwordArmBones {
                shoulder,
                upper_arm,
                lower_arm,
                hand,
            })
            .id();

        let mut timer = Timer::from_seconds(SWORD_ATTACK_DURATION, TimerMode::Once);
        timer.tick(std::time::Duration::from_secs_f32(
            SWORD_ATTACK_DURATION * 0.4,
        ));
        let sword = app
            .world_mut()
            .spawn((
                SwordAttack {
                    timer,
                    damage: 10,
                    clip: AttackClip::Slash1,
                    sword_prev_pos: None,
                    hit: AttackHits {
                        targets: Vec::new(),
                    },
                    combo_registered: false,
                    is_counter_strike: false,
                    started_while_lmb_held: false,
                    release_cancel_armed: false,
                },
                super::super::weapon::HeldSword { player },
                Transform::default(),
                ChildOf(hand),
            ))
            .id();

        app.update();

        // GREAT_SWORD_ATTACK_ANIMS 有効時は腕を実クリップが動かすため、
        // プロシージャルな腕補正は掛からずボーンは初期姿勢のまま。
        for bone in [shoulder, upper_arm, lower_arm, hand] {
            assert!(
                app.world()
                    .get::<Transform>(bone)
                    .unwrap()
                    .rotation
                    .abs_diff_eq(Quat::IDENTITY, 0.01)
            );
        }
        let sword_transform = app.world().get::<Transform>(sword).unwrap();
        assert_eq!(sword_transform.translation, Vec3::ZERO);
        assert_eq!(sword_transform.rotation, Quat::IDENTITY);
    }

    /// 持ったまま振る剣攻撃：斬撃ゾーンはプレイヤー正面の弧にあり、
    /// 正面の敵にだけダメージが入ることをECSごと検証する。
    #[test]
    fn sword_attack_hits_only_enemies_inside_the_front_arc() {
        let mut app = App::new();
        app.init_resource::<Time<()>>()
            .insert_resource(PauseMenuState::default())
            .init_resource::<ButtonInput<MouseButton>>()
            .insert_resource(crate::menu::settings::GameSettings {
                attack_cancel_on_release: false,
                ..Default::default()
            })
            .init_resource::<Difficulty>()
            .add_message::<crate::vfx::bridge::StylizedVfxEvent>()
            .add_systems(Update, update_sword_attacks);

        // プレイヤー：回転なし＝正面は -Z。
        let player = app
            .world_mut()
            .spawn((
                crate::gameplay::Player,
                Transform::from_xyz(0.0, 0.0, 0.0),
                GlobalTransform::from_xyz(0.0, 0.0, 0.0),
            ))
            .id();

        // 手のボーン相当（剣の親）。ワールド位置はプレイヤー前方の腰あたり。
        let hand = app
            .world_mut()
            .spawn(GlobalTransform::from_xyz(0.0, 1.0, -0.4))
            .id();

        // 振り途中（進行度0.4）の剣エンティティ。
        // アニメーション攻撃ではゾーン中心は剣のワールド位置なので、
        // プレイヤー正面に振られた刃先の位置を GlobalTransform で再現する。
        let sword = app
            .world_mut()
            .spawn((
                SwordAttack {
                    timer: Timer::from_seconds(SWORD_ATTACK_DURATION, TimerMode::Once),
                    damage: 10,
                    clip: AttackClip::Slash1,
                    sword_prev_pos: None,
                    hit: AttackHits {
                        targets: Vec::new(),
                    },
                    combo_registered: false,
                    is_counter_strike: false,
                    started_while_lmb_held: false,
                    release_cancel_armed: false,
                },
                super::super::weapon::HeldSword { player },
                ChildOf(hand),
                Transform::default(),
                GlobalTransform::from_xyz(0.0, 1.0, -1.2),
            ))
            .id();

        // 敵3体：正面（ヒットするはず）、斜め後ろ（半径内だが正面コーン外）、
        // 真後ろ（半径内だが正面と逆）。
        // ゾーン中心は剣のワールド位置 (0, 1.0, -1.2)、半径 2.0。
        let front = app
            .world_mut()
            .spawn((
                Character::new(100, 100, 0, 0, 0, Vec3::ONE, Team::Enemy),
                GlobalTransform::from_xyz(0.0, 1.0, -1.9),
            ))
            .id();
        let side = app
            .world_mut()
            .spawn((
                Character::new(100, 100, 0, 0, 0, Vec3::ONE, Team::Enemy),
                GlobalTransform::from_xyz(2.0, 1.0, 0.5),
            ))
            .id();
        let behind = app
            .world_mut()
            .spawn((
                Character::new(100, 100, 0, 0, 0, Vec3::ONE, Team::Enemy),
                GlobalTransform::from_xyz(0.0, 1.0, 0.5),
            ))
            .id();

        // タイマーを進行度0.4（スイング中央）まで進めて1フレーム実行。
        app.world_mut()
            .resource_mut::<Time<()>>()
            .advance_by(std::time::Duration::from_secs_f32(
                SWORD_ATTACK_DURATION * 0.4,
            ));
        app.update();

        let damage_of = |app: &App, entity: Entity| {
            app.world()
                .get::<Character>(entity)
                .unwrap()
                .damage_detection_total
        };
        assert_eq!(damage_of(&app, front), 10);
        assert_eq!(damage_of(&app, side), 0);
        assert_eq!(damage_of(&app, behind), 0);
        let sword_transform = app.world().get::<Transform>(sword).unwrap();
        assert_eq!(sword_transform.translation, Vec3::ZERO);
        // アニメーション攻撃では剣へプロシージャル回転を掛けない。
        assert_eq!(sword_transform.rotation, Quat::IDENTITY);
        assert_eq!(sword_transform.scale, Vec3::ONE);
    }

    /// 連撃コンボ：攻撃中のクリックや押しっぱなしはバッファされ、
    /// クールタイムや回数上限なしで次の攻撃へ繋がる。
    #[test]
    fn normal_attack_chains_buffered_input_without_a_chain_limit() {
        let mut app = App::new();
        app.init_resource::<Time<()>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .insert_resource(PauseMenuState::default())
            .insert_resource(crate::gameplay::CaptureInputLock::default())
            .insert_resource(crate::gameplay::sound::SoundAssets::default())
            .insert_resource(crate::gameplay::sound::SoundSettings::from_game_settings(
                &crate::menu::settings::GameSettings::default(),
            ))
            .add_message::<crate::vfx::bridge::StylizedVfxEvent>()
            .add_systems(Update, handle_normal_attack);

        let player = app
            .world_mut()
            .spawn((
                crate::gameplay::Player,
                Character::new(100, 100, 0, 0, 0, Vec3::ONE, Team::Player),
                Transform::default(),
                avian3d::prelude::LinearVelocity(Vec3::ZERO),
                crate::gameplay::ik::IkState {
                    grounded: true,
                    ..default()
                },
            ))
            .id();
        let sword = app
            .world_mut()
            .spawn(super::super::weapon::HeldSword { player })
            .id();

        // ボタンのエッジ状態を手動で進めるヘルパー。
        // `clear` は押下状態を保ったまま just_pressed だけを消すので、
        // 「このフレームだけクリック」を正確に再現できる。
        let click_frame = |app: &mut App| {
            let mut buttons = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            buttons.clear();
            buttons.release(MouseButton::Left);
            buttons.press(MouseButton::Left);
        };
        let neutral_frame = |app: &mut App| {
            let mut buttons = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            buttons.clear();
            buttons.release(MouseButton::Left);
        };
        let finish_attack = |app: &mut App| {
            app.world_mut().entity_mut(sword).remove::<SwordAttack>();
            let mut character = app.world_mut().get_mut::<Character>(player).unwrap();
            character.combat_state = CombatState::Idle;
        };

        let has_sword_attack = |app: &App| app.world().get::<SwordAttack>(sword).is_some();
        let chain_count = |app: &App| {
            app.world()
                .get::<Character>(player)
                .unwrap()
                .attack_chain_count
        };
        let buffered = |app: &App| {
            app.world()
                .get::<Character>(player)
                .unwrap()
                .attack_input_buffer_remaining
                > 0.0
        };

        // --- 1回目：普通にクリックすると攻撃が始まる ---
        neutral_frame(&mut app);
        app.update();
        click_frame(&mut app);
        app.update();
        assert!(has_sword_attack(&app));
        assert_eq!(chain_count(&app), 1);

        // --- 攻撃中にもう一度クリック → バッファされるだけで連鎖はまだ ---
        neutral_frame(&mut app);
        app.update();
        click_frame(&mut app);
        app.update();
        assert!(buffered(&app));
        assert_eq!(chain_count(&app), 1);

        // --- スイング終了を模擬すると、バッファが消化されて
        //     クールタイムに関係なく次の攻撃へ繋がる ---
        finish_attack(&mut app);
        {
            // クールタイムが残っていても連鎖を妨げないことを確認するため
            // わざと大きな値を残す。
            let mut character = app.world_mut().get_mut::<Character>(player).unwrap();
            character.attack_cooldown = 999.0;
        }
        neutral_frame(&mut app);
        app.update();
        assert!(has_sword_attack(&app));
        assert!(!buffered(&app));
        assert_eq!(chain_count(&app), 2);

        // --- 連鎖回数が大きくてもバッファを消化する ---
        finish_attack(&mut app);
        {
            let mut character = app.world_mut().get_mut::<Character>(player).unwrap();
            character.attack_input_buffer_remaining =
                crate::gameplay::combat::ATTACK_INPUT_BUFFER_SECS;
            character.attack_input_buffer_last_event =
                crate::gameplay::combat::AttackBufferEvent::Buffered;
            character.attack_chain_count = u8::MAX;
        }
        neutral_frame(&mut app);
        app.update();
        assert!(has_sword_attack(&app));
        assert!(!buffered(&app));
        assert_eq!(chain_count(&app), u8::MAX);

        // --- 新規クリックはクールタイムを無視して即座に攻撃を始め、
        //     連撃カウントを1にリセットする ---
        finish_attack(&mut app);
        {
            let mut character = app.world_mut().get_mut::<Character>(player).unwrap();
            character.attack_cooldown = 999.0;
        }
        neutral_frame(&mut app);
        app.update();
        click_frame(&mut app);
        app.update();
        assert!(has_sword_attack(&app));
        assert_eq!(chain_count(&app), 1);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
        app.update();
        assert!(
            buffered(&app),
            "holding the attack button should queue a follow-up"
        );
        finish_attack(&mut app);
        neutral_frame(&mut app);
        app.update();
        assert!(has_sword_attack(&app));
        assert_eq!(chain_count(&app), 2);
    }

    /// コンボのキャンセル：バッファ入力がありヒットウィンドウを
    /// 抜けた回復フェーズなら、タイマー終了を待たずに攻撃を
    /// 早期終了して次の振りへ繋ぐ。バッファが無ければ
    /// 最後まで再生される。
    #[test]
    fn buffered_combo_cancels_attack_after_the_hit_window() {
        let mut app = App::new();
        app.init_resource::<Time<()>>()
            .insert_resource(PauseMenuState::default())
            .insert_resource(crate::gameplay::CaptureInputLock::default())
            .init_resource::<ButtonInput<MouseButton>>()
            .insert_resource(crate::menu::settings::GameSettings {
                attack_cancel_on_release: false,
                ..Default::default()
            })
            .init_resource::<Difficulty>()
            .add_message::<crate::vfx::bridge::StylizedVfxEvent>()
            .add_systems(Update, update_sword_attacks);

        let player = app
            .world_mut()
            .spawn((
                crate::gameplay::Player,
                Character::new(100, 100, 0, 0, 0, Vec3::ONE, Team::Player),
                GlobalTransform::from_xyz(0.0, 0.0, 0.0),
            ))
            .id();
        {
            let mut character = app.world_mut().get_mut::<Character>(player).unwrap();
            character.combat_state = CombatState::Attacking;
            character.attack_input_buffer_remaining =
                crate::gameplay::combat::ATTACK_INPUT_BUFFER_SECS;
            character.attack_input_buffer_last_event =
                crate::gameplay::combat::AttackBufferEvent::Buffered;
            character.attack_chain_count = 1;
        }

        // Slash1 のヒットウィンドウ終了(0.66) + 余裕 を越えた進行度。
        // クリップ尺1.30s に対し 1.10s 進めると fraction≈0.846。
        let mut timer = Timer::from_seconds(AttackClip::Slash1.duration(), TimerMode::Once);
        timer.tick(std::time::Duration::from_secs_f32(
            AttackClip::Slash1.duration() * 0.85,
        ));
        let sword = app
            .world_mut()
            .spawn((
                SwordAttack {
                    timer,
                    damage: 10,
                    clip: AttackClip::Slash1,
                    sword_prev_pos: None,
                    hit: AttackHits {
                        targets: Vec::new(),
                    },
                    combo_registered: false,
                    is_counter_strike: false,
                    started_while_lmb_held: false,
                    release_cancel_armed: false,
                },
                super::super::weapon::HeldSword { player },
                Transform::default(),
                GlobalTransform::default(),
            ))
            .id();

        app.update();

        // 早期終了：SwordAttack が外れて Idle に戻る。
        assert!(app.world().get::<SwordAttack>(sword).is_none());
        let character = app.world().get::<Character>(player).unwrap();
        assert_eq!(character.combat_state, CombatState::Idle);
        // バッファは次の攻撃へ引き継ぐため残る。
        assert!(character.attack_input_buffer_remaining > 0.0);

        // --- バッファが無ければ同じ進行度でも最後まで再生される ---
        {
            let mut character = app.world_mut().get_mut::<Character>(player).unwrap();
            character.combat_state = CombatState::Attacking;
            character.attack_input_buffer_remaining = 0.0;
            character.attack_input_buffer_last_event =
                crate::gameplay::combat::AttackBufferEvent::Canceled;
        }
        let mut timer = Timer::from_seconds(AttackClip::Slash1.duration(), TimerMode::Once);
        timer.tick(std::time::Duration::from_secs_f32(
            AttackClip::Slash1.duration() * 0.85,
        ));
        let sword2 = app
            .world_mut()
            .spawn((
                SwordAttack {
                    timer,
                    damage: 10,
                    clip: AttackClip::Slash1,
                    sword_prev_pos: None,
                    hit: AttackHits {
                        targets: Vec::new(),
                    },
                    combo_registered: false,
                    is_counter_strike: false,
                    started_while_lmb_held: false,
                    release_cancel_armed: false,
                },
                super::super::weapon::HeldSword { player },
                Transform::default(),
                GlobalTransform::default(),
            ))
            .id();

        app.update();

        assert!(app.world().get::<SwordAttack>(sword2).is_some());
        let character = app.world().get::<Character>(player).unwrap();
        assert_eq!(character.combat_state, CombatState::Attacking);
    }
}

/// Handle the parry action (Right Mouse Button, edge-triggered).
///
/// Parry is bound STRICTLY to `just_pressed(Right)`: there is no
/// hold-to-guard and no passive block. Holding the button does nothing
/// after the first frame, and the parry window never stays open while
/// held. Each attempt spends parry stamina and is locked out while
/// recovering from a previous whiff.
pub fn handle_parry(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    pause_menu: Res<crate::gameplay::PauseMenuState>,
    capture_lock: Res<crate::gameplay::CaptureInputLock>,
    mut commands: Commands,
    mut query: Query<(Entity, &mut Character, &Transform), With<crate::gameplay::Player>>,
    active_attacks: Query<(&SwordAttack, &super::weapon::HeldSword)>,
    sound_assets: Res<crate::gameplay::sound::SoundAssets>,
    sound_settings: Res<crate::gameplay::sound::SoundSettings>,
    audio: Res<bevy_kira_audio::Audio>,
    fx_assets: Option<Res<crate::gameplay::fx::particles::FxAssets>>,
    settings: Option<Res<crate::menu::settings::GameSettings>>,
    mut run_stats: Option<ResMut<crate::gameplay::run_stats::RunStats>>,
    mut vfx_events: MessageWriter<crate::vfx::bridge::StylizedVfxEvent>,
) {
    // Parry state uses game world time, so pause menu stops it ([B3]).
    // User input is ignored during capture.
    if pause_menu.open || capture_lock.is_locked() {
        return;
    }

    for (player_entity, mut character, transform) in query.iter_mut() {
        if character.parry_cooldown > 0.0
            || character.parry_recovery > 0.0
            || !mouse_buttons.just_pressed(MouseButton::Right)
        {
            continue;
        }

        // 白銀の城式：攻撃中・詠唱中の終盤からパリィで割り込み可能にする。
        let can_cancel = if crate::gameplay::combat::ENABLE_PARRY_CANCEL {
            match character.combat_state {
                CombatState::Idle => true,
                CombatState::Attacking => active_attacks
                    .iter()
                    .find(|(_, held)| held.player == player_entity)
                    .is_some_and(|(atk, _)| {
                        atk.timer.fraction()
                            >= crate::gameplay::combat::ATTACK_PARRY_CANCEL_PROGRESS
                    }),
                CombatState::CastingSkillA | CombatState::CastingSkillB => {
                    character.skill_condition.time
                        >= crate::gameplay::combat::SKILL_PARRY_CANCEL_SECS as f64
                }
                CombatState::Dodging => false,
            }
        } else {
            character.combat_state == CombatState::Idle
        };
        if !can_cancel {
            continue;
        }

        // Anti-mash gate: each attempt costs unified combat stamina.
        if character.parry_stamina < super::super::combat::PARRY_STAMINA_COST {
            character.stamina_flash_timer = crate::gameplay::combat::STAMINA_FLASH_SECS;
            character.stamina_depleted_count = character.stamina_depleted_count.saturating_add(1);
            character.last_defense_result =
                Some(crate::gameplay::combat::DefenseResultKind::StaminaDepleted);
            character.last_defense_timer =
                crate::gameplay::character::damage::DEFENSE_RESULT_DISPLAY_SECS;
            continue;
        }

        // キャンセル発動時は Idle へ戻し、攻撃バッファを破棄する
        // （SwordAttack の破棄は update_sword_attacks が自動実行）。
        if character.combat_state != CombatState::Idle {
            character.combat_state = CombatState::Idle;
            character.attack_input_buffer_remaining = 0.0;
            character.attack_input_buffer_last_event =
                crate::gameplay::combat::AttackBufferEvent::Canceled;
        }

        character.parry_stamina =
            (character.parry_stamina - super::super::combat::PARRY_STAMINA_COST).max(0.0);
        character.parry_stamina_delay = super::super::combat::COMBAT_STAMINA_REGEN_DELAY;

        // Count the attempt for the result-screen success rate.
        if let Some(stats) = run_stats.as_deref_mut() {
            stats.record_parry_attempt();
        }

        character.parry_window = super::super::combat::PARRY_WINDOW_SECS;
        character.parry_cooldown = super::super::combat::PARRY_COOLDOWN_SECS;

        // 入力受付フィードバック（成功演出とは別物）。
        // 成功時の大きな金色衝撃波/ PARRY! /スローパルスとは区別するため控えめにする。
        crate::gameplay::sound::play_combat_wind_cut(&sound_assets, &sound_settings, &audio);
        if let (Some(fx), Some(settings)) = (fx_assets.as_deref(), settings.as_deref())
            && settings.fx_parry_effect_enabled
        {
            spawn_effect(
                &mut commands,
                fx,
                FxKind::Guard,
                transform.translation + Vec3::Y * 1.2,
            );
        }
    }
}
