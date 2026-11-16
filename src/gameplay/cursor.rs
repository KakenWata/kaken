use crate::AppState;
use crate::gameplay::components::PauseMenuState;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions};

pub struct CursorPlugin;
impl Plugin for CursorPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::StartMenu), cursor_show)
            .add_systems(OnEnter(AppState::InGame), cursor_hide)
            .add_systems(OnExit(AppState::InGame), cursor_show)
            .add_systems(
                Update,
                update_cursor_visible.run_if(in_state(AppState::InGame)),
            );
    }
}

fn cursor_hide(mut cursor_options: Query<&mut CursorOptions>) {
    if let Ok(mut cursor_option) = cursor_options.single_mut() {
        set_gameplay_cursor_mode(&mut cursor_option, false);
    }
}

fn cursor_show(mut cursor_options: Query<&mut CursorOptions>) {
    if let Ok(mut cursor_option) = cursor_options.single_mut() {
        set_menu_cursor_mode(&mut cursor_option);
    }
}

fn update_cursor_visible(
    mut cursor_options: Query<&mut CursorOptions>,
    pause: Res<PauseMenuState>,
) {
    if let Ok(mut cursor_option) = cursor_options.single_mut() {
        set_gameplay_cursor_mode(&mut cursor_option, pause.open);
    }
}

fn set_gameplay_cursor_mode(cursor_options: &mut CursorOptions, pause_open: bool) {
    cursor_options.visible = pause_open;
    cursor_options.grab_mode = if pause_open {
        CursorGrabMode::None
    } else {
        CursorGrabMode::Locked
    };
}

fn set_menu_cursor_mode(cursor_options: &mut CursorOptions) {
    cursor_options.visible = true;
    cursor_options.grab_mode = CursorGrabMode::None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gameplay_cursor_stays_in_window_and_restores_menu_behavior() {
        let mut cursor_options = CursorOptions::default();

        set_gameplay_cursor_mode(&mut cursor_options, false);
        assert!(!cursor_options.visible);
        assert_eq!(cursor_options.grab_mode, CursorGrabMode::Locked);

        set_gameplay_cursor_mode(&mut cursor_options, true);
        assert!(cursor_options.visible);
        assert_eq!(cursor_options.grab_mode, CursorGrabMode::None);

        set_menu_cursor_mode(&mut cursor_options);
        assert!(cursor_options.visible);
        assert_eq!(cursor_options.grab_mode, CursorGrabMode::None);
    }
}
