use crate::AppState;
use crate::gameplay::components::PauseMenuState;
use bevy::prelude::*;
use bevy::window::CursorOptions;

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
        cursor_option.visible = false;
    }
}

fn cursor_show(mut cursor_options: Query<&mut CursorOptions>) {
    if let Ok(mut cursor_option) = cursor_options.single_mut() {
        cursor_option.visible = true;
    }
}

fn update_cursor_visible(
    mut cursor_options: Query<&mut CursorOptions>,
    pause: Res<PauseMenuState>,
) {
    if let Ok(mut cursor_option) = cursor_options.single_mut() {
        cursor_option.visible = pause.open;
    }
}
