//! ドラゴンの各行動パターンを動画撮影する自動キャプチャ（開発/テスト専用）。
//!
//! `KAKEN_DRAGON_CAPTURE` 環境変数または実行中の `3` キーで開始する。
//! `KAKEN_DRAGON_CAPTURE_BREATH_ONLY=1` を併用するとブレスだけを撮影する。
//! ドラゴン戦テスト（`KAKEN_DRAGON_TEST`）を自動で有効化するため、
//! 通常は `KAKEN_DRAGON_CAPTURE=1 cargo run` だけでよい。
//!
//! アリーナのドラゴンに対し、各攻撃（ブレス/突進/尻尾払い/噛みつき/
//! 急降下）をテレグラフ開始から回復完了まで1フレームずつ連写し、
//! 完了後に ffmpeg で `captures/dragon_<技名>.mp4` を自動生成する。
//! フレームは `captures/dragon_frames/<技名>/frame_XXXX.png` に残る。
//!
//! 通常プレイには一切影響しない。トリガーされるまで全システムは
//! 早期 return し、スクリーンショットも生成されない。

use avian3d::prelude::{LinearVelocity, Position};
use bevy::prelude::*;
use bevy::render::view::window::screenshot::{Screenshot, save_to_disk};

use super::camera::TpsCamera;
use super::combat_selftest::DragonArenaTest;
use super::dragon::attack::dragon_feet_offset;
use super::dragon::{
    DRAGON_GROUNDED_DWELL, DragonAct, DragonActCues, DragonBehavior, DragonBehaviorState,
    DragonSpawnIntro, get_pattern_by_act,
};
use super::scene::PlayerColliderInitialized;
use super::{
    Character, Dragon, LookAngles, PLAYER_COLLIDER_HALF_HEIGHT, PauseMenuState, Player, SkyDome,
};
use crate::AppState;
use crate::menu::hud::hp::HpBarsRoot;
use crate::menu::hud::objective::ObjectiveIndicatorRoot;
use crate::menu::hud::quest::QuestLogRoot;
use crate::menu::hud::skill::{ComboDisplayRoot, SkillHudRoot};
use crate::menu::hud::tutorial::{ControlsTutorialRoot, TutorialCamera};

const CAPTURE_ROOT: &str = "captures";
/// 技ごとの連写フレーム保存先（`captures/dragon_frames/<name>/`）。
const FRAMES_SUBDIR: &str = "dragon_frames";
/// プレイヤーを技に応じた位置へ配置してから発動までの安定化フレーム数。
const SETUP_FRAMES: u32 = 45;
/// 1技の撮影終了後、次の技へ移るまでのインターバルフレーム数。
const GAP_FRAMES: u32 = 25;
/// 1技あたりの連写フレーム数の上限（ハング時の保険。通常は状態遷移で終了）。
const ACTION_TIMEOUT_FRAMES: u32 = 2400;
/// 動画化する際のfps（スクリーンショット読み戻しで実測約18fps）。
const VIDEO_FPS: &str = "18";

/// 撮影対象の技と、ドラゴンからの水平距離[m]。
/// 距離は各技が「それらしく見える」フレーミング用の目安。
struct ActShot {
    act: DragonAct,
    name: &'static str,
    distance: f32,
    /// シネマティックカメラ位置（ドラゴン原点からのオフセット）。
    /// 既定はドラゴン全身（翼幅約34m）が収まる +X 側 38m。
    cam_offset: Vec3,
    /// カメラ注視点（ドラゴン原点からのオフセット）。
    look_offset: Vec3,
}

const DEFAULT_CAM_OFFSET: Vec3 = Vec3::new(38.0, 8.0, 0.0);
const DEFAULT_LOOK_OFFSET: Vec3 = Vec3::new(0.0, 5.0, 0.0);

