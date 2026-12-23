//! 攻撃アニメーションの自動キャプチャ（開発/検証専用）。
//!
//! `KAKEN_ATTACK_CAPTURE` 環境変数または `--attack-capture` 系の
//! コマンドライン引数で有効化する。有効時はタイトルを飛ばして
//! InGame へ直行し、実際の左クリック攻撃を数回発動して、
//! スイング中の連続フレームを `captures/attack/attack_XX/` へ保存する。
//!
//! スクリーンショットはフレーム末に非同期で撮られるため、
//! 保存枚数は `FRAME_STRIDE` 間引きで負荷を抑える。
//! 無効時は全システムが早期 return し、通常プレイに影響しない。

use bevy::input::ButtonInput;
use bevy::input::mouse::MouseButton;
use bevy::prelude::*;
use bevy::render::view::window::screenshot::{Screenshot, save_to_disk};

use crate::AppState;
use crate::gameplay::character::CombatState;
use crate::gameplay::player::animation::animation_node;
use crate::gameplay::player::attack::{AttackClip, ForcedAttackClip, SwordAttack};
use crate::gameplay::player::weapon::HeldSword;
use crate::gameplay::{Character, PauseMenuState, Player, PlayerAnimations};

const CAPTURE_ROOT: &str = "captures/attack";
/// InGame 到達後、シーンとアニメーショングラフの安定を待つフレーム数。
const SETTLE_FRAMES: u32 = 90;
/// 撮影する攻撃パターン数（AttackClip::ALL の全バリエーション）。
const ATTACK_COUNT: u32 = AttackClip::ALL.len() as u32;
/// スクリーンショットを撮る間隔（フレーム）。60fps想定で約30枚/秒。
const FRAME_STRIDE: u32 = 2;
/// 1回の攻撃で連写する最大フレーム数（約2.8秒 @60fps）。
const CAPTURE_MAX_FRAMES: u32 = 170;
/// 攻撃と攻撃の間の待機フレーム数（アニメ終了・クールダウン確認用）。
const BETWEEN_ATTACK_FRAMES: u32 = 60;
/// 攻撃キーの押下後、Attacking が始まるのを待つ猶予フレーム数。
const ATTACK_WATCH_FRAMES: u32 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// InGame 到達待ち。
    WaitGame,
    /// シーン安定待ち。
    Settle,
    /// 前の攻撃の余韻を撮り終えて次の攻撃まで待つ。
    Between,
    /// 左クリックをこれから注入する。
    PressAttack,
    /// スイング中の連写。
    Capturing {
        saw_attacking: bool,
    },
    Done,
}

#[derive(Resource)]
struct AttackCapture {
    enabled: bool,
    phase: Phase,
    /// 現在フェーズ内の経過フレーム数。
    frames: u32,
    /// 連写中の保存連番。
    shot_index: u32,
    attack_index: u32,
    /// 次の PreUpdate で左クリックを押す予約。
    pending_press: bool,
    /// 押下済みで次の PreUpdate で離す。
    mouse_held: bool,
}

impl Default for AttackCapture {
    fn default() -> Self {
        let enabled = std::env::var_os("KAKEN_ATTACK_CAPTURE").is_some()
            || std::env::args().any(|arg| {
                matches!(
                    arg.as_str(),
                    "--attack-capture" | "attack-capture" | "attackcapture"
                )
            });
        Self {
            enabled,
            phase: Phase::WaitGame,
            frames: 0,
            shot_index: 0,
            attack_index: 0,
            pending_press: false,
            mouse_held: false,
        }
    }
}

pub struct AttackCapturePlugin;

impl Plugin for AttackCapturePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AttackCapture>()
            .init_resource::<ForcedAttackClip>()
            // タイトルを飛ばして InGame へ直行する（アニメテストと同じ経路）。
            .add_systems(Startup, enter_game_for_attack_capture)
            .add_systems(
                Update,
                (attack_capture_director, attack_capture_probe)
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                PreUpdate,
                inject_attack_click.after(bevy::input::InputSystems),
            );
    }
}

fn enter_game_for_attack_capture(
    capture: Res<AttackCapture>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    if capture.enabled {
        info!("[AttackCapture] auto-starting gameplay for attack animation capture");
        next_state.set(AppState::Loading);
    }
}

