//! 自動キャプチャ（開発/テスト専用）。
//!
//! `KAKEN_CAPTURE` 環境変数・`--capture` 系のコマンドライン引数、
//! または実行中に `1` キーを押すと、以下を順に `captures/` へ保存する：
//!
//! - `screens/`     : タイトル・ランキング・バトル・ポーズ・設定の各画面 PNG
//! - `particles/`   : 各種パーティクルエフェクト発生中の PNG と mp4
//!                   （誘導モート `guide_motes.mp4` を含む）
//! - `skill_frames/`: スキル使用の連続フレーム PNG（動画化用）
//! - `movement/`    : 歩行・走行・ジャンプ・着地のロコモーション mp4
//!                   （足の接地・浮遊確認用。`walk.mp4`/`run.mp4`/
//!                   `jump.mp4`/`land.mp4`）
//!
//! 通常プレイには一切影響しない。トリガーされるまで全システムは
//! 早期 return し、スクリーンショットも生成されない。

use bevy::prelude::*;
use bevy::render::view::window::screenshot::{Screenshot, save_to_disk};
use std::collections::{HashMap, HashSet};

use crate::AppState;
use crate::gameplay::camera::TpsCamera;
use crate::gameplay::character::CombatState;
use crate::gameplay::elevator::{
    ElevatorGuideMoteGhost, ElevatorGuideParticle, ElevatorGuideState, ElevatorState,
};
use crate::gameplay::fx::particles::{self, FxAssets, FxKind};
use crate::gameplay::{Character, PauseMenuRoot, PauseMenuState, Player, SkyDome};
use crate::menu::hud::hp::HpBarsRoot;
use crate::menu::hud::objective::ObjectiveIndicatorRoot;
use crate::menu::hud::quest::QuestLogRoot;
use crate::menu::hud::skill::{ComboDisplayRoot, SkillHudRoot};
use crate::menu::hud::tutorial::{ControlsTutorialRoot, TutorialCamera};
use crate::menu::leaderboard::LeaderboardPanel;
use crate::menu::settings::GameSettings;
use crate::menu::settings::components::SettingsPanel;

const CAPTURE_ROOT: &str = "captures";
/// 画面遷移・UI反映を待つ安定化フレーム数。
const SETTLE_FRAMES: u32 = 45;
/// タイトル画面は動画/UIの初期化が遅いので長めに待つ。
const TITLE_SETTLE_FRAMES: u32 = 120;
/// パーティクル発生から撮影までの安定化フレーム数。
/// 従来の静止画（PNG）をこのタイミングで1枚撮る。
const PARTICLE_SETTLE_FRAMES: u32 = 20;
/// パーティクル1種あたりの連写フレーム数（動画化用）。
/// エフェクトの寿命（最大 ~1.5s）をカバーする長さ。
const PARTICLE_VIDEO_FRAMES: u32 = 40;
/// パーティクル動画のフレーム保存先（`captures/particle_frames/<name>/`）。
const PARTICLE_FRAMES_SUBDIR: &str = "particle_frames";
/// パーティクル動画の出力先は `captures/particles/<name>.mp4`。
/// 連写フレームの実測レートに合わせたfps（skill動画と同じ）。
const PARTICLE_VIDEO_FPS: &str = "18";
/// 誘導モート撮影：モート出現を待つ最大フレーム数。
/// エレベーター未初期化・経路なし・プレイヤー至近などで
/// モートが出ない環境ではこの時間でスキップする。
const GUIDE_WAIT_FRAMES: u32 = 150;
/// 誘導モート連写のフレーム数（モートはループ再生なので
/// 発生待ちとは別に十分な尺を確保する）。
const GUIDE_VIDEO_FRAMES: u32 = 60;
/// 誘導モート動画の出力名（`captures/particles/guide_motes.mp4`）。
const GUIDE_VIDEO_NAME: &str = "guide_motes";
/// スキル発動直後はエフェクトが未描画なので数フレーム待ってから連写する。
const SKILL_WINDUP_FRAMES: u32 = 8;
/// スキル連写のフレーム数（60fps想定で約2秒）。
const SKILL_FRAME_COUNT: u32 = 120;
/// スキル押下が効かなかった場合の再押下間隔（フレーム）。
const SKILL_RETRY_INTERVAL: u32 = 20;
/// スキル押下の最大試行回数。
const SKILL_MAX_ATTEMPTS: u32 = 4;
/// 画面スクリーンショットのキュー後、表示切替を行うまでの待機フレーム数。
/// スクリーンショットはフレーム末に非同期で撮られるため、同フレームで
/// Visibility を変えると次の画面が写り込んでしまう。
const SHOT_FLUSH_FRAMES: u32 = 10;
/// 連写フレームから動画を生成する際のfps（スクリーンショット読み戻しで
/// 実測約18fpsになるため。それに合わせると実時間と同じ速度になる）。
const SKILL_VIDEO_FPS: &str = "18";
/// ロコモーション動画の1クリップあたりの連写フレーム数（60fps想定で約2.5秒。
/// 歩行周期を複数回含む長さ）。
const MOVE_CLIP_FRAMES: u32 = 150;
/// ジャンプ撮影で離陸キーを押すフレーム（静止安定化の後）。
const JUMP_PRESS_FRAME: u32 = 15;
/// 歩行撮影の移動速度。walk アニメ側に重みが乗る低速域。
const MOVE_WALK_SPEED: f32 = 1.5;
/// ロコモーション動画の出力先（`captures/movement/<name>.mp4`）。
const MOVE_VIDEO_SUBDIR: &str = "movement";
/// ロコモーション連写フレームの保存先（`captures/movement_frames/<name>/`）。
const MOVE_FRAMES_SUBDIR: &str = "movement_frames";
/// 足元確認用にカメラピッチを通常より低く保つ値
/// （キャラと接地面が同時に画角へ入る高さ）。
const MOVE_CAM_PITCH: f32 = -0.05;
/// land.mp4 の開始を着地フレームの何フレーム前にするか（下降局面を含める）。
const LAND_LEAD_FRAMES: u32 = 20;
/// land.mp4 の終了を着地フレームの何フレーム後にするか（着地直後の復帰を含める）。
const LAND_TAIL_FRAMES: u32 = 25;

/// 起動時に一度だけ評価する自動開始フラグ。
#[derive(Resource, Default)]
struct CaptureAutostart(bool);

/// パーティクル撮影中に表示を残す対象エフェクトの印。
#[derive(Component)]
struct CaptureFxTarget;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CapturePhase {
    /// 未トリガー。全システムが早期 return する。
    Idle,
    /// タイトル画面が出るまで待機。
    WaitTitle,
    /// タイトル撮影待ち。
    Title,
    /// ランキングパネルを開く。
    ToLeaderboard,
    /// ランキング画面撮影待ち。
    Leaderboard,
    /// スタートボタン相当で Loading→InGame へ進める。
    ToBattle,
    /// バトル画面撮影待ち。
    Battle,
    /// ポーズメニューを開いて撮影待ち。
    ToPause,
    /// 設定パネルを開いて撮影待ち。
    ToSettings,
    /// ポーズ・設定を閉じて通常画面へ戻す。
    ToResume,
    /// パーティクル撮影（index=エフェクト番号）。
    Particles { index: usize },
    /// 誘導モート（エレベーターへの光の粒）連写。
    /// frames=経過フレーム、index=取得済みフレーム数。
    GuideMotes { index: u32 },
    /// スキルキー押下待ち（windup フレーム数を frames でカウント）。
    SkillWindup,
    /// スキル連写中（index=取得済みフレーム数）。
    SkillFrames { index: u32 },
    /// ロコモーション動画撮影（歩行/走行/ジャンプ＋着地）。
    /// index=取得済みフレーム数。足の接地・浮遊の目視確認用。
    MoveClip { kind: MoveClipKind, index: u32 },
    /// 完了。
    Done,
}