const ACT_SHOTS: &[ActShot] = &[
    ActShot {
        act: DragonAct::Breath,
        name: "breath",
        distance: 18.0,
        // 火球の見た目（honoo_layers.glb の炎カード）は飛翔方向±Zを向く
        // 板ポリなので、真横(+X)のカメラではエッジオンになりほぼ見えない。
        // そのため弾道と同じZ軸方向の斜め前（+Z側・やや+X）にカメラを置き、
        // カード面がカメラを向く構図にする。プレイヤー位置（Z+18）を
        // 避けて斜めに外すことで、火球がカメラを真正面から通過する
        // 全面被曝フレームも防ぐ。
        cam_offset: Vec3::new(10.0, 8.0, 24.0),
        look_offset: Vec3::new(0.0, 6.0, 12.0),
    },
    ActShot {
        act: DragonAct::Charge,
        name: "charge",
        distance: 18.0,
        cam_offset: DEFAULT_CAM_OFFSET,
        look_offset: DEFAULT_LOOK_OFFSET,
    },
    ActShot {
        act: DragonAct::TailSweep,
        name: "tail_sweep",
        distance: 7.0,
        cam_offset: DEFAULT_CAM_OFFSET,
        look_offset: DEFAULT_LOOK_OFFSET,
    },
    ActShot {
        act: DragonAct::Bite,
        name: "bite",
        distance: 4.0,
        cam_offset: DEFAULT_CAM_OFFSET,
        look_offset: DEFAULT_LOOK_OFFSET,
    },
    ActShot {
        act: DragonAct::Swoop,
        name: "swoop",
        distance: 15.0,
        cam_offset: DEFAULT_CAM_OFFSET,
        look_offset: DEFAULT_LOOK_OFFSET,
    },
];
const ACT_COUNT: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragonCapturePhase {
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
struct DragonCaptureDirector {
    phase: DragonCapturePhase,
    /// 各フェーズ内のフレームカウンタ。
    frames: u32,
    /// 現在の Action で Attack/Recover を経たか（Idle復帰判定用）。
    seen_attack: bool,
    /// 各技で保存したフレーム数（エンコード用）。
    recorded: [u32; ACT_COUNT],
    /// 完了後の再トリガーを防ぐフラグ。
    finished: bool,
}

impl Default for DragonCaptureDirector {
    fn default() -> Self {
        Self {
            phase: DragonCapturePhase::Idle,
            frames: 0,
            seen_attack: false,
            recorded: [0; ACT_COUNT],
            finished: false,
        }
    }
}

/// 起動時に一度だけ評価する自動開始フラグ。
#[derive(Resource, Default)]
struct DragonCaptureAutostart(bool);

#[derive(Resource)]
struct DragonCaptureConfig {
    act_count: usize,
}

pub struct DragonCapturePlugin;

impl Plugin for DragonCapturePlugin {
    fn build(&self, app: &mut App) {
        let autostart = std::env::var_os("KAKEN_DRAGON_CAPTURE").is_some_and(|v| {
            let s = v.to_string_lossy().trim().to_ascii_lowercase();
            !(s.is_empty() || s == "0" || s == "false" || s == "off" || s == "disable")
        });
        let breath_only = std::env::var_os("KAKEN_DRAGON_CAPTURE_BREATH_ONLY").is_some_and(|v| {
            let s = v.to_string_lossy().trim().to_ascii_lowercase();
            !(s.is_empty() || s == "0" || s == "false" || s == "off" || s == "disable")
        });
        app.insert_resource(DragonCaptureAutostart(autostart))
            .insert_resource(DragonCaptureConfig {
                act_count: if breath_only { 1 } else { ACT_COUNT },
            })
            .init_resource::<DragonCaptureDirector>()
            .add_systems(Update, dragon_capture_trigger)
            .add_systems(
                Update,
                // TPSカメラ・画面シェイクの後に走らせ、撮影用カメラ
                // オーバーライドが上書きされないようにする。
                dragon_capture_director
                    .run_if(in_state(crate::AppState::InGame))
                    .after(super::camera::camera_orbit_and_follow)
                    .after(super::camera::apply_screen_shake),
            )
            .add_systems(
                Update,
                dragon_capture_environment.run_if(in_state(crate::AppState::InGame)),
            )
            // キャプチャ中はプレイヤー操作をロックする（毎フレーム同期）。
            .add_systems(Update, sync_dragon_capture_input_lock)
            .init_resource::<DragonCaptureEnv>();
    }
}

/// キャプチャ対象フレームを1枚キューする。
/// `KAKEN_CAPTURE_TAG` で出力名に付ける識別子（炎方式比較キャプチャ用）。
/// 空なら従来通り `dragon_<技名>.mp4`。設定時は
/// `dragon_<tag>_<技名>.mp4` と `dragon_frames/<tag>_<技名>/` になる。
fn capture_tag() -> &'static str {
    static TAG: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TAG.get_or_init(|| {
        std::env::var("KAKEN_CAPTURE_TAG")
            .map(|v| {
                v.trim()
                    .chars()
                    .map(|c| {
                        if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                            c
                        } else {
                            '_'
                        }
                    })
                    .collect::<String>()
            })
            .unwrap_or_default()
    })
    .as_str()
}

