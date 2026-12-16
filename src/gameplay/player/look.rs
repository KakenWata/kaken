use super::super::*;
use bevy::input::mouse::MouseMotion;

use crate::gameplay::PauseMenuState;
use crate::gameplay::constants::{PITCH_MIN, PITCH_MAX};
use crate::menu::settings::GameSettings;

pub(in crate::gameplay) fn player_look(
    mut mouse_motion_events: MessageReader<MouseMotion>,
    pause_menu: Res<PauseMenuState>,
    capture_lock: Res<crate::gameplay::CaptureInputLock>,
    settings: Res<GameSettings>,
    mut player_query: Query<&mut LookAngles, With<LocalPlayer>>,
) {
    if pause_menu.open || capture_lock.is_locked() {
        return;
    }

    let mut delta = Vec2::ZERO;
    for event in mouse_motion_events.read() {
        delta += event.delta;
    }

    if delta == Vec2::ZERO {
        return;
    }

    if let Ok(mut look) = player_query.single_mut() {
        apply_player_look(delta, &mut look, settings.sanitized_mouse_sensitivity());
    }
}

pub fn apply_player_look(delta: Vec2, look: &mut LookAngles, mouse_sensitivity: f32) {
    look.yaw -= delta.x * mouse_sensitivity;

    look.pitch = (look.pitch - delta.y * mouse_sensitivity).clamp(PITCH_MIN, PITCH_MAX);
}
