//! パリィ／回避メカニクスの動画撮影キャプチャ（開発/テスト専用）。
//!
//! `KAKEN_PARRY_CAPTURE` 環境変数または実行中の `5` キーで開始し、
//! `6` キーでキャンセル/リセットする。ドラゴン戦テスト
//! （`KAKEN_DRAGON_TEST` 相当）を自動で有効化する。
//!
//! ドラゴンの全5技について、テレグラフ→攻撃→回復を1フレームずつ連写する。
//! パリィ可能な技（噛みつき/尻尾払い）ではプレイヤーのパリィ窓を
//! 判定中は常に開いた状態に保ち、成功時のリング・「PARRY!」ポップアップ・
//! 反射ダメージを撮る。パリィ不可の技（ブレス/突進/急降下）では
//! ヒット直前に回避状態へ遷移させ、ジャスト回避のスローモーションを撮る。
//!
//! 出力: `captures/parry_<技名>.mp4`（parry_bite / parry_tail_sweep /
//! dodge_breath / dodge_charge / dodge_swoop）。連写フレームは
//! `captures/parry_frames/<技名>/` に残り、エンコード後に削除される。
//!
//! 通常プレイには一切影響しない。トリガーされるまで全システムは
//! 早期 return し、スクリーンショットも生成されない。

use avian3d::prelude::{LinearVelocity, Position};
use bevy::prelude::*;
use bevy::render::view::window::screenshot::{Screenshot, save_to_disk};

use super::camera::TpsCamera;
use super::combat::{CombatState, PARRY_COOLDOWN_SECS, PARRY_WINDOW_SECS};
use super::combat_selftest::DragonArenaTest;
use super::dragon::{
    DragonAct, DragonActCues, DragonBehavior, DragonBehaviorState, DragonSpawnIntro,
};
use super::dragon_capture::{force_telegraph, place_player_for_act, restore_hud};
use super::fx::particles::{self, FxAssets};
use super::scene::PlayerColliderInitialized;
use super::{DASH_SPEED, Dragon, JUMP_SPEED, LookAngles, PauseMenuState, Player};
use crate::AppState;
use crate::menu::hud::hp::HpBarsRoot;
use crate::menu::hud::objective::ObjectiveIndicatorRoot;
use crate::menu::hud::quest::QuestLogRoot;
use crate::menu::hud::skill::{ComboDisplayRoot, SkillHudRoot};
use crate::menu::hud::tutorial::{ControlsTutorialRoot, TutorialCamera};
use crate::menu::settings::GameSettings;

const CAPTURE_ROOT: &str = "captures";
/// 技ごとの連写フレーム保存先（`captures/parry_frames/<name>/`）。
const FRAMES_SUBDIR: &str = "parry_frames";
/// プレイヤーを技に応じた位置へ配置してから発動までの安定化フレーム数。
const SETUP_FRAMES: u32 = 45;
/// 1技の撮影終了後、次の技へ移るまでのインターバルフレーム数。
const GAP_FRAMES: u32 = 25;
/// 1技あたりの連写フレーム数の上限（ハング時の保険。通常は状態遷移で終了）。
const ACTION_TIMEOUT_FRAMES: u32 = 2400;
/// 動画化する際のfps（スクリーンショット読み戻しで実測約18fps）。
const VIDEO_FPS: &str = "18";
/// 回避ロールの初速係数（movement.rs の PLAYER_DODGE_SPEED_MULTIPLIER と同値）。
const DODGE_SPEED_MULTIPLIER: f32 = 1.5;

/// 撮影対象の技と、ドラゴンからの水平距離[m]。
/// `name` は出力ファイル名（`captures/<name>.mp4`）にも使う。
struct ActShot {
    act: DragonAct,
    name: &'static str,
    distance: f32,
}