/// ロコモーション動画の撮影対象。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MoveClipKind {
    /// 低速歩行（walk アニメが主役になる速度）。
    Walk,
    /// 通常速度の走行（sprint/run 系ブレンドが主役）。
    Run,
    /// その場ジャンプ＋着地（jump.mp4 と land.mp4 の2本を生成）。
    Jump,
}

impl MoveClipKind {
    fn name(self) -> &'static str {
        match self {
            Self::Walk => "walk",
            Self::Run => "run",
            Self::Jump => "jump",
        }
    }

    fn next(self) -> Option<Self> {
        match self {
            Self::Walk => Some(Self::Run),
            Self::Run => Some(Self::Jump),
            Self::Jump => None,
        }
    }
}

#[derive(Resource)]
struct CaptureDirector {
    phase: CapturePhase,
    /// 各フェーズ内のフレームカウンタ。
    frames: u32,
    /// PreUpdate でスキルAキーを押下する予約。
    pending_skill_press: bool,
    /// PreUpdate でスキルBキーを押下する予約（連写中盤で1回だけ使う）。
    pending_skill_b_press: bool,
    /// PreUpdate で Esc を押下する予約（ポーズ開閉を本物のトグルに任せる）。
    pending_escape_press: bool,
    /// 連写中のスキル周回（0=スキルA / 1=スキルB）。
    /// 各スキルを別ファイル（skill_a.mp4 / skill_b.mp4）にするため2周する。
    skill_round: u8,
    /// 押下済みで次フレームに離すキー。
    skill_held: Option<KeyCode>,
    /// スキル押下の試行回数（取りこぼし時のリトライ用）。
    skill_press_attempts: u32,
    /// スキル詠唱が実際に始まったか。
    skill_cast_seen: bool,
    /// 現在のフェーズでスクリーンショットをキュー済みか
    /// （ポーズ/設定の2画面のみ使用。キュー後に表示を切り替えるため）。
    shot_taken: bool,
    /// スクリーンショットの写り込み防止待機（SHOT_FLUSH_FRAMES から減算）。
    post_shot_wait: u32,
    /// 完了後の再トリガーを防ぐフラグ。
    finished: bool,
    /// パーティクル撮影で「これだけは隠さない」対象エフェクト。
    particle_focus: Option<Entity>,
    /// GuideMotes で CaptureFxTarget を付けた誘導モート/ゴースト。
    /// フェーズ終了時に印を外すため記録しておく。
    guide_targets: Vec<Entity>,
    /// MoveClip::Jump で離陸キーを1フレームだけ立てる予約
    /// （inject_move_drive が消費する）。
    pending_move_jump: bool,
    /// MoveClip::Jump で空中フェーズを検出済みか
    /// （接地→空中→接地の遷移を着地として拾うため）。
    move_airborne_seen: bool,
    /// MoveClip::Jump で着地を検出したフレーム番号
    /// （land.mp4 の切り出し開始位置の基準）。
    move_landed_frame: Option<u32>,
    /// 移動撮影用に下げたカメラピッチの復元用（None=未保存）。
    saved_move_cam_pitch: Option<f32>,
}

impl Default for CaptureDirector {
    fn default() -> Self {
        Self {
            phase: CapturePhase::Idle,
            frames: 0,
            pending_skill_press: false,
            pending_skill_b_press: false,
            pending_escape_press: false,
            skill_round: 0,
            skill_held: None,
            skill_press_attempts: 0,
            skill_cast_seen: false,
            shot_taken: false,
            post_shot_wait: 0,
            finished: false,
            particle_focus: None,
            guide_targets: Vec::new(),
            pending_move_jump: false,
            move_airborne_seen: false,
            move_landed_frame: None,
            saved_move_cam_pitch: None,
        }
    }
}

pub struct AutoCapturePlugin;

impl Plugin for AutoCapturePlugin {
    fn build(&self, app: &mut App) {
        // 起動引数・環境変数による自動開始を一度だけ評価する。
        let autostart = std::env::var_os("KAKEN_CAPTURE").is_some()
            || std::env::args().any(|arg| {
                matches!(
                    arg.as_str(),
                    "--capture" | "capture" | "estapture" | "auto-capture" | "kaken-capture"
                )
            });
        app.insert_resource(CaptureAutostart(autostart))
            .init_resource::<CaptureDirector>()
            .init_resource::<CaptureHiddenEnv>()
            .add_systems(Update, (auto_capture_trigger, capture_director).chain())
            // 環境差し替えはディレクターのフェーズ/対象決定の後に行う。
            .add_systems(Update, capture_environment.after(capture_director))
            // スキル入力注入は InputSystem の後に行い、
            // just_pressed が同フレームの Update で読めるようにする。
            .add_systems(
                PreUpdate,
                inject_skill_input.after(bevy::input::InputSystems),
            )
            // 移動ドライブのジャンプ入力も同じタイミングで注入する。
            .add_systems(
                PreUpdate,
                inject_move_drive.after(bevy::input::InputSystems),
            )
            // キャプチャ中はプレイヤー操作をロックする（毎フレーム同期）。
            .add_systems(Update, sync_capture_input_lock);
    }
}

/// キャプチャ対象のスクリーンショットを1枚キューする。
/// `relative` は `captures/` からの相対パス（例: "screens/01_title.png"）。
fn queue_screenshot(commands: &mut Commands, relative: &str) {
    let path = std::path::Path::new(CAPTURE_ROOT).join(relative);
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
}

/// 撮影するパーティクルエフェクトの一覧（ファイル名, 種別）。
fn particle_kinds() -> &'static [(&'static str, FxKind)] {
    &[
        ("hit_ice", FxKind::HitIce),
        ("hit_player", FxKind::HitPlayer),
        ("skill", FxKind::Skill),
        ("parry_ring", FxKind::ParryRing),
        ("guard", FxKind::Guard),
        ("landing_ring", FxKind::LandingRing),
        ("debris", FxKind::Debris),
        ("breath", FxKind::Breath),
        ("dust", FxKind::Dust),
    ]
}

/// キャプチャの進行状態に合わせて `CaptureInputLock.auto_capture` を同期する。
/// Idle/Done 以外のフェーズ中はプレイヤーのカメラ・移動・攻撃入力を止め、
/// 自動化された制御だけが効くようにする。
fn sync_capture_input_lock(
    director: Res<CaptureDirector>,
    mut lock: ResMut<crate::gameplay::CaptureInputLock>,
) {
    lock.auto_capture = !matches!(director.phase, CapturePhase::Idle | CapturePhase::Done);
}