/// 技名にタグを畳み込んだ出力用スラグ（`tag_name` または `name`）。
fn shot_slug(name: &str) -> String {
    let tag = capture_tag();
    if tag.is_empty() {
        name.to_string()
    } else {
        format!("{tag}_{name}")
    }
}

fn queue_dragon_screenshot(commands: &mut Commands, act_name: &str, index: u32) {
    let path = std::path::Path::new(CAPTURE_ROOT)
        .join(FRAMES_SUBDIR)
        .join(shot_slug(act_name))
        .join(format!("frame_{index:04}.png"));
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
}

/// キャプチャの進行状態に合わせて `CaptureInputLock.dragon_capture` を同期する。
/// Idle/Done 以外のフェーズ中はプレイヤーのカメラ・移動・攻撃入力を止め、
/// 自動化された制御（テレポート配置＋シネマティックカメラ）だけが効く。
fn sync_dragon_capture_input_lock(
    director: Res<DragonCaptureDirector>,
    mut lock: ResMut<super::CaptureInputLock>,
) {
    lock.dragon_capture = !matches!(
        director.phase,
        DragonCapturePhase::Idle | DragonCapturePhase::Done
    );
}

/// `3` キーで開始、`4` キーでキャンセル/リセット。
/// 進行中・完了後の再トリガーは無視して二重起動を防ぐ。
fn dragon_capture_trigger(
    keys: Res<ButtonInput<KeyCode>>,
    autostart: Res<DragonCaptureAutostart>,
    app_state: Res<State<AppState>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut director: ResMut<DragonCaptureDirector>,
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
    // `4` キー：進行中なら中断してHUDを復帰、完了後なら最初からやり直せるようにする。
    if keys.just_pressed(KeyCode::Digit4) {
        if director.phase != DragonCapturePhase::Idle || director.finished {
            for mut v in &mut hud_roots {
                *v = Visibility::Inherited;
            }
            director.phase = DragonCapturePhase::Idle;
            director.frames = 0;
            director.seen_attack = false;
            director.finished = false;
            info!("[DragonCapture] sequence cancelled/reset");
        }
        return;
    }

    // オートスタートでタイトルに留まっている間は Loading へ進め続ける
    // （スタートボタンと同じ StartMenu→Loading→InGame の遷移）。
    // トリガー時点ではまだ Boot/StartMenu 遷移中のことがあるため、
    // WaitReady の間は毎フレーム確認する。
    if autostart.0
        && director.phase == DragonCapturePhase::WaitReady
        && *app_state.get() == AppState::StartMenu
    {
        next_state.set(AppState::Loading);
    }

    if director.finished {
        return;
    }
    let manual = keys.just_pressed(KeyCode::Digit3);
    if !(autostart.0 || manual) || director.phase != DragonCapturePhase::Idle {
        return;
    }

    // 出力ディレクトリを先に作る（失敗してもキャプチャ自体は続行）。
    for shot in ACT_SHOTS {
        let _ = std::fs::create_dir_all(
            std::path::Path::new(CAPTURE_ROOT)
                .join(FRAMES_SUBDIR)
                .join(shot_slug(shot.name)),
        );
    }

    info!(
        "[DragonCapture] sequence started (trigger: {})",
        if manual { "key '3'" } else { "autostart" }
    );
    director.frames = 0;
    director.phase = DragonCapturePhase::WaitReady;
}

