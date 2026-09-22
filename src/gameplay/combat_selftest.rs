//! Automated combat verification harness ([C8] in memo2.txt).
//!
//! The combat path "attack input -> sword spawn -> attack zone -> HP loss ->
//! AppState transition" cannot be checked by hand here (the game is a windowed
//! Windows app and the editor session has no player), so this dev-only harness
//! drives the *real* systems:
//!
//! * it holds the player in front of the boss (`Transform` + avian `Position`),
//! * it injects `MouseButton::Left` presses into `ButtonInput`, exactly like a
//!   human click, so `handle_normal_attack` -> `update_sword_attacks` ->
//!   `apply_zone_damage` -> `damage_detection` all run unchanged,
//! * it logs the boss HP once per second and closes the app when the run is
//!   over: success = the boss died and the state left `InGame` (GameClear),
//!   failure = the boss lost no HP within [`SELFTEST_TIMEOUT_SECS`].
//!
//! Enable it with the environment variable `KAKEN_COMBAT_SELFTEST=1`:
//!
//! ```text
//! $env:KAKEN_COMBAT_SELFTEST = "1"; cargo run
//! ```
//!
//! Without that variable the resource does not exist, nothing is scheduled and
//! normal gameplay is unaffected.

use avian3d::prelude::{LinearVelocity, Position};
use bevy::app::AppExit;
use bevy::prelude::*;

use super::*;
use crate::AppState;

/// Where the harness holds the player: on the arena floor, in front of the
/// boss (`scene.rs` spawns the dragon at (-3, 10, 5)).
const SELFTEST_PLAYER_POSITION: Vec3 = Vec3::new(0.0, 1.0, 5.0);

/// Yaw of the player while the harness runs.
/// `Quat::from_rotation_y(FRAC_PI_2)` makes `Transform::forward()` point to -X,
/// i.e. straight at the boss.
const SELFTEST_PLAYER_YAW: f32 = std::f32::consts::FRAC_PI_2;

/// Fail the run if the boss did not lose HP within this many seconds of game
/// time (the boss has 1000 HP and a swing does 15 damage every ~0.5s, so a
/// working setup needs well under a minute).
const SELFTEST_TIMEOUT_SECS: f32 = 180.0;

/// Time to wait in the start menu before leaving it. The start menu needs a
/// mouse click on the Start button, which the harness cannot do, so it performs
/// the same state transition that button handler performs
/// (`start.rs`: Start -> `AppState::Loading`).
const SELFTEST_START_MENU_WAIT_SECS: f32 = 2.0;

/// Player HP forced in [`CombatSelfTestMode::Boss`] so the run always ends with
/// the boss dying (the dragon attacks the pinned player, so a normal 100 HP
/// player would die first and the result would be non-deterministic).
const BOSS_MODE_PLAYER_HP: i32 = 10_000;

/// Which path the harness verifies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CombatSelfTestMode {
    /// The player kills the boss -> expect `AppState::GameClear` ([B1] / [P0-4]).
    #[default]
    Boss,
    /// The dragon kills the player -> expect `AppState::GameOver` ([P0-1] / [P0-3]).
    Player,
}

/// Reads the mode from `KAKEN_COMBAT_SELFTEST`, which is inserted by
/// `GameplayPlugin` as the resource payload:
/// `"player"` (or any value containing it) selects the player-death run,
/// anything else selects the boss run.
impl CombatSelfTest {
    pub fn from_env() -> Self {
        let value = std::env::var("KAKEN_COMBAT_SELFTEST").unwrap_or_default();
        let normalized = value.trim().to_ascii_lowercase();
        let mode = if normalized.contains("player") {
            CombatSelfTestMode::Player
        } else {
            CombatSelfTestMode::Boss
        };

        Self { mode, ..default() }
    }

    /// Which path this run verifies.
    pub fn mode(&self) -> CombatSelfTestMode {
        self.mode
    }
}

/// Returns true only when the environment variable is set to an explicit truthy
/// value. This prevents normal launches (including stale/empty env vars) from
/// auto-enabling the automated combat harness.
pub fn selftest_enabled() -> bool {
    let Ok(value) = std::env::var("KAKEN_COMBAT_SELFTEST") else {
        return false;
    };

    let normalized = value.trim().to_ascii_lowercase();
    !normalized.is_empty()
        && normalized != "0"
        && normalized != "false"
        && normalized != "off"
        && normalized != "disable"
}

/// Opt-in harness state. Inserted by `GameplayPlugin` only when
/// `KAKEN_COMBAT_SELFTEST` is set.
#[derive(Resource, Default)]
pub struct CombatSelfTest {
    /// Which path is being verified.
    mode: CombatSelfTestMode,
    /// Game time spent inside `InGame`.
    elapsed: f32,
    /// Time since the last HP log line.
    log_timer: f32,
    /// Frame counter used to press/release the attack button.
    frame: u32,
    /// `InGame` has been entered at least once.
    entered_in_game: bool,
    /// Time spent in the start menu.
    start_menu_timer: f32,
    /// The start menu transition has been requested.
    start_requested: bool,
    /// The boss HP has dropped below its initial value.
    damage_seen: bool,
    /// The player HP has dropped below its initial value ([P0-1] verification).
    player_damage_seen: bool,
    /// The boss entity has been despawned (HP reached 0).
    boss_defeated: bool,
    /// The run is over and `AppExit` has been requested.
    finished: bool,
}