const ACT_SHOTS: &[ActShot] = &[
    ActShot {
        act: DragonAct::Breath,
        name: "dodge_breath",
        distance: 18.0,
    },
    ActShot {
        act: DragonAct::Charge,
        name: "dodge_charge",
        distance: 18.0,
    },
    ActShot {
        act: DragonAct::TailSweep,
        name: "parry_tail_sweep",
        distance: 7.0,
    },
    ActShot {
        act: DragonAct::Bite,
        name: "parry_bite",
        distance: 4.0,
    },
    ActShot {
        act: DragonAct::Swoop,
        name: "dodge_swoop",
        // SWOOP_TRAVEL(10m) より内側に置く。15m だとドラゴンの
        // 着地点がプレイヤーの5m手前になり範囲ダメージ(半径4m)が
        // 完全に外れてしまう。
        distance: 9.0,
    },
];
const ACT_COUNT: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParryCapturePhase {
    /// 未トリガー。全システムが早期 return する。
    Idle,
    /// ドラゴン出現＋出現シーケンス終了＋プレイヤー配置完了を待つ。
    WaitReady,
    /// プレイヤーを技に応じた位置へテレポートし、HPを全快にする。
    Setup { act: usize },
    /// テレグラフを強制開始し、Idle復帰まで連写する。
    Action { act: usize },
    /// 技と技の間のインターバル。
    Gap { next: usize },
    /// 全技の撮影完了。
    Done,
}

#[derive(Resource)]
struct ParryCaptureDirector {
    phase: ParryCapturePhase,
    /// 各フェーズ内のフレームカウンタ。
    frames: u32,
    /// 現在の Action で Attack/Recover を経たか（Idle復帰判定用）。
    seen_attack: bool,
    /// パリィ不可技でジャスト回避を発火済みか（1技1回だけ）。
    dodge_triggered: bool,
    /// 各技で保存したフレーム数（エンコード用）。
    recorded: [u32; ACT_COUNT],
    /// 完了後の再トリガーを防ぐフラグ。
    finished: bool,
}

impl Default for ParryCaptureDirector {
    fn default() -> Self {
        Self {
            phase: ParryCapturePhase::Idle,
            frames: 0,
            seen_attack: false,
            dodge_triggered: false,
            recorded: [0; ACT_COUNT],
            finished: false,
        }
    }
}

/// 起動時に一度だけ評価する自動開始フラグ。
#[derive(Resource, Default)]
struct ParryCaptureAutostart(bool);

pub struct ParryCapturePlugin;

impl Plugin for ParryCapturePlugin {
    fn build(&self, app: &mut App) {
        let autostart = std::env::var_os("KAKEN_PARRY_CAPTURE").is_some_and(|v| {
            let s = v.to_string_lossy().trim().to_ascii_lowercase();
            !(s.is_empty() || s == "0" || s == "false" || s == "off" || s == "disable")
        });
        app.insert_resource(ParryCaptureAutostart(autostart))
            .init_resource::<ParryCaptureDirector>()
            .add_systems(Update, parry_capture_trigger)
            .add_systems(
                Update,
                // TPSカメラ・画面シェイクの後に走らせ、撮影用カメラ
                // オーバーライドが上書きされないようにする。
                parry_capture_director
                    .run_if(in_state(crate::AppState::InGame))
                    .after(super::camera::camera_orbit_and_follow)
                    .after(super::camera::apply_screen_shake)
                    // パリィ窓・pending_unparryable の更新は、ドラゴンの
                    // 攻撃ゾーン適用の「後」かつ damage_detection の「前」に
                    // 置く。こうしないと同一フレーム内でゾーンが立てた
                    // pending_unparryable を消し損ねてパリィが不発になる。
                    .after(super::dragon::attack::update_dragon_fire_blasts)
                    .before(super::character::damage::damage_detection),
            )
            // キャプチャ中はプレイヤー操作をロックする（毎フレーム同期）。
            .add_systems(Update, sync_parry_capture_input_lock)
            // パリィ反射でドラゴンが撮影途中に倒れないようHPを維持する。
            // director とは別システムにする（&mut Character が
            // player_query と B0001 競合するため）。
            .add_systems(
                Update,
                refill_capture_dragon_hp.run_if(in_state(crate::AppState::InGame)),
            );
    }
}

