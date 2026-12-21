//! 自動戦闘検証ハーネス（memo2.txt の [C8]）。
//!
//! 「攻撃入力 -> 剣スポーン -> 攻撃ゾーン -> HP減少 ->
//! AppState遷移」という戦闘経路は、ここでは手動で確認できない
//! （ゲームはウィンドウ付きWindowsアプリで、エディタセッションには
//! プレイヤーがいない）ため、この開発者専用ハーネスが
//! *実際の* システムを駆動する：
//!
//! * プレイヤーをボスの前に固定する（`Transform` + avian `Position`）、
//! * `MouseButton::Left` の押下を `ButtonInput` に注入し、人間の
//!   クリックとまったく同じように `handle_normal_attack` ->
//!   `update_sword_attacks` -> `apply_zone_damage` -> `damage_detection`
//!   がすべて無変更で動く、
//! * ボスHPを1秒ごとにログ出力し、ラン終了時にアプリを閉じる：
//!   成功 = ボスが死亡しステートが `InGame` を離れた（GameClear）、
//!   失敗 = [`SELFTEST_TIMEOUT_SECS`] 以内にボスがHPを失わなかった。
//!
//! 環境変数 `KAKEN_COMBAT_SELFTEST=1` で有効化：
//!
//! ```text
//! $env:KAKEN_COMBAT_SELFTEST = "1"; cargo run
//! ```
//!
//! その変数がなければリソースは存在せず、何もスケジュールされず、
//! 通常のゲームプレイに影響しない。

use avian3d::prelude::{LinearVelocity, Position};
use bevy::app::AppExit;
use bevy::prelude::*;

use super::*;
use crate::AppState;

/// ハーネスがプレイヤーを固定する場所：アリーナの床、ボスの前
/// （`scene.rs` はドラゴンを (-3, 10, 5) にスポーンする）。
const SELFTEST_PLAYER_POSITION: Vec3 = Vec3::new(0.0, 1.0, 5.0);

/// ハーネス実行中のプレイヤーのヨー角。
/// `Quat::from_rotation_y(FRAC_PI_2)` で `Transform::forward()` が
/// -X を向き、つまりボスの真正面を向く。
const SELFTEST_PLAYER_YAW: f32 = std::f32::consts::FRAC_PI_2;

/// このゲーム時間内にボスがHPを失わなければランを失敗とする
/// （ボスはHP1000で、振り1回あたり約0.5秒ごとに15ダメージなので、
/// 正常なら1分もかからない）。
const SELFTEST_TIMEOUT_SECS: f32 = 180.0;

/// スタートメニューを離れるまでの待機時間。スタートメニューは
/// Startボタンへのマウスクリックを必要とし、ハーネスにはそれが
/// できないため、ボタンハンドラと同じステート遷移を実行する
/// （`start.rs`：Start -> `AppState::Loading`）。
const SELFTEST_START_MENU_WAIT_SECS: f32 = 2.0;

/// [`CombatSelfTestMode::Boss`] で強制するプレイヤーHP。
/// ランが必ずボスの死亡で終わるようにするため
/// （ドラゴンは固定されたプレイヤーを攻撃するため、通常の100HPだと
/// 先にプレイヤーが死に、結果が非決定的になる）。
const BOSS_MODE_PLAYER_HP: i32 = 10_000;

/// ハーネスが検証する経路。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CombatSelfTestMode {
    /// プレイヤーがボスを倒す -> `AppState::GameClear` を期待（[B1] / [P0-4]）。
    #[default]
    Boss,
    /// ドラゴンがプレイヤーを倒す -> `AppState::GameOver` を期待（[P0-1] / [P0-3]）。
    Player,
}

/// `GameplayPlugin` がリソースのペイロードとして挿入する
/// `KAKEN_COMBAT_SELFTEST` からモードを読む：
/// `"player"`（またはそれを含む値）はプレイヤー死亡ランを選び、
/// それ以外はボスランを選ぶ。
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

    /// このランが検証する経路。
    pub fn mode(&self) -> CombatSelfTestMode {
        self.mode
    }
}

/// 環境変数 `KAKEN_DRAGON_TEST` が設定されている時だけtrueを返す。
/// 「プレイヤーが実際に遊べる」ドラゴン戦テストモードのスイッチ。
/// 自動戦闘ハーネス（`KAKEN_COMBAT_SELFTEST`）と違い、
/// プレイヤー操作も攻撃入力の自動化も行わない。
pub fn dragon_test_enabled() -> bool {
    // ドラゴン行動キャプチャ（dragon_capture.rs）とパリィキャプチャ
    // （parry_capture.rs）もドラゴン戦テストのアリーナを必要とするため、
    // 対応する環境変数でも有効化する。
    if std::env::var_os("KAKEN_DRAGON_CAPTURE").is_some()
        || std::env::var_os("KAKEN_PARRY_CAPTURE").is_some()
    {
        return true;
    }
    let Ok(value) = std::env::var("KAKEN_DRAGON_TEST") else {
        return false;
    };

    let normalized = value.trim().to_ascii_lowercase();
    !normalized.is_empty()
        && normalized != "0"
        && normalized != "false"
        && normalized != "off"
        && normalized != "disable"
}

