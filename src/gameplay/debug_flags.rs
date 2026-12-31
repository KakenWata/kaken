use bevy::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::menu::settings::GameSettings;

/// Dev タブのトグルと KAKEN_DEBUG_* 環境変数を合成した
/// デバッグログ有効フラグ。`First` で GameSettings から同期する。
static MOVE_LOG_ENABLED: AtomicBool = AtomicBool::new(false);
static STEP_UP_LOG_ENABLED: AtomicBool = AtomicBool::new(false);
static CONTACT_DEBUG_ENABLED: AtomicBool = AtomicBool::new(false);
static VELOCITY_DEBUG_ENABLED: AtomicBool = AtomicBool::new(false);
static FORCE_JUST_DODGE_ENABLED: AtomicBool = AtomicBool::new(false);

/// 記録済みデバッグ描画をクリアし、設定から有効フラグを同期する。
/// `First` で実行し、フレーム中の全システムからの記録を捕捉する。
pub fn prepare_debug_flags(settings: Res<GameSettings>) {
    MOVE_LOG_ENABLED.store(
        settings.debug_move_log || std::env::var_os("KAKEN_DEBUG_MOVE").is_some(),
        Ordering::Relaxed,
    );
    STEP_UP_LOG_ENABLED.store(
        settings.debug_step_up_log || std::env::var("KAKEN_DEBUG_STEP_UP").is_ok_and(|v| v == "1"),
        Ordering::Relaxed,
    );
    CONTACT_DEBUG_ENABLED.store(settings.show_contact_debug, Ordering::Relaxed);
    VELOCITY_DEBUG_ENABLED.store(settings.show_velocity_debug, Ordering::Relaxed);
    FORCE_JUST_DODGE_ENABLED.store(
        std::env::var_os("KAKEN_FORCE_JUST_DODGE").is_some(),
        Ordering::Relaxed,
    );
    crate::gameplay::physics_debug::clear_contact_hits();
}

pub fn move_log_enabled() -> bool {
    MOVE_LOG_ENABLED.load(Ordering::Relaxed)
}

pub fn step_up_log_enabled() -> bool {
    STEP_UP_LOG_ENABLED.load(Ordering::Relaxed)
}

pub fn contact_debug_enabled() -> bool {
    CONTACT_DEBUG_ENABLED.load(Ordering::Relaxed)
}

pub fn velocity_debug_enabled() -> bool {
    VELOCITY_DEBUG_ENABLED.load(Ordering::Relaxed)
}

/// `KAKEN_FORCE_JUST_DODGE` 環境変数。キャプチャ用に、実際に回避判定へ
/// 入った攻撃をタイミング窓に関係なく JUST 回避として扱う。
/// 窓判定自体はユニットテスト済みのため、視覚演出（ポップアップ・
/// スローモーション）の検証専用。本番プレイでは設定しないこと。
pub fn force_just_dodge_enabled() -> bool {
    FORCE_JUST_DODGE_ENABLED.load(Ordering::Relaxed)
}