/// キャプチャ進行中はドラゴンのHPを毎フレーム全快に保つ。
fn refill_capture_dragon_hp(
    director: Res<ParryCaptureDirector>,
    mut query: Query<&mut super::Character, With<Dragon>>,
) {
    if matches!(
        director.phase,
        ParryCapturePhase::Idle | ParryCapturePhase::Done
    ) {
        return;
    }
    for mut character in query.iter_mut() {
        character.hp = character.max_hp;
    }
}

/// キャプチャ対象フレームを1枚キューする。
fn queue_parry_screenshot(commands: &mut Commands, act_name: &str, index: u32) {
    let path = std::path::Path::new(CAPTURE_ROOT)
        .join(FRAMES_SUBDIR)
        .join(act_name)
        .join(format!("frame_{index:04}.png"));
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
}

/// キャプチャの進行状態に合わせて `CaptureInputLock.parry_capture` を同期する。
fn sync_parry_capture_input_lock(
    director: Res<ParryCaptureDirector>,
    mut lock: ResMut<super::CaptureInputLock>,
) {
    lock.parry_capture = !matches!(
        director.phase,
        ParryCapturePhase::Idle | ParryCapturePhase::Done
    );
}

/// `5` キーで開始、`6` キーでキャンセル/リセット。
/// 進行中・完了後の再トリガーは無視して二重起動を防ぐ。
fn parry_capture_trigger(
    keys: Res<ButtonInput<KeyCode>>,
    autostart: Res<ParryCaptureAutostart>,
    app_state: Res<State<AppState>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut director: ResMut<ParryCaptureDirector>,
    // キャプチャ中に隠したHUDをキャンセル時に戻すためのクエリ。
    mut hud_roots: Query<
        &mut Visibility,
        Or<(
            With<SkillHudRoot>,
            With<ComboDisplayRoot>,
            With<QuestLogRoot>,
            With<ObjectiveIndicatorRoot>,
            With<HpBarsRoot>,
        )>,
    >,
) {
    // `6` キー：進行中なら中断してHUDを復帰、完了後なら最初からやり直せるようにする。
    if keys.just_pressed(KeyCode::Digit6) {
        if director.phase != ParryCapturePhase::Idle || director.finished {
            for mut v in &mut hud_roots {
                *v = Visibility::Inherited;
            }
            director.phase = ParryCapturePhase::Idle;
            director.frames = 0;
            director.seen_attack = false;
            director.dodge_triggered = false;
            director.finished = false;
            info!("[ParryCapture] sequence cancelled/reset");
        }
        return;
    }

    // オートスタートでタイトルに留まっている間は Loading へ進め続ける
    // （スタートボタンと同じ StartMenu→Loading→InGame の遷移）。
    if autostart.0
        && director.phase == ParryCapturePhase::WaitReady
        && *app_state.get() == AppState::StartMenu
    {
        next_state.set(AppState::Loading);
    }

    if director.finished {
        return;
    }
    let manual = keys.just_pressed(KeyCode::Digit5);
    if !(autostart.0 || manual) || director.phase != ParryCapturePhase::Idle {
        return;
    }

    // 出力ディレクトリを先に作る（失敗してもキャプチャ自体は続行）。
    for shot in ACT_SHOTS {
        let _ = std::fs::create_dir_all(
            std::path::Path::new(CAPTURE_ROOT)
                .join(FRAMES_SUBDIR)
                .join(shot.name),
        );
    }

    info!(
        "[ParryCapture] sequence started (trigger: {})",
        if manual { "key '5'" } else { "autostart" }
    );
    director.frames = 0;
    director.phase = ParryCapturePhase::WaitReady;
}