/// ドラゴンキャプチャ中の空（スカイドーム＋クリアカラー）を黒にする記録。
#[derive(Resource, Default)]
struct DragonCaptureEnv {
    sky: Vec<(Entity, Option<Visibility>)>,
    clear_color: Option<ClearColor>,
}

/// キャプチャ進行中（Idle/Done以外）はスカイドームを隠して
/// ClearColor を黒にし、ドラゴンのシルエットとエフェクトを見やすくする。
/// 終了・キャンセル時に元へ戻す。
fn dragon_capture_environment(
    mut commands: Commands,
    director: Res<DragonCaptureDirector>,
    mut hidden: ResMut<DragonCaptureEnv>,
    sky_roots: Query<Entity, With<SkyDome>>,
    children: Query<&Children>,
    visibilities: Query<&Visibility>,
    mut clear_color: ResMut<ClearColor>,
) {
    let capturing = !matches!(
        director.phase,
        DragonCapturePhase::Idle | DragonCapturePhase::Done
    );
    if capturing && hidden.sky.is_empty() {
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
        info!("[DragonCapture] black sky for capture");
    } else if !capturing && (!hidden.sky.is_empty() || hidden.clear_color.is_some()) {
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
        info!("[DragonCapture] restored sky and clear color");
    }
}

