use super::super::components::*;
use super::super::persistence::{is_rebindable_key, save_settings};
use super::super::{GameSettings, KeyRebindState};
use super::set_key_for_action;
use bevy::prelude::*;

pub fn keybind_buttons(
    mut rebind_state: ResMut<KeyRebindState>,
    mut buttons: Query<
        (&Interaction, &KeybindButton, &mut BackgroundColor),
        (Changed<Interaction>, With<Button>),
    >,
) {
    for (interaction, button, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                rebind_state.waiting = Some(button.0);
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
        }
    }
}

pub fn keybind_capture(
    mut settings: ResMut<GameSettings>,
    mut rebind_state: ResMut<KeyRebindState>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    let Some(action) = rebind_state.waiting else {
        return;
    };

    for key in keys.get_just_pressed() {
        if !is_rebindable_key(*key) {
            continue;
        }
        set_key_for_action(&mut settings, action, *key);
        rebind_state.waiting = None;
        return;
    }
}

pub fn settings_reset_button(
    mut settings: ResMut<GameSettings>,
    mut rebind_state: ResMut<KeyRebindState>,
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (
            Changed<Interaction>,
            With<SettingsResetButton>,
            With<Button>,
        ),
    >,
) {
    for (interaction, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                settings.reset_to_defaults();
                rebind_state.waiting = None;
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
        }
    }
}

pub fn settings_save_button(
    settings: Res<GameSettings>,
    mut visibility_queries: ParamSet<(
        Query<&mut Visibility, With<SettingsPanel>>,
        Query<&mut Visibility, With<SettingsReturnMenu>>,
    )>,
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<SettingsSaveButton>, With<Button>),
    >,
) {
    for (interaction, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => match save_settings(&settings) {
                Ok(()) => {
                    for mut visibility in &mut visibility_queries.p0() {
                        *visibility = Visibility::Hidden;
                    }
                    for mut visibility in &mut visibility_queries.p1() {
                        *visibility = Visibility::Visible;
                    }
                    *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
                }
                Err(error) => {
                    error!("Failed to save settings: {error}");
                    *color = BackgroundColor(Color::srgb(0.65, 0.15, 0.15));
                }
            },
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
        }
    }
}