/// パリィキャプチャの状態機械。
/// dragon_capture と同じく `DragonBehavior` を直接 `Telegraph(act)` に
/// 遷移させ、あとは通常の状態機械に任せる。違いはプレイヤー側で、
/// パリィ可能技ではパリィ窓を維持し、パリィ不可技では回避を発火する。
#[allow(clippy::too_many_arguments)]
fn parry_capture_director(
    mut commands: Commands,
    mut director: ResMut<ParryCaptureDirector>,
    pause_menu: Res<PauseMenuState>,
    // ドラゴン（出現シーケンス中は行動システムと同じく除外する）。
    mut dragon_query: Query<
        (&Transform, &mut DragonBehavior, &mut DragonActCues),
        (With<Dragon>, Without<DragonSpawnIntro>, Without<Player>),
    >,
    // 急降下（Swoop）の飛行進捗。着地ダメージが飛行終盤に来るため、
    // ジャスト回避の発火タイミングに使う（読み取り専用なので競合しない）。
    swoop_query: Query<&super::dragon::attack::DragonSwoop, With<Dragon>>,
    spawn_intro_query: Query<(), With<DragonSpawnIntro>>,
    dragon_test: Option<Res<DragonArenaTest>>,
    // プレイヤーのテレポート・回復・パリィ/回避制御用。
    mut player_query: Query<
        (
            &mut Transform,
            &mut Position,
            &mut LinearVelocity,
            &mut LookAngles,
            &mut super::Character,
            Option<&mut super::player::PlayerRecoveryCheckpoint>,
            Option<&PlayerColliderInitialized>,
        ),
        With<Player>,
    >,
    // チュートリアルオーバーレイ。キャプチャ中は撤去する。
    tutorial_entities: Query<
        Entity,
        Or<(With<ControlsTutorialRoot>, With<TutorialCamera>)>,
    >,
    // シネマティック撮影用にカメラを直接制御する。
    mut camera_query: Query<
        &mut Transform,
        (With<TpsCamera>, Without<Player>, Without<Dragon>),
    >,
    // パーティクル/連写で邪魔になるHUDルート。
    mut hud_roots: Query<
        &mut Visibility,
        Or<(
            With<SkillHudRoot>,
            With<ComboDisplayRoot>,
            With<QuestLogRoot>,
            With<ObjectiveIndicatorRoot>,
            With<HpBarsRoot>,
        )>,
    >,
    fx_assets: Option<Res<FxAssets>>,
    settings: Option<Res<GameSettings>>,
) {
    if matches!(
        director.phase,
        ParryCapturePhase::Idle | ParryCapturePhase::Done
    ) {
        return;
    }
    if pause_menu.open {
        return;
    }
    director.frames += 1;

    // キャプチャ中はチュートリアルオーバーレイを常に撤去する
    // （キー注入がないため dismiss_controls_tutorial が発火しない）。
    for entity in &tutorial_entities {
        commands.entity(entity).despawn();
    }

    // 戦闘フェーズ（配置〜技〜隙間）ではプレイヤーHPを毎フレーム全快に保つ。
    // ドラゴンの残留ヒットゾーンが隙間中に当たっても撮影が止まらないようにする。
    let in_combat_phase = matches!(
        director.phase,
        ParryCapturePhase::Setup { .. }
            | ParryCapturePhase::Action { .. }
            | ParryCapturePhase::Gap { .. }
    );

    // パリィ可能技の撮影コンテキストではパリィ窓を常に開いた状態に保つ。
    // テールスイープ等のヒットゾーンは Recover/Idle 直前まで残るため、
    // Telegraph/Attack だけでなく Gap（前技の余韻）まで維持して
    // 取りこぼしを防ぐ。
    let parry_context = match director.phase {
        ParryCapturePhase::Setup { act } | ParryCapturePhase::Action { act } => {
            // 現在の技に加え、直前の技がパリィ可能ならその残留
            // ヒットゾーンに備えて窓を維持する。
            ACT_SHOTS[act].act.is_parryable()
                || (act > 0 && ACT_SHOTS[act - 1].act.is_parryable())
        }
        // Gap{next} は act = next-1 の撮影直後。
        ParryCapturePhase::Gap { next } => ACT_SHOTS[next - 1].act.is_parryable(),
        _ => false,
    };

    if in_combat_phase || parry_context {
        for (_, _, _, _, mut character, _, _) in player_query.iter_mut() {
            if in_combat_phase {
                character.hp = character.max_hp;
            }
            if parry_context {
                character.parry_window = PARRY_WINDOW_SECS;
                character.pending_unparryable = false;
            }
        }
    }

    match director.phase {
        ParryCapturePhase::Idle | ParryCapturePhase::Done => {}

        // --- ドラゴン出現待ち ---
        ParryCapturePhase::WaitReady => {
            let dragon_ready = !dragon_query.is_empty() && spawn_intro_query.is_empty();
            let player_ready = dragon_test
                .as_ref()
                .map(|test| test.player_placed)
                .unwrap_or(true);
            if dragon_ready && player_ready {
                // HUDを隠してクリーンな映像にする。
                for mut v in &mut hud_roots {
                    *v = Visibility::Hidden;
                }
                director.phase = ParryCapturePhase::Setup { act: 0 };
                director.frames = 0;
            }
        }

        // --- プレイヤー配置 ---
        ParryCapturePhase::Setup { act } => {
            if let Ok((dragon_transform, _, _)) = dragon_query.single() {
                let player_pos = player_query
                    .iter()
                    .next()
                    .map(|(transform, ..)| transform.translation)
                    .unwrap_or(dragon_transform.translation);
                frame_parry_camera(&mut camera_query, dragon_transform, player_pos);
            }
            if director.frames == 1 {
                let distance = ACT_SHOTS[act].distance;
                place_player_for_act(
                    &mut dragon_query,
                    &mut player_query,
                    distance,
                );
            }
            // ドラゴンが勝手に技を選ばないようクールダウンを伸ばしておく
            // （各技の発動時に 0 へ戻す）。
            if let Ok((_, mut behavior, _)) = dragon_query.single_mut() {
                behavior.cooldown_timer = 999.0;
            }
            if director.frames >= SETUP_FRAMES {
                director.phase = ParryCapturePhase::Action { act };
                director.frames = 0;
                director.seen_attack = false;
                director.dodge_triggered = false;
            }
        }

        // --- 技の連写 ---
        ParryCapturePhase::Action { act } => {
            let shot = &ACT_SHOTS[act];
            let act_parryable = shot.act.is_parryable();
            let Ok((dragon_transform, mut behavior, mut cues)) =
                dragon_query.single_mut()
            else {
                // ドラゴンが消えた（死亡など）→ 中断して完了扱い。
                director.phase = ParryCapturePhase::Done;
                director.finished = true;
                restore_hud(&mut hud_roots);
                spawn_parry_encode(director.recorded);
                warn!("[ParryCapture] dragon lost during capture; aborting");
                return;
            };

            let player_pos = player_query
                .iter()
                .next()
                .map(|(transform, ..)| transform.translation)
                .unwrap_or(dragon_transform.translation);
            frame_parry_camera(&mut camera_query, dragon_transform, player_pos);

            // 最初のフレームでテレグラフを強制開始する。
            if director.frames == 1 {
                force_telegraph(&mut behavior, &mut cues, shot.act);

                // パリィ可能技：構えた瞬間の火花を1回だけ出す
                // （実際の右クリック入力はロック中なので直接再現する）。
                if act_parryable {
                    if let Ok((transform, _, _, _, mut character, _, _)) =
                        player_query.single_mut()
                    {
                        character.parry_window = PARRY_WINDOW_SECS;
                        character.parry_cooldown = PARRY_COOLDOWN_SECS;
                        if settings
                            .as_deref()
                            .is_none_or(|s| s.fx_parry_effect_enabled)
                            && let Some(fx) = fx_assets.as_deref()
                        {
                            particles::spawn_effect(
                                &mut commands,
                                fx,
                                particles::FxKind::Guard,
                                transform.translation + Vec3::Y * 1.2,
                            );
                        }
                    }
                }
            }

            // パリィ不可技：攻撃が始まった瞬間に回避を開始し、
            // ジャスト回避（無効化＋スローモーション）を成立させる。
            // ただし急降下（Swoop）は着地ダメージが飛行終盤に来るため、
            // 着地が近づいてから回避を開始する（早すぎると
            // ロールアニメーションが終わってしまう）。
            if !act_parryable && !director.dodge_triggered {
                let swoop_progress = shot
                    .act
                    .eq(&DragonAct::Swoop)
                    .then(|| {
                        swoop_query.iter().next().map(|s| {
                            (s.elapsed / s.duration.max(0.001)).clamp(0.0, 1.0)
                        })
                    })
                    .flatten();
                // Swoop は DragonSwoop コンポーネントの進捗で判定する。
                // Attack 突入直後はコンポーネントがまだ無い（spawn は
                // commands 経由で1フレーム遅れる）ため、None の間は
                // 発火させない。ここで Attack 状態にフォールバックすると
                // 飛行開始直後に回避してしまい、着地までにロールが終わる。
                let should_dodge = if shot.act == DragonAct::Swoop {
                    swoop_progress.is_some_and(|progress| progress > 0.75)
                } else {
                    matches!(behavior.state, DragonBehaviorState::Attack(_))
                };
                if should_dodge {
                    director.dodge_triggered = true;
                    for (transform, _, mut velocity, _, mut character, _, _) in
                        player_query.iter_mut()
                    {
                        // ドラゴンから離れる方向へロールする。
                        let to_dragon = Vec3::new(
                            dragon_transform.translation.x - transform.translation.x,
                            0.0,
                            dragon_transform.translation.z - transform.translation.z,
                        );
                        let dir = if to_dragon.length_squared() > 1e-4 {
                            -to_dragon.normalize()
                        } else {
                            Vec3::X
                        };
                        character.combat_state = CombatState::Dodging;
                        character.dodge_cooldown = 1.0;
                        character.dodge_timer = crate::gameplay::combat::DODGE_ACTIVE_SECS;
                        character.dodge_direction = Some(dir);
                        // Swoop は着地範囲（半径4m）から外れないよう
                        // 控えめな速度にする。ロールアニメーションは
                        // 速度に関係なく再生されるため見た目は回避のまま。
                        let speed = if shot.act == DragonAct::Swoop {
                            DASH_SPEED * 0.4
                        } else {
                            DASH_SPEED * DODGE_SPEED_MULTIPLIER
                        };
                        velocity.x = dir.x * speed;
                        velocity.y = if shot.act == DragonAct::Swoop {
                            JUMP_SPEED * 0.3
                        } else {
                            JUMP_SPEED
                        };
                        velocity.z = dir.z * speed;
                    }
                }
            }

            // Attack/Recover を経たか記録し、Idle復帰＝技終了とみなす。
            match behavior.state {
                DragonBehaviorState::Attack(_) | DragonBehaviorState::Recover => {
                    director.seen_attack = true;
                }
                DragonBehaviorState::Idle if director.seen_attack => {
                    director.recorded[act] = director.frames;
                    let next = act + 1;
                    director.phase = if next < ACT_COUNT {
                        ParryCapturePhase::Gap { next }
                    } else {
                        ParryCapturePhase::Done
                    };
                    director.frames = 0;
                    if matches!(director.phase, ParryCapturePhase::Done) {
                        director.finished = true;
                        restore_hud(&mut hud_roots);
                        spawn_parry_encode(director.recorded);
                        info!("[ParryCapture] sequence finished: {}", CAPTURE_ROOT);
                    }
                    return;
                }
                _ => {}
            }

            // ハング保険：上限を超えたらその技をスキップして次へ。
            if director.frames >= ACTION_TIMEOUT_FRAMES {
                warn!(
                    "[ParryCapture] act {} timed out; skipping",
                    shot.name
                );
                director.recorded[act] = director.frames;
                let next = act + 1;
                director.phase = if next < ACT_COUNT {
                    ParryCapturePhase::Gap { next }
                } else {
                    ParryCapturePhase::Done
                };
                director.frames = 0;
                if matches!(director.phase, ParryCapturePhase::Done) {
                    director.finished = true;
                    restore_hud(&mut hud_roots);
                    spawn_parry_encode(director.recorded);
                    info!("[ParryCapture] sequence finished: {}", CAPTURE_ROOT);
                }
                return;
            }

            queue_parry_screenshot(&mut commands, shot.name, director.frames);
        }

        // --- インターバル ---
        ParryCapturePhase::Gap { next } => {
            if let Ok((_, mut behavior, _)) = dragon_query.single_mut() {
                behavior.cooldown_timer = 999.0;
            }
            if director.frames >= GAP_FRAMES {
                director.phase = ParryCapturePhase::Setup { act: next };
                director.frames = 0;
            }
        }
    }
}