/// ドラゴン行動キャプチャの状態機械。
/// ドラゴンの `DragonBehavior` を直接 `Telegraph(act)` に遷移させ、
/// あとは通常の状態機械（Telegraph→Attack→Recover→Idle）に任せる。
#[allow(clippy::too_many_arguments)]
fn dragon_capture_director(
    mut commands: Commands,
    mut director: ResMut<DragonCaptureDirector>,
    capture_config: Res<DragonCaptureConfig>,
    pause_menu: Res<PauseMenuState>,
    // ドラゴン（出現シーケンス中は行動システムと同じく除外する）。
    mut dragon_query: Query<
        (&Transform, &mut DragonBehavior, &mut DragonActCues),
        (With<Dragon>, Without<DragonSpawnIntro>, Without<Player>),
    >,
    spawn_intro_query: Query<(), With<DragonSpawnIntro>>,
    dragon_test: Option<Res<DragonArenaTest>>,
    // プレイヤーのテレポート・回復用。
    mut player_query: Query<
        (
            &mut Transform,
            &mut Position,
            &mut LinearVelocity,
            &mut LookAngles,
            &mut Character,
            Option<&mut super::player::PlayerRecoveryCheckpoint>,
            Option<&PlayerColliderInitialized>,
        ),
        With<Player>,
    >,
    // チュートリアルオーバーレイ。キャプチャ中は撤去する。
    tutorial_entities: Query<Entity, Or<(With<ControlsTutorialRoot>, With<TutorialCamera>)>>,
    // シネマティック撮影用にカメラを直接制御する
    // （TPSカメラはプレイヤー基準でドラゴンが画角から溢れるため）。
    mut camera_query: Query<&mut Transform, (With<TpsCamera>, Without<Player>, Without<Dragon>)>,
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
) {
    if matches!(
        director.phase,
        DragonCapturePhase::Idle | DragonCapturePhase::Done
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

    match director.phase {
        DragonCapturePhase::Idle | DragonCapturePhase::Done => {}

        // --- ドラゴン出現待ち ---
        DragonCapturePhase::WaitReady => {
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
                director.phase = DragonCapturePhase::Setup { act: 0 };
                director.frames = 0;
            }
        }

        // --- プレイヤー配置 ---
        DragonCapturePhase::Setup { act } => {
            if let Ok((dragon_transform, _, _)) = dragon_query.single() {
                frame_dragon_camera(&mut camera_query, dragon_transform, &ACT_SHOTS[act]);
            }
            if director.frames == 1 {
                let distance = ACT_SHOTS[act].distance;
                place_player_for_act(&mut dragon_query, &mut player_query, distance);
            }
            // ドラゴンが勝手に技を選ばないようクールダウンを伸ばしておく
            // （各技の発動時に 0 へ戻す）。
            if let Ok((_, mut behavior, _)) = dragon_query.single_mut() {
                behavior.cooldown_timer = 999.0;
            }
            if director.frames >= SETUP_FRAMES {
                director.phase = DragonCapturePhase::Action { act };
                director.frames = 0;
                director.seen_attack = false;
            }
        }

        // --- 技の連写 ---
        DragonCapturePhase::Action { act } => {
            let shot = &ACT_SHOTS[act];
            let Ok((dragon_transform, mut behavior, mut cues)) = dragon_query.single_mut() else {
                // ドラゴンが消えた（死亡など）→ 中断して完了扱い。
                director.phase = DragonCapturePhase::Done;
                director.finished = true;
                restore_hud(&mut hud_roots);
                spawn_dragon_encode(director.recorded);
                warn!("[DragonCapture] dragon lost during capture; aborting");
                return;
            };

            // ドラゴン全体が収まるシネマティックカメラに毎フレーム合わせる
            // （Swoop の飛行や Charge の移動に追従する）。
            frame_dragon_camera(&mut camera_query, dragon_transform, shot);

            // 最初のフレームでテレグラフを強制開始する。
            if director.frames == 1 {
                force_telegraph(&mut behavior, &mut cues, shot.act);
            }

            // Attack/Recover を経たか記録し、Idle復帰＝技終了とみなす。
            match behavior.state {
                DragonBehaviorState::Attack(_) | DragonBehaviorState::Recover => {
                    director.seen_attack = true;
                }
                DragonBehaviorState::Idle if director.seen_attack => {
                    director.recorded[act] = director.frames;
                    let next = act + 1;
                    director.phase = if next < capture_config.act_count {
                        DragonCapturePhase::Gap { next }
                    } else {
                        DragonCapturePhase::Done
                    };
                    director.frames = 0;
                    if matches!(director.phase, DragonCapturePhase::Done) {
                        director.finished = true;
                        restore_hud(&mut hud_roots);
                        spawn_dragon_encode(director.recorded);
                        info!("[DragonCapture] sequence finished: {}", CAPTURE_ROOT);
                    }
                    return;
                }
                _ => {}
            }

            // ハング保険：上限を超えたらその技をスキップして次へ。
            if director.frames >= ACTION_TIMEOUT_FRAMES {
                warn!("[DragonCapture] act {} timed out; skipping", shot.name);
                director.recorded[act] = director.frames;
                let next = act + 1;
                director.phase = if next < capture_config.act_count {
                    DragonCapturePhase::Gap { next }
                } else {
                    DragonCapturePhase::Done
                };
                director.frames = 0;
                if matches!(director.phase, DragonCapturePhase::Done) {
                    director.finished = true;
                    restore_hud(&mut hud_roots);
                    spawn_dragon_encode(director.recorded);
                    info!("[DragonCapture] sequence finished: {}", CAPTURE_ROOT);
                }
                return;
            }

            queue_dragon_screenshot(&mut commands, shot.name, director.frames);
        }

        // --- インターバル ---
        DragonCapturePhase::Gap { next } => {
            if let Ok((_, mut behavior, _)) = dragon_query.single_mut() {
                behavior.cooldown_timer = 999.0;
            }
            if director.frames >= GAP_FRAMES {
                director.phase = DragonCapturePhase::Setup { act: next };
                director.frames = 0;
            }
        }
    }
}