/// `1` キーで開始、`2` キーでキャンセル/リセット。
/// 進行中・完了後の再トリガーは無視して二重起動を防ぐ。
fn auto_capture_trigger(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    autostart: Res<CaptureAutostart>,
    app_state: Res<State<AppState>>,
    mut director: ResMut<CaptureDirector>,
    mut move_drive: ResMut<crate::gameplay::CaptureMoveDrive>,
    mut camera_query: Query<&mut TpsCamera, With<Camera3d>>,
    mut pause_menu: ResMut<PauseMenuState>,
    // ポーズメニュー/設定パネル/HUDルートの Visibility を1クエリで
    // まとめて扱う（&mut Visibility を取るクエリは disjoint 証明の
    // ため1本に集約する）。Has<> で種別を判別する。
    mut overlay_visibilities: Query<
        (
            &mut Visibility,
            Has<PauseMenuRoot>,
            Has<SettingsPanel>,
            Has<LeaderboardPanel>,
        ),
        Or<(
            With<PauseMenuRoot>,
            With<SettingsPanel>,
            With<LeaderboardPanel>,
            With<SkillHudRoot>,
            With<ComboDisplayRoot>,
            With<QuestLogRoot>,
            With<ObjectiveIndicatorRoot>,
            With<HpBarsRoot>,
        )>,
    >,
) {
    // `2` キー：進行中なら中断してゲーム状態を復帰、完了後なら最初からやり直せるようにする。
    if keys.just_pressed(KeyCode::Digit2) {
        if director.phase != CapturePhase::Idle || director.finished {
            pause_menu.open = false;
            // ポーズメニュー・設定パネルは閉じ、隠したHUDは表示に戻す
            // （pause_menu.open=false と表示状態を一致させる）。
            for (mut v, is_pause, is_settings, is_leaderboard) in &mut overlay_visibilities {
                *v = if is_pause || is_settings || is_leaderboard {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
            }
            director.phase = CapturePhase::Idle;
            director.frames = 0;
            director.pending_skill_press = false;
            director.pending_skill_b_press = false;
            director.pending_escape_press = false;
            director.skill_round = 0;
            director.skill_held = None;
            director.skill_press_attempts = 0;
            director.skill_cast_seen = false;
            director.shot_taken = false;
            director.post_shot_wait = 0;
            director.finished = false;
            director.pending_move_jump = false;
            director.move_airborne_seen = false;
            director.move_landed_frame = None;
            *move_drive = crate::gameplay::CaptureMoveDrive::default();
            // 移動撮影で下げたカメラピッチを復元する。
            if let Some(pitch) = director.saved_move_cam_pitch.take() {
                if let Ok(mut cam) = camera_query.single_mut() {
                    cam.pitch = pitch;
                }
            }
            if let Some(previous) = director.particle_focus.take() {
                if let Ok(mut ec) = commands.get_entity(previous) {
                    ec.remove::<CaptureFxTarget>();
                }
            }
            for &target in &director.guide_targets {
                if let Ok(mut ec) = commands.get_entity(target) {
                    ec.remove::<CaptureFxTarget>();
                }
            }
            director.guide_targets.clear();
            info!("[AutoCapture] sequence cancelled/reset");
        }
        return;
    }

    if director.finished {
        return;
    }
    let manual = keys.just_pressed(KeyCode::Digit1);
    if !(autostart.0 || manual) || director.phase != CapturePhase::Idle {
        return;
    }

    // 出力ディレクトリを先に作る（失敗してもキャプチャ自体は続行）。
    for dir in [
        "screens",
        "particles",
        "skill_frames/a",
        "skill_frames/b",
        "movement",
        "movement_frames/walk",
        "movement_frames/run",
        "movement_frames/jump",
    ] {
        let _ = std::fs::create_dir_all(std::path::Path::new(CAPTURE_ROOT).join(dir));
    }
    // パーティクル動画用の連番フレーム保存先（エフェクトごと）。
    // 前回実行の残骸フレームが混ざらないよう一度消して作り直す。
    let particle_frames_root = std::path::Path::new(CAPTURE_ROOT).join(PARTICLE_FRAMES_SUBDIR);
    let _ = std::fs::remove_dir_all(&particle_frames_root);
    for (name, _) in particle_kinds() {
        let _ = std::fs::create_dir_all(particle_frames_root.join(name));
    }
    // 誘導モート連写の保存先（パーティクル一覧とは別系統）。
    let _ = std::fs::create_dir_all(particle_frames_root.join(GUIDE_VIDEO_NAME));

    info!(
        "[AutoCapture] sequence started (trigger: {})",
        if manual { "key '1'" } else { "autostart" }
    );
    director.frames = 0;
    // InGame 中に `1` を押した場合はタイトル遷移を飛ばしてバトルから開始する。
    director.phase = if *app_state.get() == AppState::InGame {
        CapturePhase::ToBattle
    } else {
        CapturePhase::WaitTitle
    };
}

/// キャプチャシーケンスの状態機械。各フェーズで必要な状態遷移と
/// 安定化待機を行い、タイミングが来たらスクリーンショットをキューする。
fn capture_director(
    mut commands: Commands,
    mut director: ResMut<CaptureDirector>,
    app_state: Res<State<AppState>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut overlay_visibilities: Query<
        (
            &mut Visibility,
            Has<PauseMenuRoot>,
            Has<SettingsPanel>,
            Has<LeaderboardPanel>,
        ),
        Or<(
            With<PauseMenuRoot>,
            With<SettingsPanel>,
            With<LeaderboardPanel>,
            With<SkillHudRoot>,
            With<ComboDisplayRoot>,
            With<QuestLogRoot>,
            With<ObjectiveIndicatorRoot>,
            With<HpBarsRoot>,
        )>,
    >,
    fx_assets: Option<Res<FxAssets>>,
    player_query: Query<&Transform, With<Player>>,
    character_query: Query<&Character, With<Player>>,
    // 操作チュートリアルのオーバーレイ/専用カメラ。キャプチャ中は撤去する
    // （55%の暗転＋パネルが全画面キャプチャを覆ってしまうため）。
    tutorial_entities: Query<Entity, Or<(With<ControlsTutorialRoot>, With<TutorialCamera>)>>,
    // 誘導モート撮影：経路に沿って流れる光の粒とその残像ゴースト。
    guide_entities: Query<Entity, Or<(With<ElevatorGuideParticle>, With<ElevatorGuideMoteGhost>)>>,
    // 誘導モート撮影：経路の進行方向へカメラを向けるための情報。
    elevator: Res<ElevatorState>,
    guide: Res<ElevatorGuideState>,
    mut camera_query: Query<&mut TpsCamera, With<Camera3d>>,
    // 診断用：モートの可視性と実際のワールド座標。
    mote_state: Query<(&GlobalTransform, &InheritedVisibility), With<ElevatorGuideParticle>>,
    // ロコモーション撮影：注入する移動入力と接地状態（着地検出用）。
    mut move_drive: ResMut<crate::gameplay::CaptureMoveDrive>,
    ik_states: Query<&crate::gameplay::ik::IkState, With<Player>>,
) {
    if matches!(director.phase, CapturePhase::Idle | CapturePhase::Done) {
        return;
    }
    director.frames += 1;

    match director.phase {
        CapturePhase::Idle | CapturePhase::Done => {}

        // --- 画面キャプチャ ---
        CapturePhase::WaitTitle => {
            if *app_state.get() == AppState::StartMenu {
                director.phase = CapturePhase::Title;
                director.frames = 0;
            }
        }
        CapturePhase::Title => {
            if director.frames >= TITLE_SETTLE_FRAMES {
                queue_screenshot(&mut commands, "screens/01_title.png");
                // ランキング画面を実際の開閉と同じ Visibility 経路で撮る。
                director.phase = CapturePhase::ToLeaderboard;
                director.frames = 0;
            }
        }
        CapturePhase::ToLeaderboard => {
            // 実際のオープン処理（handle_buttons）と同じく
            // Inherited/Hidden で切り替える。
            let mut matched = 0usize;
            for (mut v, _, _, is_leaderboard) in &mut overlay_visibilities {
                if is_leaderboard {
                    *v = Visibility::Inherited;
                    matched += 1;
                }
            }
            info!("[AutoCapture] leaderboard panels matched: {matched}");
            director.phase = CapturePhase::Leaderboard;
            director.frames = 0;
            director.shot_taken = false;
            director.post_shot_wait = 0;
        }
        CapturePhase::Leaderboard => {
            // スクリーンショットはキューしたフレームの描画結果を非同期で
            // 保存するため、同フレームでパネルを閉じると写り込まない。
            // ポーズ/設定と同じく SHOT_FLUSH_FRAMES 待ってから閉じる。
            if director.frames >= SETTLE_FRAMES {
                if !director.shot_taken {
                    queue_screenshot(&mut commands, "screens/05_leaderboard.png");
                    director.shot_taken = true;
                    director.post_shot_wait = SHOT_FLUSH_FRAMES;
                } else if director.post_shot_wait > 0 {
                    director.post_shot_wait -= 1;
                } else {
                    for (mut v, _, _, is_leaderboard) in &mut overlay_visibilities {
                        if is_leaderboard {
                            *v = Visibility::Hidden;
                        }
                    }
                    // スタートボタンと同じ遷移：StartMenu → Loading → InGame。
                    next_state.set(AppState::Loading);
                    director.phase = CapturePhase::ToBattle;
                    director.frames = 0;
                    director.shot_taken = false;
                    director.post_shot_wait = 0;
                }
            }
        }
        CapturePhase::ToBattle => {
            if *app_state.get() == AppState::InGame {
                director.phase = CapturePhase::Battle;
                director.frames = 0;
            }
        }
        CapturePhase::Battle => {
            // チュートリアルオーバーレイを撤去（表示されていれば）。
            if director.frames == 1 {
                for entity in &tutorial_entities {
                    commands.entity(entity).despawn();
                }
            }
            if director.frames >= SETTLE_FRAMES {
                queue_screenshot(&mut commands, "screens/02_battle.png");
                // Esc 実押しと同じ経路でポーズを開く
                // （メニュー表示・ブラー・カーソル解放を本物の処理に任せる）。
                director.pending_escape_press = true;
                director.phase = CapturePhase::ToPause;
                director.frames = 0;
                director.shot_taken = false;
                director.post_shot_wait = 0;
            }
        }
        CapturePhase::ToPause => {
            if director.frames >= SETTLE_FRAMES {
                if !director.shot_taken {
                    queue_screenshot(&mut commands, "screens/03_pause.png");
                    director.shot_taken = true;
                    director.post_shot_wait = SHOT_FLUSH_FRAMES;
                } else if director.post_shot_wait > 0 {
                    director.post_shot_wait -= 1;
                } else {
                    // ポーズメニューの設定ボタンと同じ表示切替を再現する：
                    // ポーズメニューを隠し、設定パネルを表示する。
                    // （スクリーンショット保存を待ってから切り替え、
                    //   03_pause.png に設定画面が写り込まないようにする）
                    for (mut v, is_pause, is_settings, _) in &mut overlay_visibilities {
                        if is_pause {
                            *v = Visibility::Hidden;
                        } else if is_settings {
                            *v = Visibility::Visible;
                        }
                    }
                    director.phase = CapturePhase::ToSettings;
                    director.frames = 0;
                    director.shot_taken = false;
                    director.post_shot_wait = 0;
                }
            }
        }
        CapturePhase::ToSettings => {
            if director.frames >= SETTLE_FRAMES {
                if !director.shot_taken {
                    queue_screenshot(&mut commands, "screens/04_settings.png");
                    director.shot_taken = true;
                    director.post_shot_wait = SHOT_FLUSH_FRAMES;
                } else if director.post_shot_wait > 0 {
                    director.post_shot_wait -= 1;
                } else {
                    // 設定を閉じてポーズメニューへ戻す。
                    for (mut v, is_pause, is_settings, _) in &mut overlay_visibilities {
                        if is_pause {
                            *v = Visibility::Visible;
                        } else if is_settings {
                            *v = Visibility::Hidden;
                        }
                    }
                    director.phase = CapturePhase::ToResume;
                    director.frames = 0;
                    director.shot_taken = false;
                    director.post_shot_wait = 0;
                    // ポーズメニュー表示・設定非表示に戻した直後に Esc を
                    // 押して、本物のトグルでポーズを閉じる。
                    director.pending_escape_press = true;
                }
            }
        }
        CapturePhase::ToResume => {
            if director.frames >= SETTLE_FRAMES {
                // パーティクル/連写ではHUDを全て隠してエフェクトを見やすくする
                // （ポーズ/設定パネルは Esc トグル側で既に非表示）。
                for (mut v, is_pause, is_settings, is_leaderboard) in
                    &mut overlay_visibilities
                {
                    if !(is_pause || is_settings || is_leaderboard) {
                        *v = Visibility::Hidden;
                    }
                }
                director.phase = CapturePhase::Particles { index: 0 };
                director.frames = 0;
            }
        }

        // --- パーティクルキャプチャ ---
        // フェーズ突入の最初のフレーム(frames==1)でエフェクトを発生させ、
        // PARTICLE_SETTLE_FRAMES 後に撮影する。
        CapturePhase::Particles { index } => {
            let kinds = particle_kinds();
            let Some((name, kind)) = kinds.get(index).copied() else {
                // 全エフェクト完了 → 誘導モート連写へ。
                if let Some(previous) = director.particle_focus.take() {
                    if let Ok(mut ec) = commands.get_entity(previous) {
                        ec.remove::<CaptureFxTarget>();
                    }
                }
                director.phase = CapturePhase::GuideMotes { index: 0 };
                director.frames = 0;
                return;
            };
            if director.frames == 1 {
                // 念のためHUD非表示を維持する
                // （ルートの Visibility を書き換えるシステムはないが保険）。
                for (mut v, is_pause, is_settings, is_leaderboard) in
                    &mut overlay_visibilities
                {
                    if !(is_pause || is_settings || is_leaderboard) {
                        *v = Visibility::Hidden;
                    }
                }
                if let Some(fx) = fx_assets.as_deref() {
                    let position = player_query
                        .single()
                        .map(|t| t.translation + Vec3::Y * 1.2)
                        .unwrap_or(Vec3::Y * 1.2);
                    let target = particles::spawn_effect(&mut commands, fx, kind, position);
                    // 撮影環境の差し替えで「このエフェクトだけ残す」対象にする。
                    if let Some(previous) = director.particle_focus.replace(target) {
                        if let Ok(mut ec) = commands.get_entity(previous) {
                            ec.remove::<CaptureFxTarget>();
                        }
                    }
                    commands.entity(target).insert(CaptureFxTarget);
                }
            }
            // 従来の静止画（PNG）は中央付近の1枚だけ残す。
            if director.frames == PARTICLE_SETTLE_FRAMES {
                queue_screenshot(
                    &mut commands,
                    &format!("particles/{:02}_{}.png", index + 1, name),
                );
            }
            // 動画用にフレーム連写する（発生フレームの次から最終フレームまで）。
            // 静止画PNGと同じフレームでは動画側を1枚飛ばす
            // （同一フレームに2枚の Screenshot をキューすると片方が落ちる）。
            // 連番は抜けなくなるよう index を詰めて採番する。
            if (2..=PARTICLE_VIDEO_FRAMES).contains(&director.frames)
                && director.frames != PARTICLE_SETTLE_FRAMES
            {
                let video_index =
                    director.frames - 1 - u32::from(director.frames > PARTICLE_SETTLE_FRAMES);
                queue_screenshot(
                    &mut commands,
                    &format!("{PARTICLE_FRAMES_SUBDIR}/{name}/frame_{video_index:04}.png"),
                );
            }
            if director.frames >= PARTICLE_VIDEO_FRAMES {
                // 連写を動画へエンコード（バックグラウンド）して次のエフェクトへ。
                // 連写は frames=2..=PARTICLE_VIDEO_FRAMES のうち静止画フレームを
                // 除いた PARTICLE_VIDEO_FRAMES-2 枚が frame_0001 からの連番になる。
                spawn_particle_encode(name, PARTICLE_VIDEO_FRAMES - 2);
                if let Some(previous) = director.particle_focus.take() {
                    if let Ok(mut ec) = commands.get_entity(previous) {
                        ec.remove::<CaptureFxTarget>();
                    }
                }
                director.phase = CapturePhase::Particles { index: index + 1 };
                director.frames = 0;
            }
        }

        // --- 誘導モート連写 ---
        // エレベーターへの誘導で流れる光の粒（ElevatorGuideParticle）と
        // 残像ゴーストを撮る。モートはプレイヤー⇔エレベーターの経路全体に
        // プールされるので、カメラに写る手前側の区間が主な被写体になる。
        // モートが出ない環境（エレベーター未初期化・至近距離など）では
        // GUIDE_WAIT_FRAMES 待ってスキップする。
        CapturePhase::GuideMotes { index } => {
            if director.guide_targets.is_empty() {
                // モートが出るまで待つ。出現したら撮影対象として印を付ける
                // （capture_environment が CaptureFxTarget 持ちを keep に残す）。
                for entity in &guide_entities {
                    commands.entity(entity).insert(CaptureFxTarget);
                    director.guide_targets.push(entity);
                }
                if director.guide_targets.is_empty() {
                    if director.frames >= GUIDE_WAIT_FRAMES {
                        info!("[AutoCapture] guide motes not present; skipping");
                        begin_move_capture(&mut director);
                    }
                    return;
                }
                // モートはプレイヤー→エレベーターの経路上に分布するため、
                // 現在のカメラ向きでは画面外になり得る。経路の進行方向へ
                // TPSカメラの yaw/pitch を一度だけ向け直す。
                info!(
                    "[AutoCapture] guide motes detected: {} entities, path_length={:.1}",
                    director.guide_targets.len(),
                    guide.path.length
                );
                if let Ok(mut cam) = camera_query.single_mut() {
                    let aim = guide
                        .path
                        .sample((guide.path.length * 0.25).clamp(4.0, 14.0))
                        .map(|(pos, _)| pos)
                        .or_else(|| elevator.start);
                    if let (Some(target), Ok(player_t)) = (aim, player_query.single()) {
                        let dir = Vec2::new(
                            target.x - player_t.translation.x,
                            target.z - player_t.translation.z,
                        );
                        if dir.length_squared() > 1e-4 {
                            // カメラ前方 (-sin yaw, -cos yaw) が dir を向く yaw。
                            cam.yaw = (-dir.x).atan2(-dir.y);
                            cam.pitch = 0.15;
                            info!(
                                "[AutoCapture] guide camera aim: target={target:?} dir={dir:?} yaw={:.2} pitch={:.2}",
                                cam.yaw, cam.pitch
                            );
                        }
                    }
                }
            }
            if index == 30 {
                if let Some((gt, iv)) = mote_state.iter().next() {
                    info!(
                        "[AutoCapture][diag] mote pos={:?} visible={} cam_yaw_check",
                        gt.translation(),
                        iv.get()
                    );
                } else {
                    info!("[AutoCapture][diag] no ElevatorGuideParticle found at frame 30");
                }
            }
            if index < GUIDE_VIDEO_FRAMES {
                queue_screenshot(
                    &mut commands,
                    &format!(
                        "{PARTICLE_FRAMES_SUBDIR}/{GUIDE_VIDEO_NAME}/frame_{:04}.png",
                        index + 1
                    ),
                );
                director.phase = CapturePhase::GuideMotes { index: index + 1 };
            } else {
                // 連写を動画へエンコードし、印を外してロコモーション撮影へ進む。
                spawn_particle_encode(GUIDE_VIDEO_NAME, GUIDE_VIDEO_FRAMES);
                for &target in &director.guide_targets {
                    if let Ok(mut ec) = commands.get_entity(target) {
                        ec.remove::<CaptureFxTarget>();
                    }
                }
                director.guide_targets.clear();
                begin_move_capture(&mut director);
            }
        }

        // --- ロコモーション動画撮影 ---
        // 歩行/走行/ジャンプを CaptureMoveDrive 経由で実際に動かしながら
        // 連写し、足の接地・浮遊を後から動画で確認できるようにする。
        // パーティクル系と違い環境は通常のまま（地面が見えることが目的）。
        CapturePhase::MoveClip { kind, index } => {
            // フェーズ突入直後に入力とカメラを設定する。
            if director.frames == 1 {
                move_drive.active = true;
                move_drive.forward = matches!(kind, MoveClipKind::Walk | MoveClipKind::Run);
                move_drive.backward = false;
                move_drive.left = false;
                move_drive.right = false;
                move_drive.dash = false;
                move_drive.jump = false;
                // 歩行は低速（walk アニメ優位）、走行は通常速度
                // （sprint/run 系ブレンド優位）、ジャンプは静止。
                move_drive.speed = match kind {
                    MoveClipKind::Walk => Some(MOVE_WALK_SPEED),
                    _ => None,
                };
                // 足元が見えるようカメラを一度だけ水平近くへ下げる
                // （スキル連写突入時に begin_skill_capture が復元する）。
                if director.saved_move_cam_pitch.is_none() {
                    if let Ok(mut cam) = camera_query.single_mut() {
                        director.saved_move_cam_pitch = Some(cam.pitch);
                        cam.pitch = MOVE_CAM_PITCH;
                    }
                }
            }
            if kind == MoveClipKind::Jump {
                // 安定化後に1フレームだけ離陸入力を立てる。
                if director.frames == JUMP_PRESS_FRAME {
                    director.pending_move_jump = true;
                }
                // 空中→接地の遷移を着地フレームとして記録する
                // （land.mp4 を着地前後に切り出すため）。
                let grounded = ik_states
                    .iter()
                    .next()
                    .map(|ik| ik.grounded)
                    .unwrap_or(true);
                if !grounded {
                    director.move_airborne_seen = true;
                } else if director.move_airborne_seen && director.move_landed_frame.is_none() {
                    director.move_landed_frame = Some(director.frames);
                    info!(
                        "[AutoCapture] jump landing detected at frame {}",
                        director.frames
                    );
                }
            }
            if index >= MOVE_CLIP_FRAMES {
                move_drive.active = false;
                match kind.next() {
                    Some(next) => {
                        if next == MoveClipKind::Jump {
                            // ジャンプ用の検出状態を初期化する。
                            director.move_airborne_seen = false;
                            director.move_landed_frame = None;
                        }
                        director.phase = CapturePhase::MoveClip {
                            kind: next,
                            index: 0,
                        };
                        director.frames = 0;
                        spawn_move_encode(kind.name(), MOVE_CLIP_FRAMES);
                    }
                    None => {
                        // 全ロコモーション撮影完了 → スキル連写へ。
                        // カメラピッチを元に戻してから既存フローへ合流する。
                        if let Some(pitch) = director.saved_move_cam_pitch.take() {
                            if let Ok(mut cam) = camera_query.single_mut() {
                                cam.pitch = pitch;
                            }
                        }
                        spawn_jump_encodes(MOVE_CLIP_FRAMES, director.move_landed_frame);
                        begin_skill_capture(&mut director);
                    }
                }
                return;
            }
            queue_screenshot(
                &mut commands,
                &format!(
                    "{MOVE_FRAMES_SUBDIR}/{}/frame_{:04}.png",
                    kind.name(),
                    index + 1
                ),
            );
            director.phase = CapturePhase::MoveClip {
                kind,
                index: index + 1,
            };
        }

        // --- スキル連写 ---
        // 詠唱が実際に始まるまで待ち、始まらなければ一定間隔で
        // キー入力を押し直す（入力取りこぼし・状態ゲートで
        // スキルが発動しない場合の保険）。最大 SKILL_MAX_ATTEMPTS 回。
        CapturePhase::SkillWindup => {
            // 周回ごとに押すキーを切り替える（0=スキルA / 1=スキルB）。
            let want_b = director.skill_round == 1;
            let casting = character_query
                .single()
                .map(|c| {
                    matches!(
                        c.combat_state,
                        CombatState::CastingSkillA | CombatState::CastingSkillB
                    ) || c.skill_condition.skill_index.is_some()
                })
                .unwrap_or(false);
            if casting {
                director.skill_cast_seen = true;
            }
            if director.frames >= SKILL_WINDUP_FRAMES && (casting || director.skill_cast_seen) {
                director.phase = CapturePhase::SkillFrames { index: 0 };
                director.frames = 0;
            } else if director.frames >= SKILL_RETRY_INTERVAL {
                if director.skill_press_attempts < SKILL_MAX_ATTEMPTS {
                    director.skill_press_attempts += 1;
                    if want_b {
                        director.pending_skill_b_press = true;
                    } else {
                        director.pending_skill_press = true;
                    }
                    director.frames = 0;
                    debug!(
                        "[AutoCapture] skill press retry {} (round {})",
                        director.skill_press_attempts, director.skill_round
                    );
                } else {
                    // リトライ上限：状態をログに残して連写へ進む。
                    if let Ok(c) = character_query.single() {
                        warn!(
                            "[AutoCapture] skill never started (round {}): combat_state={:?} skill_index={:?} cooldown_a={:.2} cooldown_b={:.2}",
                            director.skill_round,
                            c.combat_state,
                            c.skill_condition.skill_index,
                            c.magic_a_cooldown,
                            c.magic_b_cooldown,
                        );
                    }
                    director.phase = CapturePhase::SkillFrames { index: 0 };
                    director.frames = 0;
                }
            }
        }
        CapturePhase::SkillFrames { index } => {
            if index >= SKILL_FRAME_COUNT {
                // この周回のフレームを別名mp4へエンコード（バックグラウンド）。
                // 連写フレームは skill_frames/{a|b}/ に分けてあるので
                // 並行エンコードしても衝突しない。
                if director.skill_round == 0 {
                    spawn_ffmpeg_encode("a", "skill_a");
                    // スキルBの連写へ進む（HUDは隠したまま）。
                    director.skill_round = 1;
                    director.phase = CapturePhase::SkillWindup;
                    director.pending_skill_b_press = true;
                    director.skill_press_attempts = 1;
                    director.skill_cast_seen = false;
                } else {
                    // HUDを元に戻してから完了。
                    for (mut v, is_pause, is_settings, is_leaderboard) in
                        &mut overlay_visibilities
                    {
                        if !(is_pause || is_settings || is_leaderboard) {
                            *v = Visibility::Inherited;
                        }
                    }
                    spawn_ffmpeg_encode("b", "skill_b");
                    director.phase = CapturePhase::Done;
                    director.finished = true;
                    info!("[AutoCapture] sequence finished: {}", CAPTURE_ROOT);
                }
                director.frames = 0;
                return;
            }
            // 詠唱（約1.5〜2秒）＋クールダウン明けごとに同じスキルを再発動し、
            // 連写全体でアクションが途切れないようにする。
            // pending_skill_press / pending_skill_b_press は
            // inject_skill_input が1フレームで消費する。
            if let Ok(c) = character_query.single() {
                let idle =
                    c.combat_state == CombatState::Idle && c.skill_condition.skill_index.is_none();
                if director.skill_round == 0 {
                    if idle && c.magic_a_cooldown <= 0.0 {
                        director.pending_skill_press = true;
                    }
                } else if idle && c.magic_b_cooldown <= 0.0 {
                    director.pending_skill_b_press = true;
                }
            }
            let round_dir = if director.skill_round == 0 { "a" } else { "b" };
            queue_screenshot(
                &mut commands,
                &format!("skill_frames/{}/frame_{:04}.png", round_dir, index + 1),
            );
            director.phase = CapturePhase::SkillFrames { index: index + 1 };
        }
    }
}

/// パーティクル/誘導モート/ロコモーション撮影の完了後、
/// スキルA連写フェーズへ進める。
fn begin_skill_capture(director: &mut CaptureDirector) {
    director.phase = CapturePhase::SkillWindup;
    director.skill_round = 0;
    director.pending_skill_press = true;
    director.skill_press_attempts = 1;
    director.skill_cast_seen = false;
    director.frames = 0;
}

/// 誘導モート撮影の完了後、ロコモーション動画（歩行）フェーズへ進める。
fn begin_move_capture(director: &mut CaptureDirector) {
    director.phase = CapturePhase::MoveClip {
        kind: MoveClipKind::Walk,
        index: 0,
    };
    director.frames = 0;
}

/// ロコモーション連写フレームが全てディスクへ書き出されるのを待つ。
fn wait_for_capture_frames(dir: &std::path::Path, expected_frames: u32) {
    // 最大10秒待つ（1フレームあたりの保存が遅い環境向け）。
    for _ in 0..100 {
        let all_saved =
            (1..=expected_frames).all(|i| dir.join(format!("frame_{i:04}.png")).exists());
        if all_saved {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// `captures/movement/<name>.mp4` を生成する（walk/run 用）。
/// フレームは `captures/movement_frames/<name>/frame_%04d.png` の連番。
fn spawn_move_encode(name: &str, frame_count: u32) {
    spawn_encode_job(
        format!("captures/{MOVE_FRAMES_SUBDIR}/{name}"),
        format!("captures/{MOVE_VIDEO_SUBDIR}/{name}.mp4"),
        SKILL_VIDEO_FPS,
        frame_count,
    );
}

/// ジャンプ連写から `jump.mp4`（全区間）と `land.mp4`
/// （着地前後の切り出し）の2本を生成する。
/// `landed_frame` は `director.frames` 基準のフレーム番号。
/// 検出できなかった場合は末尾側の所定範囲を着地として切り出す。
fn spawn_jump_encodes(total_frames: u32, landed_frame: Option<u32>) {
    let frames_dir = format!("captures/{MOVE_FRAMES_SUBDIR}/jump");
    let jump_out = format!("captures/{MOVE_VIDEO_SUBDIR}/jump.mp4");
    let land_out = format!("captures/{MOVE_VIDEO_SUBDIR}/land.mp4");
    std::thread::spawn(move || {
        let dir = std::path::Path::new(&frames_dir);
        wait_for_capture_frames(dir, total_frames);

        let input_pattern = format!("{frames_dir}/frame_%04d.png");
        // 着地フレームを基準に、下降局面を含む LAND_LEAD_FRAMES 前から
        // 着地直後の復帰を含む LAND_TAIL_FRAMES 後までを切り出す。
        let land_center = landed_frame.unwrap_or(total_frames.saturating_sub(30));
        let land_start = land_center.saturating_sub(LAND_LEAD_FRAMES).max(1);
        let land_count = LAND_LEAD_FRAMES + LAND_TAIL_FRAMES + 1;

        // land.mp4: -start_number で着地付近の連番だけを読む。
        let land_result = std::process::Command::new("ffmpeg")
            .args([
                "-y",
                "-framerate",
                SKILL_VIDEO_FPS,
                "-start_number",
                &land_start.to_string(),
                "-i",
                &input_pattern,
                "-frames:v",
                &land_count.to_string(),
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-crf",
                "18",
                "-movflags",
                "+faststart",
            ])
            .arg(&land_out)
            .output();
        match land_result {
            Ok(out) if out.status.success() => {
                info!("[AutoCapture] encoded {}", land_out);
            }
            Ok(out) => {
                warn!(
                    "[AutoCapture] ffmpeg (land) failed ({}): {}",
                    out.status,
                    String::from_utf8_lossy(&out.stderr)
                );
            }
            Err(e) => {
                warn!("[AutoCapture] ffmpeg not found: {e}");
            }
        }

        // jump.mp4: 全フレーム（離陸→頂点→下降→着地→復帰）。
        let jump_result = std::process::Command::new("ffmpeg")
            .args([
                "-y",
                "-framerate",
                SKILL_VIDEO_FPS,
                "-i",
                &input_pattern,
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-crf",
                "18",
                "-movflags",
                "+faststart",
            ])
            .arg(&jump_out)
            .output();
        match jump_result {
            Ok(out) if out.status.success() => {
                info!("[AutoCapture] encoded {}", jump_out);
            }
            Ok(out) => {
                warn!(
                    "[AutoCapture] ffmpeg (jump) failed ({}): {}",
                    out.status,
                    String::from_utf8_lossy(&out.stderr)
                );
            }
            Err(e) => {
                warn!("[AutoCapture] ffmpeg not found: {e}");
            }
        }

        // mp4 ができたので連写フレームは削除する。
        let _ = std::fs::remove_dir_all(dir);
    });
}

/// MoveClip のジャンプ入力を1フレームだけ `CaptureMoveDrive` へ反映する。
/// `player_move` は Update で走るため、PreUpdate で jump を立てれば
/// 同フレームの just_pressed 相当として機能する。
fn inject_move_drive(
    mut drive: ResMut<crate::gameplay::CaptureMoveDrive>,
    mut director: ResMut<CaptureDirector>,
) {
    if director.finished {
        return;
    }
    drive.jump = director.pending_move_jump;
    director.pending_move_jump = false;
}

/// 連番フレームが全てディスクに書き出されるのを待ってから、
/// ffmpeg で mp4 を自動生成する共通スレッド処理。
/// フレームは `frame_%04d.png` 連番。スクリーンショット保存は
/// 非同期なので、完了検知はファイル数で行う。
fn spawn_encode_job(
    frames_dir: String,
    output_path: String,
    fps: &'static str,
    expected_frames: u32,
) {
    std::thread::spawn(move || {
        let dir = std::path::Path::new(&frames_dir);
        // 最大10秒待つ（1フレームあたりの保存が遅い環境向け）。
        for _ in 0..100 {
            let all_saved =
                (1..=expected_frames).all(|i| dir.join(format!("frame_{i:04}.png")).exists());
            if all_saved {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }

        let input_pattern = format!("{frames_dir}/frame_%04d.png");
        let output = std::path::Path::new(&output_path);
        let result = std::process::Command::new("ffmpeg")
            .args([
                "-y",
                "-framerate",
                fps,
                "-i",
                &input_pattern,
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
                info!("[AutoCapture] encoded {}", output.display());
                // mp4 ができたので連写フレームは削除する
                // （残すと次回キャプチャと混在して容量を圧迫する）。
                let _ = std::fs::remove_dir_all(dir);
            }
            Ok(out) => {
                warn!(
                    "[AutoCapture] ffmpeg failed ({}): {}",
                    out.status,
                    String::from_utf8_lossy(&out.stderr)
                );
            }
            Err(e) => {
                warn!("[AutoCapture] ffmpeg not found: {e}");
            }
        }
    });
}

/// スキル連写フレームから `captures/{output_name}.mp4` を生成する。
/// フレームは `captures/skill_frames/{round}/` に分けてある。
fn spawn_ffmpeg_encode(round_dir: &str, output_name: &str) {
    spawn_encode_job(
        format!("captures/skill_frames/{round_dir}"),
        format!("captures/{output_name}.mp4"),
        SKILL_VIDEO_FPS,
        SKILL_FRAME_COUNT,
    );
}

/// パーティクル連写フレームから `captures/particles/{name}.mp4` を生成する。
/// `frame_count` は撮影した連番フレームの総数。
fn spawn_particle_encode(name: &str, frame_count: u32) {
    spawn_encode_job(
        format!("captures/{PARTICLE_FRAMES_SUBDIR}/{name}"),
        format!("captures/particles/{name}.mp4"),
        PARTICLE_VIDEO_FPS,
        frame_count,
    );
}

/// スキル入力の注入。`pending_skill_press` のフレームでスキルキーを
/// 押下し、次の PreUpdate で離す（just_pressed を1回だけ立てる）。
fn inject_skill_input(
    settings: Res<GameSettings>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut director: ResMut<CaptureDirector>,
) {
    if director.finished {
        return;
    }
    // Esc はスキルキーより優先（ポーズ開閉が先に処理される）。
    if director.pending_escape_press {
        director.pending_escape_press = false;
        keys.press(KeyCode::Escape);
        director.skill_held = Some(KeyCode::Escape);
        return;
    }
    if let Some(key) = director.skill_held.take() {
        keys.release(key);
        return;
    }
    // Bの要求を優先（同フレームに両方押すとAが先に処理されてBが流れる）。
    let pending = if director.pending_skill_b_press {
        director.pending_skill_b_press = false;
        Some(settings.key_bindings.skill_secondary)
    } else if director.pending_skill_press {
        director.pending_skill_press = false;
        Some(settings.key_bindings.skill_primary)
    } else {
        None
    };
    if let Some(key) = pending {
        keys.press(key);
        director.skill_held = Some(key);
    }
}

/// キャプチャ用の環境差し替え記録。
/// - `all`: `Particles` 中に隠した全 Visibility エンティティ（entity → 隠す前の Visibility）
/// - `sky`: `Particles`/`SkillFrames` 中だけ隠す SkyDome
/// - `clear_color`: 空を黒にする前の ClearColor
#[derive(Resource, Default)]
struct CaptureHiddenEnv {
    all: HashMap<Entity, Visibility>,
    sky: Vec<(Entity, Option<Visibility>)>,
    clear_color: Option<ClearColor>,
}

/// `Particles`/`SkillFrames` フェーズの間、スカイドームを隠して
/// ClearColor を黒にし、パーティクルやスキル演出が見やすい背景にする。
/// `Particles` 中は対象エフェクト以外の全 Visibility を隠し、
/// 他のモデル・エフェクト・UI が写り込まないようにする。
/// フェーズを抜けたら全て元の状態へ復元する。
fn capture_environment(
    mut commands: Commands,
    director: Res<CaptureDirector>,
    mut hidden: ResMut<CaptureHiddenEnv>,
    sky_roots: Query<Entity, With<SkyDome>>,
    children: Query<&Children>,
    visibilities: Query<&Visibility>,
    world_visibility: Query<&InheritedVisibility>,
    view_visibilities: Query<&ViewVisibility>,
    visibility_entities: Query<(Entity, &Visibility)>,
    // 撮影対象として明示的に印を付けたエンティティ（パーティクルの
    // root＋子孫、および誘導モート/ゴースト）。これらは hide-all の
    // 対象外として keep に残す。
    marked_entities: Query<Entity, With<CaptureFxTarget>>,
    mut clear_color: ResMut<ClearColor>,
) {
    let in_particles = matches!(
        director.phase,
        CapturePhase::Particles { .. } | CapturePhase::GuideMotes { .. }
    );
    let want_sky_black = in_particles || matches!(director.phase, CapturePhase::SkillFrames { .. });

    // all-hide の対象外：撮影対象エフェクトとその子孫、
    // CaptureFxTarget を持つ誘導モート等、および SkyDome 系
    // （空は下の sky ロジックが別途管理する）。
    let mut keep = HashSet::new();
    for entity in &marked_entities {
        keep.insert(entity);
    }
    // GuideMotes の撮影対象（モート/ゴースト）は CaptureFxTarget の
    // 反映を待たず director 側の一覧から直接 keep に入れる。
    for &entity in &director.guide_targets {
        keep.insert(entity);
    }
    if let Some(focus) = director.particle_focus {
        let mut stack = vec![focus];
        while let Some(entity) = stack.pop() {
            keep.insert(entity);
            if let Ok(child_list) = children.get(entity) {
                stack.extend(child_list.iter());
            }
        }
    }
    let mut stack: Vec<Entity> = sky_roots.iter().collect();
    while let Some(entity) = stack.pop() {
        keep.insert(entity);
        if let Ok(child_list) = children.get(entity) {
            stack.extend(child_list.iter());
        }
    }

    // 一時診断：keep 集合とフォーカスの子孫数を確認する。
    if in_particles && director.frames <= 3 {
        let focus_children = director
            .particle_focus
            .and_then(|f| children.get(f).ok().map(|c| c.len()));
        // フォーカス＋子孫の可視性コンポーネント状態をダンプする。
        let mut vis_dump = String::new();
        if let Some(focus) = director.particle_focus {
            let mut stack = vec![focus];
            while let Some(e) = stack.pop() {
                let v = visibilities
                    .get(e)
                    .ok()
                    .map(|x| format!("{:?}", x))
                    .unwrap_or_else(|| "none".into());
                let iv = world_visibility
                    .get(e)
                    .ok()
                    .map(|x| x.get())
                    .unwrap_or(false);
                let vv = view_visibilities
                    .get(e)
                    .ok()
                    .map(|x| x.get())
                    .unwrap_or(false);
                vis_dump.push_str(&format!(" [{}]V={} IV={} VV={}", e, v, iv, vv));
                if let Ok(cl) = children.get(e) {
                    stack.extend(cl.iter());
                }
            }
        }
        info!(
            "[AutoCapture][diag] focus={:?} keep={} focus_children={:?} vis_entities={}{}",
            director.particle_focus,
            keep.len(),
            focus_children,
            visibility_entities.iter().count(),
            vis_dump
        );
    }

    // keep 対象が以前のフレームで hide-all に畳み込まれていた場合に備え、
    // keep 入りした時点で記録済みの Visibility を復元する
    // （誘導モートは Particles フェーズ中に既に存在し得るため、
    //   後から keep に入っても Hidden のまま残るのを防ぐ）。
    for &entity in &keep {
        if let Some(prior) = hidden.all.remove(&entity) {
            if let Ok(mut ec) = commands.get_entity(entity) {
                ec.insert(prior);
            }
        }
    }

    // --- 全要素: Particles 中は対象エフェクト以外を非表示 ---
    // 1回きりの一括非表示では、撮影中に新しく出た攻撃エフェクトや
    // 非同期ロードの子孫が残ってしまうため、フェーズ中は毎フレーム
    // 「まだ隠していない/再表示された」エンティティを畳み込む。
    // KAKEN_CAPTURE_NO_HIDE=1 で全要素非表示を無効化する診断モード。
    let no_hide = std::env::var_os("KAKEN_CAPTURE_NO_HIDE").is_some();
    if in_particles && !no_hide {
        for (entity, visibility) in &visibility_entities {
            if keep.contains(&entity) {
                continue;
            }
            if hidden.all.contains_key(&entity) {
                if *visibility != Visibility::Hidden {
                    commands.entity(entity).insert(Visibility::Hidden);
                }
            } else {
                hidden.all.insert(entity, *visibility);
                commands.entity(entity).insert(Visibility::Hidden);
            }
        }
    } else if !hidden.all.is_empty() {
        let restored = hidden.all.len();
        for (entity, prior) in hidden.all.drain() {
            if let Ok(mut ec) = commands.get_entity(entity) {
                ec.insert(prior);
            }
        }
        info!("[AutoCapture] restored {} hidden entities", restored);
    }

    // --- 空: Particles/SkillFrames 中は黒背景 ---
    if want_sky_black && hidden.sky.is_empty() {
        hidden.clear_color = Some(clear_color.clone());
        *clear_color = ClearColor(Color::BLACK);
        let mut stack: Vec<Entity> = sky_roots.iter().collect();
        while let Some(entity) = stack.pop() {
            let prior = visibilities.get(entity).ok().map(|v| *v);
            hidden.sky.push((entity, prior));
            if let Ok(mut ec) = commands.get_entity(entity) {
                ec.insert(Visibility::Hidden);
            }
            if let Ok(child_list) = children.get(entity) {
                for child in child_list.iter() {
                    stack.push(child);
                }
            }
        }
        info!("[AutoCapture] black sky for effect capture");
    } else if !want_sky_black && (!hidden.sky.is_empty() || hidden.clear_color.is_some()) {
        for (entity, prior) in hidden.sky.drain(..) {
            if let Ok(mut ec) = commands.get_entity(entity) {
                match prior {
                    Some(v) => {
                        ec.insert(v);
                    }
                    None => {
                        ec.remove::<Visibility>();
                    }
                }
            }
        }
        if let Some(prior) = hidden.clear_color.take() {
            *clear_color = prior;
        }
        info!("[AutoCapture] restored sky and clear color");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particle_kinds_are_unique_and_named() {
        let kinds = particle_kinds();
        assert!(kinds.len() >= 5);
        for (i, (name, _)) in kinds.iter().enumerate() {
            assert!(!name.is_empty());
            // ファイル名に使うので連番との重複がないこと。
            assert!(!name.contains('/'));
            let _ = i;
        }
        let mut names: Vec<&str> = kinds.iter().map(|(n, _)| *n).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), kinds.len());
    }

    #[test]
    fn director_starts_idle_and_blocks_retrigger() {
        let director = CaptureDirector::default();
        assert_eq!(director.phase, CapturePhase::Idle);
        assert!(!director.finished);
        assert!(!director.pending_skill_press);
    }
}