/// attack_index に対応するクリップのフォルダ名（slash1, heavy 等）。
fn clip_folder_name(attack_index: u32) -> String {
    AttackClip::ALL
        .get(attack_index as usize)
        .map(|clip| format!("{:?}", clip).to_lowercase())
        .unwrap_or_else(|| format!("attack_{attack_index:02}"))
}

fn attack_dir(attack_index: u32) -> std::path::PathBuf {
    std::path::Path::new(CAPTURE_ROOT).join(clip_folder_name(attack_index))
}

fn queue_attack_shot(commands: &mut Commands, attack_index: u32, shot_index: u32) {
    let path = attack_dir(attack_index).join(format!("frame_{shot_index:04}.png"));
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
}

fn attack_capture_director(
    mut commands: Commands,
    mut capture: ResMut<AttackCapture>,
    mut forced_clip: ResMut<ForcedAttackClip>,
    pause_menu: Res<PauseMenuState>,
    character_query: Query<&Character, With<Player>>,
) {
    if !capture.enabled || matches!(capture.phase, Phase::Done) {
        return;
    }
    if pause_menu.open {
        return;
    }
    capture.frames += 1;

    let (combat_state, attack_cooldown) = character_query
        .single()
        .map(|c| (c.combat_state, c.attack_cooldown))
        .unwrap_or((CombatState::Idle, 0.0));

    match capture.phase {
        Phase::WaitGame => {
            // このシステムは InGame でしか動かないので、
            // 初回実行＝InGame 到達とみなして安定待ちへ進む。
            capture.phase = Phase::Settle;
            capture.frames = 0;
        }
        Phase::Settle => {
            if capture.frames >= SETTLE_FRAMES {
                forced_clip.0 = AttackClip::ALL.get(capture.attack_index as usize).copied();
                let _ = std::fs::create_dir_all(attack_dir(capture.attack_index));
                capture.phase = Phase::PressAttack;
                capture.frames = 0;
            }
        }
        Phase::Between => {
            // 攻撃が完全に終わり、クールダウンも明けてから次へ。
            if capture.frames >= BETWEEN_ATTACK_FRAMES
                && combat_state == CombatState::Idle
                && attack_cooldown <= 0.0
            {
                if capture.attack_index + 1 >= ATTACK_COUNT {
                    capture.phase = Phase::Done;
                    forced_clip.0 = None;
                    info!("[AttackCapture] finished: {}", CAPTURE_ROOT);
                } else {
                    capture.attack_index += 1;
                    forced_clip.0 = AttackClip::ALL.get(capture.attack_index as usize).copied();
                    capture.phase = Phase::PressAttack;
                    capture.frames = 0;
                    capture.shot_index = 0;
                    let _ = std::fs::create_dir_all(attack_dir(capture.attack_index));
                }
            }
        }
        Phase::PressAttack => {
            // 次の PreUpdate で左クリックを1フレームだけ押す。
            capture.pending_press = true;
            capture.phase = Phase::Capturing {
                saw_attacking: false,
            };
            capture.frames = 0;
        }
        Phase::Capturing { saw_attacking } => {
            let saw = saw_attacking || combat_state == CombatState::Attacking;
            // Attacking を観測した後に Idle へ戻った＝スイング終了。
            // 見た目の余韻を数フレーム撮ってから次の攻撃へ進む。
            let attack_over = saw && combat_state == CombatState::Idle && capture.frames > 30;
            let timed_out = capture.frames >= CAPTURE_MAX_FRAMES;
            let never_started = !saw && capture.frames >= ATTACK_WATCH_FRAMES;

            if capture.frames % FRAME_STRIDE == 0 {
                queue_attack_shot(&mut commands, capture.attack_index, capture.shot_index);
                capture.shot_index += 1;
            }

            if attack_over || timed_out || never_started {
                if never_started {
                    warn!(
                        "[AttackCapture] attack {} did not start (combat_state={combat_state:?})",
                        capture.attack_index
                    );
                }
                capture.phase = Phase::Between;
                capture.frames = 0;
            } else {
                capture.phase = Phase::Capturing { saw_attacking: saw };
            }
        }
        Phase::Done => {}
    }
}