/// ドラゴンを指定した技のテレグラフ状態へ強制遷移させる。
/// `update_dragon_behavior` の Idle→Telegraph 遷移と同じ初期化を行う。
/// ドラゴン全体が収まるシネマティックカメラに毎フレーム合わせる。
/// TPSカメラはプレイヤーの後ろ数mにあり、ドラゴンの背丈・翼幅が
/// 画角（縦FOV 45°）から溢れてしまうため、撮影中はカメラを
/// ドラゴンの真横（+X側・やや俯瞰）へ引いて `look_at` で追従させる。
/// 真横にする理由：ドラゴンの攻撃はプレイヤー方向（+Z）へ進むため、
/// 後方カメラだと体当たり系の技で胴体がカメラに近づき画角から溢れる。
/// 側面なら攻撃中も距離がほぼ一定に保たれる。
/// ドラゴンGLB（scale 0.5適用後）は翼幅約28m・全長約34m・高さ約10m
/// あるため、側面では全長が画面横幅を決める。16:9の水平画角で
/// 余裕を持って収めるには約36m以上の距離が必要。
fn frame_dragon_camera(
    camera_query: &mut Query<&mut Transform, (With<TpsCamera>, Without<Player>, Without<Dragon>)>,
    dragon_transform: &Transform,
    shot: &ActShot,
) {
    let Ok(mut camera_transform) = camera_query.single_mut() else {
        return;
    };
    let dragon_pos = dragon_transform.translation;
    // カメラはドラゴンに追従するので攻撃で体が動いても構図は保たれる。
    // 既定は全長（約34m）が水平画角に収まる +X 側 38m。
    // ブレスなど主役が弾道の技は ActShot 側で寄りの構図を指定する。
    camera_transform.translation = dragon_pos + shot.cam_offset;
    // ドラゴン原点は足元。胴体中央〜頭部が入るよう少し上を注視点にする。
    camera_transform.look_at(dragon_pos + shot.look_offset, Vec3::Y);
}

pub(crate) fn force_telegraph(
    behavior: &mut DragonBehavior,
    cues: &mut DragonActCues,
    act: DragonAct,
) {
    let Some((telegraph, attack, recover)) = get_pattern_by_act(behavior, act)
        .map(|p| (p.telegraph_duration, p.attack_duration, p.recover_duration))
    else {
        warn!("[DragonCapture] no attack pattern for {:?}", act);
        return;
    };
    behavior.state = DragonBehaviorState::Telegraph(act);
    behavior.state_timer = telegraph;
    // 地上技はテレグラフ〜回復の全工程＋余韻の間接地を維持する
    // （ブレスは飛行し続けるため 0）。
    behavior.grounded_timer = if act == DragonAct::Breath {
        0.0
    } else {
        telegraph + attack + recover + DRAGON_GROUNDED_DWELL
    };
    behavior.cooldown_timer = 0.0;
    cues.telegraph_done = false;
    cues.attack_done = false;
    cues.locked_target = None;
}

