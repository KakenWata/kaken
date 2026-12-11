//! 設定画面のインタラクションハンドラ。
//!
//! 旧 `handlers.rs`（約1100行）を責務ごとに分割したモジュール群。
//! - `apply`: GameSettings をウィンドウ/FOV/画質/ポストプロセスへ適用
//! - `buttons`: タブ・トグル・ステッパー等のボタンハンドラ
//! - `sliders`: 音量スライダーのドラッグ/同期
//! - `keys`: キーコンフィグ・リセット・保存
//! - `labels`: 設定値ラベルの同期
//! - `scroll`: 設定タブのマウスホイールスクロール

mod apply;
mod buttons;
mod keys;
mod labels;
mod scroll;
mod sliders;

pub use apply::*;
pub use buttons::*;
pub use keys::*;
pub use labels::*;
pub use scroll::*;
pub use sliders::*;

use super::{GameSettings, KeyBindingAction};
use bevy::prelude::*;

fn key_for_action(settings: &GameSettings, action: KeyBindingAction) -> KeyCode {
    match action {
        KeyBindingAction::Forward => settings.key_bindings.forward,
        KeyBindingAction::Backward => settings.key_bindings.backward,
        KeyBindingAction::Left => settings.key_bindings.left,
        KeyBindingAction::Right => settings.key_bindings.right,
        KeyBindingAction::Jump => settings.key_bindings.jump,
        KeyBindingAction::Dash => settings.key_bindings.dash,
        KeyBindingAction::SkillPrimary => settings.key_bindings.skill_primary,
        KeyBindingAction::SkillSecondary => settings.key_bindings.skill_secondary,
    }
}

fn set_key_for_action(settings: &mut GameSettings, action: KeyBindingAction, key: KeyCode) {
    match action {
        KeyBindingAction::Forward => settings.key_bindings.forward = key,
        KeyBindingAction::Backward => settings.key_bindings.backward = key,
        KeyBindingAction::Left => settings.key_bindings.left = key,
        KeyBindingAction::Right => settings.key_bindings.right = key,
        KeyBindingAction::Jump => settings.key_bindings.jump = key,
        KeyBindingAction::Dash => settings.key_bindings.dash = key,
        KeyBindingAction::SkillPrimary => settings.key_bindings.skill_primary = key,
        KeyBindingAction::SkillSecondary => settings.key_bindings.skill_secondary = key,
    }
}