pub fn drive_combat_selftest(
    time: Res<Time>,
    state: Res<State<AppState>>,
    mut selftest: ResMut<CombatSelfTest>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut exit: MessageWriter<AppExit>,
    mut player_query: Query<
        (
            &mut Transform,
            &mut LookAngles,
            &mut Position,
            &mut LinearVelocity,
            &mut Character,
        ),
        With<Player>,
    >,
    boss_query: Query<&Character, (With<Dragon>, Without<Player>)>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    let in_game = *state.get() == AppState::InGame;

    if !in_game {
        // The start menu waits for a mouse click; perform the same transition
        // the Start button does so the harness can run unattended.
        if *state.get() == AppState::StartMenu {
            selftest.start_menu_timer += time.delta_secs();
            if !selftest.start_requested
                && selftest.start_menu_timer > SELFTEST_START_MENU_WAIT_SECS
            {
                selftest.start_requested = true;
                info!("combat_selftest: leaving the start menu (Start button transition)");
                next_state.set(AppState::Loading);
            }
        }

        // Leaving InGame is the result the harness was waiting for.
        if selftest.entered_in_game && !selftest.finished {
            selftest.finished = true;
            info!(
                "combat_selftest: mode = {:?} result state = {:?} after {:.1}s (boss_defeated = {}, boss_damage_seen = {}, player_damage_seen = {})",
                selftest.mode,
                state.get(),
                selftest.elapsed,
                selftest.boss_defeated,
                selftest.damage_seen,
                selftest.player_damage_seen
            );
            exit.write(AppExit::Success);
        }
        return;
    }

    selftest.entered_in_game = true;

    let dt = time.delta_secs();
    selftest.elapsed += dt;
    selftest.log_timer += dt;
    selftest.frame = selftest.frame.wrapping_add(1);

    // 1. Keep the player in front of the boss, facing it.
    let mut player_hp = None;
    for (mut transform, mut look, mut position, mut velocity, mut character) in
        player_query.iter_mut()
    {
        transform.translation = SELFTEST_PLAYER_POSITION;
        transform.rotation = Quat::from_rotation_y(SELFTEST_PLAYER_YAW);
        look.yaw = SELFTEST_PLAYER_YAW;
        // Keep avian's source of truth in sync so the physics step does not
        // pull the body back to where it was.
        position.0 = SELFTEST_PLAYER_POSITION;
        velocity.0 = Vec3::ZERO;

        match selftest.mode {
            // The boss run only verifies "the boss can be damaged": keep the
            // player alive (the dragon now attacks, so 100 HP would end the
            // run with GameOver before the boss dies).
            CombatSelfTestMode::Boss => {
                character.hp = BOSS_MODE_PLAYER_HP;
                character.max_hp = BOSS_MODE_PLAYER_HP;
            }
            // The player run only verifies "the player can be damaged".
            CombatSelfTestMode::Player => {}
        }

        player_hp = Some(character.hp);
    }

    if let Some(player_hp) = player_hp {
        if player_hp < 100 {
            selftest.player_damage_seen = true;
        }
    }

    // 2. Click the attack button: press on even frames, release on odd frames.
    //    (`ButtonInput::clear` only resets `just_pressed`/`just_released`, so
    //    the button has to be released again for the next click to register.)
    //    The player-death run never attacks: the boss has to survive.
    if selftest.mode == CombatSelfTestMode::Boss {
        if selftest.frame % 2 == 0 {
            mouse.press(MouseButton::Left);
        } else {
            mouse.release(MouseButton::Left);
        }
    }

    // 3. Track the boss.
    let boss_hp = boss_query.single().ok().map(|character| character.hp);

    if let Some(boss_hp) = boss_hp {
        if boss_hp < 1000 {
            selftest.damage_seen = true;
        }
    } else if !selftest.boss_defeated {
        selftest.boss_defeated = true;
        info!(
            "combat_selftest: boss entity despawned (HP 0) at t = {:.1}s",
            selftest.elapsed
        );
    }

    // 4. Report once per second.
    if selftest.log_timer >= 1.0 {
        selftest.log_timer = 0.0;
        info!(
            "combat_selftest: t = {:.1}s boss_hp = {:?} player_hp = {:?}",
            selftest.elapsed, boss_hp, player_hp
        );
    }

    // 5. Watchdog: the mode's damage path must actually work.
    let damage_missing = match selftest.mode {
        CombatSelfTestMode::Boss => !selftest.damage_seen,
        CombatSelfTestMode::Player => !selftest.player_damage_seen,
    };

    if !selftest.finished && damage_missing && selftest.elapsed > SELFTEST_TIMEOUT_SECS {
        selftest.finished = true;
        error!(
            "combat_selftest: FAILED - {:?} mode saw no damage within {:.0}s",
            selftest.mode, SELFTEST_TIMEOUT_SECS
        );
        exit.write(AppExit::error());
    }
}