/// 技に応じた距離へプレイヤーをテレポートし、HPを全快にする。
/// ドラゴン戦テストの `place_player_for_dragon_test` と同じ要領で、
/// Position/Transform/LookAngles/チェックポイントを同期させる。
pub(crate) fn place_player_for_act(
    dragon_query: &mut Query<
        (&Transform, &mut DragonBehavior, &mut DragonActCues),
        (With<Dragon>, Without<DragonSpawnIntro>, Without<Player>),
    >,
    player_query: &mut Query<
        (
            &mut Transform,
            &mut Position,
            &mut LinearVelocity,
            &mut LookAngles,
            &mut Character,
            Option<&mut super::player::PlayerRecoveryCheckpoint>,
            Option<&PlayerColliderInitialized>,
        ),
        With<Player>,
    >,
    distance: f32,
) {
    let Ok((dragon_transform, _, _)) = dragon_query.single() else {
        return;
    };
    let dragon_pos = dragon_transform.translation;

    // ドラゴン原点は足元より dragon_feet_offset() 上にある。
    // 足元の床から distance だけ +Z 側へプレイヤーを置く。
    let floor_y = dragon_pos.y - dragon_feet_offset();
    let feet_pos = Vec3::new(dragon_pos.x, floor_y, dragon_pos.z + distance);
    let to_dragon = Vec3::new(dragon_pos.x - feet_pos.x, 0.0, dragon_pos.z - feet_pos.z);
    // LookAngles/rotation の forward は -Z 基準：
    // yaw = atan2(-dir.x, -dir.z) で目的方向を向く。
    let yaw = if to_dragon.length_squared() > 1e-4 {
        (-to_dragon.x).atan2(-to_dragon.z)
    } else {
        0.0
    };

    for (
        mut transform,
        mut position,
        mut velocity,
        mut look,
        mut character,
        checkpoint,
        collider_info,
    ) in player_query.iter_mut()
    {
        let half_height = collider_info
            .map(|info| info.half_height)
            .unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);
        let target = feet_pos + Vec3::Y * (half_height + 0.05);
        transform.translation = target;
        transform.rotation = Quat::from_rotation_y(yaw);
        position.0 = target;
        *velocity = LinearVelocity::ZERO;
        look.yaw = yaw;
        look.pitch = 0.0;
        if let Some(mut checkpoint) = checkpoint {
            checkpoint.position = target;
        }
        // 連続被弾でゲームオーバーにならないよう全快に戻す。
        character.hp = character.max_hp;
    }
}

/// HUDルートを表示状態へ戻す。
pub(crate) fn restore_hud(
    hud_roots: &mut Query<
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
    for mut v in hud_roots.iter_mut() {
        *v = Visibility::Inherited;
    }
}

/// 各技の連写フレームが全てディスクに書き出されるのを待ってから、
/// ffmpeg で `captures/dragon_<技名>.mp4` を順に自動生成する。
/// スクリーンショット保存は非同期なので、完了検知はファイル数で行う。
fn spawn_dragon_encode(recorded: [u32; ACT_COUNT]) {
    std::thread::spawn(move || {
        for (i, shot) in ACT_SHOTS.iter().enumerate() {
            let expected = recorded[i];
            if expected == 0 {
                continue;
            }
            let frames_dir = std::path::Path::new(CAPTURE_ROOT)
                .join(FRAMES_SUBDIR)
                .join(shot_slug(shot.name));
            // 最大20秒待つ（1フレームあたりの保存が遅い環境向け）。
            'wait: for _ in 0..200 {
                for f in 1..=expected {
                    if !frames_dir.join(format!("frame_{f:04}.png")).exists() {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        continue 'wait;
                    }
                }
                break;
            }

            let output = std::path::Path::new(CAPTURE_ROOT)
                .join(format!("dragon_{}.mp4", shot_slug(shot.name)));
            let result = std::process::Command::new("ffmpeg")
                .args([
                    "-y",
                    "-framerate",
                    VIDEO_FPS,
                    "-i",
                    &format!(
                        "{}/{}/{}/frame_%04d.png",
                        CAPTURE_ROOT,
                        FRAMES_SUBDIR,
                        shot_slug(shot.name)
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
                    info!("[DragonCapture] encoded {}", output.display());
                    // mp4 ができたので連写フレームは削除する
                    // （残すと次回キャプチャと混在して容量を圧迫する）。
                    let _ = std::fs::remove_dir_all(&frames_dir);
                }
                Ok(out) => {
                    warn!(
                        "[DragonCapture] ffmpeg failed for {} ({}): {}",
                        shot.name,
                        out.status,
                        String::from_utf8_lossy(&out.stderr)
                    );
                }
                Err(e) => {
                    warn!("[DragonCapture] ffmpeg not found: {e}");
                }
            }
        }
        info!("[DragonCapture] all videos encoded");
    });
}
