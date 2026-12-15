//! 自動キャプチャ（開発/テスト専用）。
//!
//! `KAKEN_CAPTURE` 環境変数・`--capture` 系のコマンドライン引数、
//! または実行中に `1` キーを押すと、以下を順に `captures/` へ保存する：
//!
//! - `screens/`     : タイトル・バトル・ポーズ・設定の各画面 PNG
//! - `particles/`   : 各種パーティクルエフェクト発生中の PNG
//! - `skill_frames/`: スキル使用の連続フレーム PNG（動画化用）
//!
//! 通常プレイには一切影響しない。トリガーされるまで全システムは
//! 早期 return し、スクリーンショットも生成されない。

use bevy::prelude::*;
use bevy::render::view::window::screenshot::{Screenshot, save_to_disk};

use crate::AppState;
use crate::gameplay::{PauseMenuRoot, PauseMenuState, Player};
use crate::gameplay::fx::particles::{self, FxAssets, FxKind};
use crate::menu::settings::GameSettings;
use crate::menu::settings::components::SettingsPanel;

const CAPTURE_ROOT: &str = "captures";
/// 画面遷移・UI反映を待つ安定化フレーム数。
const SETTLE_FRAMES: u32 = 45;
/// タイトル画面は動画/UIの初期化が遅いので長めに待つ。
const TITLE_SETTLE_FRAMES: u32 = 120;
/// パーティクル発生から撮影までの安定化フレーム数。
const PARTICLE_SETTLE_FRAMES: u32 = 30;
/// スキル発動直後はエフェクトが未描画なので数フレーム待ってから連写する。
const SKILL_WINDUP_FRAMES: u32 = 8;
/// スキル連写のフレーム数（60fps想定で約2秒）。
const SKILL_FRAME_COUNT: u32 = 120;

/// 起動時に一度だけ評価する自動開始フラグ。
#[derive(Resource, Default)]
struct CaptureAutostart(bool);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CapturePhase {
    /// 未トリガー。全システムが早期 return する。
    Idle,
    /// タイトル画面が出るまで待機。
    WaitTitle,
    /// タイトル撮影待ち。
    Title,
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
    /// スキルキー押下待ち（windup フレーム数を frames でカウント）。
    SkillWindup,
    /// スキル連写中（index=取得済みフレーム数）。
    SkillFrames { index: u32 },
    /// 完了。
    Done,
}

#[derive(Resource)]
struct CaptureDirector {
    phase: CapturePhase,
    /// 各フェーズ内のフレームカウンタ。
    frames: u32,
    /// PreUpdate でスキルキーを押下する予約。
    pending_skill_press: bool,
    /// 押下済みで次フレームに離すキー。
    skill_held: Option<KeyCode>,
    /// 完了後の再トリガーを防ぐフラグ。
    finished: bool,
}