/// 連写中の診断プローブ。剣（Hand_R 子）のワールド位置と、
/// 期待される攻撃ノードの再生状態（経過時間・重み・終了フラグ）を
/// 一定間隔でログに出す。アニメが実際に進んでいるか数値で検証する用。
fn attack_capture_probe(
    capture: Res<AttackCapture>,
    animations: Res<PlayerAnimations>,
    mut frame: Local<u32>,
    sword_query: Query<&GlobalTransform, (With<SwordAttack>, With<HeldSword>)>,
    attack_clip_query: Query<&SwordAttack>,
    melee_query: Query<(&SwordAttack, &HeldSword)>,
    players: Query<(&AnimationPlayer, &AnimationGraphHandle)>,
    player_roots: Query<(Entity, &Character), With<Player>>,
) {
    if !capture.enabled || !matches!(capture.phase, Phase::Capturing { .. }) {
        return;
    }
    *frame += 1;
    if *frame % 6 != 0 {
        return;
    }

    let sword_pos = sword_query
        .single()
        .map(|g| g.translation())
        .unwrap_or(Vec3::ZERO);
    let clip = attack_clip_query.single().ok().map(|a| a.clip);

    // player_animation の attack_info と同じ条件をここで再現して診断する。
    for (player_entity, character) in &player_roots {
        let melee_count = melee_query.iter().count();
        let found = melee_query
            .iter()
            .find(|(_, held)| held.player == player_entity)
            .map(|(a, _)| a.clip);
        info!(
            "[AttackCapture] f{} DIAG player={player_entity:?} combat={:?} melee_count={melee_count} find_clip={found:?}",
            *frame, character.combat_state
        );
    }

    for (player, graph) in &players {
        if graph.0 != animations.graph.0 {
            continue;
        }
        // 期待される攻撃ノードの状態を報告する。
        if let Some((kind, node)) = clip.map(|c| {
            let kind = crate::gameplay::player::animation::attack_clip_kind(c);
            (kind, animation_node(kind, &animations))
        }) {
            if let Some(active) = player.animation(node) {
                info!(
                    "[AttackCapture] f{} sword={sword_pos:?} expect={kind:?} elapsed={:.2} weight={:.2} finished={}",
                    *frame,
                    active.elapsed(),
                    active.weight(),
                    active.is_finished(),
                );
            } else {
                info!(
                    "[AttackCapture] f{} sword={sword_pos:?} expect={kind:?} NOT_PLAYING",
                    *frame
                );
            }
        }
        // 実際に重みを持っているノードも列挙（idle等が残っていないか確認）。
        let active_nodes: Vec<String> = [
            (animations.idle_node, "idle"),
            (animations.walk_node, "walk"),
            (animations.sprint_node, "sprint"),
            (animations.run_node, "run"),
            (animations.attack_slash1_node, "slash1"),
            (animations.attack_slash3_node, "slash3"),
            (animations.attack_slash4_node, "slash4"),
            (animations.attack_slash5_node, "slash5"),
            (animations.attack_heavy_node, "heavy"),
            (animations.attack_impact_node, "impact"),
            (animations.attack_spin_node, "spin"),
            (animations.attack_slide_node, "slide"),
            (animations.attack_jump_node, "jump"),
        ]
        .into_iter()
        .filter_map(|(node, name)| {
            player.animation(node).map(|a| {
                format!(
                    "{name}:w={:.2},e={:.2},fin={}",
                    a.weight(),
                    a.elapsed(),
                    a.is_finished()
                )
            })
        })
        .collect();
        info!(
            "[AttackCapture] f{} active=[{}]",
            *frame,
            active_nodes.join(" | ")
        );
    }
}

/// 左クリック押下の注入。`pending_press` のフレームでボタンを押し、
/// 次の PreUpdate で離す（just_pressed を1フレームだけ立てる）。
fn inject_attack_click(
    mut capture: ResMut<AttackCapture>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
) {
    if !capture.enabled {
        return;
    }
    if capture.mouse_held {
        capture.mouse_held = false;
        mouse.release(MouseButton::Left);
        return;
    }
    if capture.pending_press {
        capture.pending_press = false;
        mouse.press(MouseButton::Left);
        capture.mouse_held = true;
    }
}