/// プレイヤー背後からドラゴンを捉えるシネマティックカメラ。
/// パリィの構え・「PARRY!」ポップアップ・テレグラフ・ドラゴンの攻撃が
/// 同時に見えるよう、プレイヤーの背後側面にカメラを置いて
/// ドラゴン方向へ look_at する。
fn frame_parry_camera(
    camera_query: &mut Query<
        &mut Transform,
        (With<TpsCamera>, Without<Player>, Without<Dragon>),
    >,
    dragon_transform: &Transform,
    player_pos: Vec3,
) {
    let Ok(mut camera_transform) = camera_query.single_mut() else {
        return;
    };
    let dragon_pos = dragon_transform.translation;

    // プレイヤー→ドラゴンの水平方向。カメラはその逆側（プレイヤー背後）へ。
    let to_dragon = Vec3::new(
        dragon_pos.x - player_pos.x,
        0.0,
        dragon_pos.z - player_pos.z,
    );
    let back_dir = if to_dragon.length_squared() > 1e-4 {
        -to_dragon.normalize()
    } else {
        Vec3::Z
    };
    // ドラゴンに近い技（Bite=4m）では寄り、遠い技では引く。
    let distance = to_dragon.length();
    let back_dist = (distance * 0.55).clamp(3.5, 9.0);
    let cam_pos = player_pos + back_dir * back_dist + Vec3::Y * 3.2;
    camera_transform.translation = cam_pos;
    // 注視点はプレイヤーとドラゴンの中間よりややドラゴン寄り。
    // ドラゴンは大型なので全体は入らないが、攻撃モーションと
    // プレイヤーのパリィ構えが同時に読める距離にする。
    let look_target = player_pos + to_dragon * 0.55 + Vec3::Y * 2.0;
    camera_transform.look_at(look_target, Vec3::Y);
}