/// ドラゴン戦テストモードの状態。
/// `KAKEN_DRAGON_TEST` が設定されている時だけ `GameplayPlugin` が挿入する。
#[derive(Resource, Default)]
pub struct DragonArenaTest {
    /// プレイヤーをアリーナへ移動済みか。
    pub(crate) player_placed: bool,
    /// 専用アリーナ（当たり判定付きの床＋壁）を生成済みか。
    pub(crate) arena_spawned: bool,
}

/// 環境変数が明示的な真値に設定されている時だけtrueを返す。
/// 通常起動（古い/空の環境変数を含む）で自動戦闘ハーネスが
/// 有効にならないようにする。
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

/// オプトインのハーネス状態。
/// `KAKEN_COMBAT_SELFTEST` が設定されている時だけ
/// `GameplayPlugin` が挿入する。
#[derive(Resource, Default)]
pub struct CombatSelfTest {
    /// 検証中の経路。
    mode: CombatSelfTestMode,
    /// `InGame` 内でのゲーム時間。
    elapsed: f32,
    /// 前回のHPログ行からの経過時間。
    log_timer: f32,
    /// 攻撃ボタンの押下/解放に使うフレームカウンタ。
    frame: u32,
    /// `InGame` に少なくとも1回入った。
    entered_in_game: bool,
    /// スタートメニューでの経過時間。
    start_menu_timer: f32,
    /// スタートメニューの遷移が要求済み。
    start_requested: bool,
    /// ボスHPが初期値を下回った。
    damage_seen: bool,
    /// プレイヤーHPが初期値を下回った（[P0-1] 検証）。
    player_damage_seen: bool,
    /// ボスエンティティがデスポーンされた（HPが0に到達）。
    boss_defeated: bool,
    /// ランが終了し `AppExit` が要求済み。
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
        // スタートメニューはマウスクリックを待つ；ハーネスが
        // 無人で動けるよう、Startボタンと同じ遷移を実行する。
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

        // InGame を離れることがハーネスの待っていた結果。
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

    // 1. プレイヤーをボスの前に、ボスの方を向かせて固定する。
    let mut player_hp = None;
    for (mut transform, mut look, mut position, mut velocity, mut character) in
        player_query.iter_mut()
    {
        transform.translation = SELFTEST_PLAYER_POSITION;
        transform.rotation = Quat::from_rotation_y(SELFTEST_PLAYER_YAW);
        look.yaw = SELFTEST_PLAYER_YAW;
        // 物理ステップが体を元の位置へ引き戻さないよう、
        // avian側の正と同期させる。
        position.0 = SELFTEST_PLAYER_POSITION;
        velocity.0 = Vec3::ZERO;

        match selftest.mode {
            // ボスランは「ボスがダメージを受けられる」ことだけを検証する：
            // プレイヤーを生かしておく（ドラゴンは攻撃するため、
            // 100HPだとボスが死ぬ前にGameOverでランが終わる）。
            CombatSelfTestMode::Boss => {
                character.hp = BOSS_MODE_PLAYER_HP;
                character.max_hp = BOSS_MODE_PLAYER_HP;
            }
            // プレイヤーランは「プレイヤーがダメージを受けられる」ことだけを検証する。
            CombatSelfTestMode::Player => {}
        }

        player_hp = Some(character.hp);
    }

    if let Some(player_hp) = player_hp {
        if player_hp < 100 {
            selftest.player_damage_seen = true;
        }
    }

    // 2. 攻撃ボタンをクリック：偶数フレームで押し、奇数フレームで離す。
    //    （`ButtonInput::clear` は `just_pressed`/`just_released` だけを
    //    リセットするため、次のクリックが認識されるには
    //    ボタンを再度離す必要がある。）
    //    プレイヤー死亡ランは攻撃しない：ボスが生き残る必要がある。
    if selftest.mode == CombatSelfTestMode::Boss {
        if selftest.frame % 2 == 0 {
            mouse.press(MouseButton::Left);
        } else {
            mouse.release(MouseButton::Left);
        }
    }

    // 3. ボスを追跡する。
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

    // 4. 1秒ごとに報告する。
    if selftest.log_timer >= 1.0 {
        selftest.log_timer = 0.0;
        info!(
            "combat_selftest: t = {:.1}s boss_hp = {:?} player_hp = {:?}",
            selftest.elapsed, boss_hp, player_hp
        );
    }

    // 5. ウォッチドッグ：モードのダメージ経路が実際に機能している必要がある。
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