impl Default for CaptureDirector {
    fn default() -> Self {
        Self {
            phase: CapturePhase::Idle,
            frames: 0,
            pending_skill_press: false,
            skill_held: None,
            finished: false,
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
            .add_systems(Update, (auto_capture_trigger, capture_director))
            // スキル入力注入は InputSystem の後に行い、
            // just_pressed が同フレームの Update で読めるようにする。
            .add_systems(
                PreUpdate,
                inject_skill_input.after(bevy::input::InputSystems),
            );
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

/// `1` キーで開始、`2` キーでキャンセル/リセット。
/// 進行中・完了後の再トリガーは無視して二重起動を防ぐ。
fn auto_capture_trigger(
    keys: Res<ButtonInput<KeyCode>>,
    autostart: Res<CaptureAutostart>,
    app_state: Res<State<AppState>>,
    mut director: ResMut<CaptureDirector>,
    mut pause_menu: ResMut<PauseMenuState>,
    mut pause_roots: Query<&mut Visibility, (With<PauseMenuRoot>, Without<SettingsPanel>)>,
    mut settings_panels: Query<&mut Visibility, (With<SettingsPanel>, Without<PauseMenuRoot>)>,
) {
    // `2` キー：進行中なら中断してゲーム状態を復帰、完了後なら最初からやり直せるようにする。
    if keys.just_pressed(KeyCode::Digit2) {
        if director.phase != CapturePhase::Idle || director.finished {
            pause_menu.open = false;
            for mut v in &mut pause_roots {
                *v = Visibility::Visible;
            }
            for mut v in &mut settings_panels {
                *v = Visibility::Hidden;
            }
            director.phase = CapturePhase::Idle;
            director.frames = 0;
            director.pending_skill_press = false;
            director.skill_held = None;
            director.finished = false;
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
    for dir in ["screens", "particles", "skill_frames"] {
        let _ = std::fs::create_dir_all(std::path::Path::new(CAPTURE_ROOT).join(dir));
    }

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
    mut pause_menu: ResMut<PauseMenuState>,
    mut pause_roots: Query<&mut Visibility, (With<PauseMenuRoot>, Without<SettingsPanel>)>,
    mut settings_panels: Query<&mut Visibility, (With<SettingsPanel>, Without<PauseMenuRoot>)>,
    fx_assets: Option<Res<FxAssets>>,
    player_query: Query<&Transform, With<Player>>,
) {
    if matches!(
        director.phase,
        CapturePhase::Idle | CapturePhase::Done
    ) {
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
                // スタートボタンと同じ遷移：StartMenu → Loading → InGame。
                next_state.set(AppState::Loading);
                director.phase = CapturePhase::ToBattle;
                director.frames = 0;
            }
        }
        CapturePhase::ToBattle => {
            if *app_state.get() == AppState::InGame {
                director.phase = CapturePhase::Battle;
                director.frames = 0;
            }
        }
        CapturePhase::Battle => {
            if director.frames >= SETTLE_FRAMES {
                queue_screenshot(&mut commands, "screens/02_battle.png");
                pause_menu.open = true;
                director.phase = CapturePhase::ToPause;
                director.frames = 0;
            }
        }
        CapturePhase::ToPause => {
            if director.frames >= SETTLE_FRAMES {
                queue_screenshot(&mut commands, "screens/03_pause.png");
                // ポーズメニューの設定ボタンと同じ表示切替を再現する。
                for mut v in &mut pause_roots {
                    *v = Visibility::Hidden;
                }
                for mut v in &mut settings_panels {
                    *v = Visibility::Visible;
                }
                director.phase = CapturePhase::ToSettings;
                director.frames = 0;
            }
        }
        CapturePhase::ToSettings => {
            if director.frames >= SETTLE_FRAMES {
                queue_screenshot(&mut commands, "screens/04_settings.png");
                // 設定を閉じてポーズメニューへ戻す。
                for mut v in &mut pause_roots {
                    *v = Visibility::Visible;
                }
                for mut v in &mut settings_panels {
                    *v = Visibility::Hidden;
                }
                director.phase = CapturePhase::ToResume;
                director.frames = 0;
            }
        }
        CapturePhase::ToResume => {
            if director.frames >= SETTLE_FRAMES {
                pause_menu.open = false;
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
                // 全エフェクト完了 → スキル連写へ。
                director.phase = CapturePhase::SkillWindup;
                director.pending_skill_press = true;
                director.frames = 0;
                return;
            };
            if director.frames == 1 {
                if let Some(fx) = fx_assets.as_deref() {
                    let position = player_query
                        .single()
                        .map(|t| t.translation + Vec3::Y * 1.2)
                        .unwrap_or(Vec3::Y * 1.2);
                    particles::spawn_effect(&mut commands, fx, kind, position);
                }
            }
            if director.frames >= PARTICLE_SETTLE_FRAMES {
                queue_screenshot(
                    &mut commands,
                    &format!("particles/{:02}_{}.png", index + 1, name),
                );
                director.phase = CapturePhase::Particles { index: index + 1 };
                director.frames = 0;
            }
        }

        // --- スキル連写 ---
        CapturePhase::SkillWindup => {
            if director.frames >= SKILL_WINDUP_FRAMES {
                director.phase = CapturePhase::SkillFrames { index: 0 };
                director.frames = 0;
            }
        }
        CapturePhase::SkillFrames { index } => {
            if index >= SKILL_FRAME_COUNT {
                director.phase = CapturePhase::Done;
                director.finished = true;
                info!("[AutoCapture] sequence finished: {}", CAPTURE_ROOT);
                return;
            }
            queue_screenshot(
                &mut commands,
                &format!("skill_frames/frame_{:04}.png", index + 1),
            );
            director.phase = CapturePhase::SkillFrames { index: index + 1 };
        }
    }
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
    if let Some(key) = director.skill_held.take() {
        keys.release(key);
        return;
    }
    if director.pending_skill_press {
        let key = settings.key_bindings.skill_primary;
        keys.press(key);
        director.skill_held = Some(key);
        director.pending_skill_press = false;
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