/// 各技の連写フレームが全てディスクに書き出されるのを待ってから、
/// ffmpeg で `captures/<技名>.mp4` を順に自動生成する。
/// スクリーンショット保存は非同期なので、完了検知はファイル数で行う。
fn spawn_parry_encode(recorded: [u32; ACT_COUNT]) {
    std::thread::spawn(move || {
        for (i, shot) in ACT_SHOTS.iter().enumerate() {
            let expected = recorded[i];
            if expected == 0 {
                continue;
            }
            let frames_dir = std::path::Path::new(CAPTURE_ROOT)
                .join(FRAMES_SUBDIR)
                .join(shot.name);
            // 最大20秒待つ（1フレームあたりの保存が遅い環境向け）。
            'wait: for _ in 0..200 {
                for f in 1..=expected {
                    if !frames_dir
                        .join(format!("frame_{f:04}.png"))
                        .exists()
                    {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        continue 'wait;
                    }
                }
                break;
            }

            let output = std::path::Path::new(CAPTURE_ROOT)
                .join(format!("{}.mp4", shot.name));
            let result = std::process::Command::new("ffmpeg")
                .args([
                    "-y",
                    "-framerate",
                    VIDEO_FPS,
                    "-i",
                    &format!(
                        "{}/{}/{}/frame_%04d.png",
                        CAPTURE_ROOT, FRAMES_SUBDIR, shot.name
                    ),
                    "-c:v",
                    "libx264",
                    "-pix_fmt",
                    "yuv420p",
                    "-crf",
                    "18",
                    "-movflags",
                    "+faststart",
                ])
                .arg(&output)
                .output();

            match result {
                Ok(out) if out.status.success() => {
                    info!("[ParryCapture] encoded {}", output.display());
                    // mp4 ができたので連写フレームは削除する
                    // （残すと次回キャプチャと混在して容量を圧迫する）。
                    let _ = std::fs::remove_dir_all(&frames_dir);
                }
                Ok(out) => {
                    warn!(
                        "[ParryCapture] ffmpeg failed for {} ({}): {}",
                        shot.name,
                        out.status,
                        String::from_utf8_lossy(&out.stderr)
                    );
                }
                Err(e) => {
                    warn!("[ParryCapture] ffmpeg not found: {e}");
                }
            }
        }
        info!("[ParryCapture] all videos encoded");
    });
}
