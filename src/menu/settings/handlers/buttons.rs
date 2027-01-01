use super::super::components::*;
use super::super::persistence::{
    adjust_mouse_sensitivity, sanitize_color_strength, sanitize_fov_degrees,
};
use super::super::{DebugAmbientBrightness, GameSettings, SettingsTab};
use bevy::prelude::*;

/// 左ナビゲーションの配色（panel/mod.rs と共有する意匠）。
const NAV_TEXT_IDLE: Color = Color::srgb(0.48, 0.52, 0.60);
const NAV_TEXT_SELECTED: Color = Color::srgb(0.96, 0.97, 1.0);
const NAV_BG_SELECTED: Color = Color::srgba(0.85, 0.90, 1.0, 0.07);

/// 設定画面左ナビの選択状態を `SettingsTab` リソースへ同期する。
/// 矢印インジケーターの表示/非表示・ラベル色・背景を更新する。
/// 値が変わる時だけ書き込むため毎フレーム呼んでも変更検知は立たない。
pub fn update_settings_nav_style(
    tab: Res<SettingsTab>,
    mut items: Query<
        (
            &Children,
            Option<&VideoTab>,
            Option<&AudioTab>,
            Option<&KeybindTab>,
            Option<&DeveloperTab>,
            Option<&CreditTab>,
            &mut BackgroundColor,
        ),
        With<Button>,
    >,
    mut arrows: Query<&mut Visibility, With<SettingsNavArrow>>,
    mut labels: Query<&mut TextColor, With<SettingsNavLabel>>,
) {
    for (children, video, audio, keybind, dev, credit, mut bg) in &mut items {
        let selected = (video.is_some() && *tab == SettingsTab::VideoSettings)
            || (audio.is_some() && *tab == SettingsTab::AudioSettings)
            || (keybind.is_some() && *tab == SettingsTab::Keybind)
            || (dev.is_some() && *tab == SettingsTab::Developer)
            || (credit.is_some() && *tab == SettingsTab::Credit);

        let desired_bg = if selected {
            NAV_BG_SELECTED
        } else {
            Color::NONE
        };
        if bg.0 != desired_bg {
            bg.0 = desired_bg;
        }

        for child in children.iter() {
            if let Ok(mut visibility) = arrows.get_mut(child) {
                let desired = if selected {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                if *visibility != desired {
                    *visibility = desired;
                }
            }
            if let Ok(mut color) = labels.get_mut(child) {
                let desired = if selected {
                    NAV_TEXT_SELECTED
                } else {
                    NAV_TEXT_IDLE
                };
                if color.0 != desired {
                    color.0 = desired;
                }
            }
        }
    }
}

pub fn settings_tab_buttons(
    mut tab: ResMut<SettingsTab>,
    mut query: Query<
        (
            &Interaction,
            Option<&VideoTab>,
            Option<&AudioTab>,
            Option<&KeybindTab>,
            Option<&DeveloperTab>,
            Option<&CreditTab>,
        ),
        (With<Button>, Changed<Interaction>),
    >,
) {
    for (interaction, video, audio, keybind, dev, credit) in &mut query {
        if *interaction != Interaction::Pressed {
            continue;
        }

        if video.is_some() {
            *tab = SettingsTab::VideoSettings;
        } else if audio.is_some() {
            *tab = SettingsTab::AudioSettings;
        } else if keybind.is_some() {
            *tab = SettingsTab::Keybind;
        } else if dev.is_some() {
            *tab = SettingsTab::Developer;
        } else if credit.is_some() {
            *tab = SettingsTab::Credit;
        }
    }
}

pub fn credit_readme_button(
    mut buttons: Query<&Interaction, (Changed<Interaction>, With<CreditReadmeButton>)>,
    mut panels: Query<&mut Visibility, With<ReadmePanel>>,
) {
    let mut pressed = false;
    for interaction in &mut buttons {
        if *interaction == Interaction::Pressed {
            pressed = true;
        }
    }
    if !pressed {
        return;
    }
    for mut visibility in &mut panels {
        *visibility = match *visibility {
            Visibility::Hidden => Visibility::Inherited,
            _ => Visibility::Hidden,
        };
    }
}

pub fn readme_close_button(
    mut buttons: Query<&Interaction, (Changed<Interaction>, With<ReadmeCloseButton>)>,
    mut panels: Query<&mut Visibility, With<ReadmePanel>>,
) {
    for interaction in &mut buttons {
        if *interaction == Interaction::Pressed {
            for mut visibility in &mut panels {
                *visibility = Visibility::Hidden;
            }
        }
    }
}

pub fn update_settings_content(
    tab: Res<SettingsTab>,
    mut content_query: Query<(&SettingsTabContent, &mut Visibility)>,
) {
    if !tab.is_changed() {
        return;
    }

    for (content_tab, mut visibility) in &mut content_query {
        *visibility = if content_tab.0 == *tab {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

pub fn fps_toggle_button(
    mut settings: ResMut<GameSettings>,
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<FpsToggleButton>),
    >,
) {
    for (interaction, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                settings.show_fps = !settings.show_fps;
                *color = BackgroundColor(Color::srgb(0.15, 0.42, 0.24));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgba(0.17, 0.19, 0.26, 0.9)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.10, 0.11, 0.15, 0.72)),
        }
    }
}

pub fn cooldown_debug_toggle_button(
    mut settings: ResMut<GameSettings>,
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<CooldownDebugToggleButton>),
    >,
) {
    for (interaction, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                settings.show_cooldown_debug = !settings.show_cooldown_debug;
                *color = BackgroundColor(Color::srgb(0.15, 0.42, 0.24));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgba(0.17, 0.19, 0.26, 0.9)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.10, 0.11, 0.15, 0.72)),
        }
    }
}

pub fn player_position_toggle_button(
    mut settings: ResMut<GameSettings>,
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<PlayerPositionToggleButton>),
    >,
) {
    for (interaction, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                settings.show_player_position = !settings.show_player_position;
                *color = BackgroundColor(Color::srgb(0.15, 0.42, 0.24));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgba(0.17, 0.19, 0.26, 0.9)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.10, 0.11, 0.15, 0.72)),
        }
    }
}

pub fn ik_debug_toggle_button(
    mut settings: ResMut<GameSettings>,
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<IkDebugToggleButton>),
    >,
) {
    for (interaction, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                settings.show_ik_debug = !settings.show_ik_debug;
                *color = BackgroundColor(Color::srgb(0.15, 0.42, 0.24));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgba(0.17, 0.19, 0.26, 0.9)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.10, 0.11, 0.15, 0.72)),
        }
    }
}

pub fn ray_debug_toggle_button(
    mut settings: ResMut<GameSettings>,
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<RayDebugToggleButton>),
    >,
) {
    for (interaction, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                settings.show_ray_debug = !settings.show_ray_debug;
                *color = BackgroundColor(Color::srgb(0.15, 0.42, 0.24));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgba(0.17, 0.19, 0.26, 0.9)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.10, 0.11, 0.15, 0.72)),
        }
    }
}

pub fn terrain_colors_toggle_button(
    mut settings: ResMut<GameSettings>,
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<TerrainColorsToggleButton>),
    >,
) {
    for (interaction, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                settings.show_terrain_colors = !settings.show_terrain_colors;
                *color = BackgroundColor(Color::srgb(0.15, 0.42, 0.24));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgba(0.17, 0.19, 0.26, 0.9)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.10, 0.11, 0.15, 0.72)),
        }
    }
}

pub fn collider_debug_toggle_button(
    mut settings: ResMut<GameSettings>,
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<ColliderDebugToggleButton>),
    >,
) {
    for (interaction, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                settings.show_collider_debug = !settings.show_collider_debug;
                *color = BackgroundColor(Color::srgb(0.15, 0.42, 0.24));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgba(0.17, 0.19, 0.26, 0.9)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.10, 0.11, 0.15, 0.72)),
        }
    }
}

/// 汎用トグルボタン。SettingsToggleTarget で指定された
/// GameSettings の bool フィールドを反転する。
pub fn settings_toggle_button(
    mut settings: ResMut<GameSettings>,
    mut buttons: Query<
        (&Interaction, &SettingsToggleButton, &mut BackgroundColor),
        (Changed<Interaction>, With<Button>),
    >,
) {
    for (interaction, button, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                button.0.toggle(&mut settings);
                *color = BackgroundColor(Color::srgb(0.15, 0.42, 0.24));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgba(0.17, 0.19, 0.26, 0.9)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.10, 0.11, 0.15, 0.72)),
        }
    }
}

/// Dev タブの Color Strength ステッパー。
/// 0.1 刻みで増減し、0.0〜2.0 にクランプする。
pub fn color_strength_stepper_buttons(
    mut settings: ResMut<GameSettings>,
    mut decrease: Query<
        &Interaction,
        (
            Changed<Interaction>,
            With<ColorStrengthDecreaseButton>,
            With<Button>,
        ),
    >,
    mut increase: Query<
        &Interaction,
        (
            Changed<Interaction>,
            With<ColorStrengthIncreaseButton>,
            With<Button>,
        ),
    >,
) {
    for interaction in &mut decrease {
        if *interaction == Interaction::Pressed {
            settings.color_strength = sanitize_color_strength(settings.color_strength - 0.1);
        }
    }
    for interaction in &mut increase {
        if *interaction == Interaction::Pressed {
            settings.color_strength = sanitize_color_strength(settings.color_strength + 0.1);
        }
    }
}

pub fn quality_cycle_button(
    mut settings: ResMut<GameSettings>,
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<QualityCycleButton>),
    >,
) {
    for (interaction, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                settings.graphics_quality = settings.graphics_quality.next();
                *color = BackgroundColor(Color::srgb(0.15, 0.42, 0.24));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgba(0.17, 0.19, 0.26, 0.9)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.10, 0.11, 0.15, 0.72)),
        }
    }
}

pub fn flame_method_cycle_button(
    mut settings: ResMut<GameSettings>,
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<FlameMethodCycleButton>),
    >,
) {
    for (interaction, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                settings.dragon_flame_method = settings.dragon_flame_method.next();
                *color = BackgroundColor(Color::srgb(0.15, 0.42, 0.24));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgba(0.17, 0.19, 0.26, 0.9)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.10, 0.11, 0.15, 0.72)),
        }
    }
}

pub fn fullscreen_toggle_button(
    mut settings: ResMut<GameSettings>,
    mut buttons: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<FullscreenToggleButton>),
    >,
) {
    for (interaction, mut color) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                settings.fullscreen = !settings.fullscreen;
                *color = BackgroundColor(Color::srgb(0.15, 0.42, 0.24));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgba(0.17, 0.19, 0.26, 0.9)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.10, 0.11, 0.15, 0.72)),
        }
    }
}

pub fn fov_stepper_buttons(
    mut settings: ResMut<GameSettings>,
    mut decrease: Query<
        &Interaction,
        (Changed<Interaction>, With<FovDecreaseButton>, With<Button>),
    >,
    mut increase: Query<
        &Interaction,
        (Changed<Interaction>, With<FovIncreaseButton>, With<Button>),
    >,
) {
    for interaction in &mut decrease {
        if *interaction == Interaction::Pressed {
            settings.fov_degrees = sanitize_fov_degrees(settings.fov_degrees - 5.0);
        }
    }
    for interaction in &mut increase {
        if *interaction == Interaction::Pressed {
            settings.fov_degrees = sanitize_fov_degrees(settings.fov_degrees + 5.0);
        }
    }
}

/// Dev タブの Ambient Brightness ステッパー。
/// 100 刻みで増減し、None(自動)の状態から触れた場合は
/// 現在の画質プリセットの値を起点にする。
pub fn ambient_brightness_stepper_buttons(
    settings: Res<GameSettings>,
    mut debug_ambient: ResMut<DebugAmbientBrightness>,
    mut decrease: Query<
        &Interaction,
        (
            Changed<Interaction>,
            With<AmbientBrightnessDecreaseButton>,
            With<Button>,
        ),
    >,
    mut increase: Query<
        &Interaction,
        (
            Changed<Interaction>,
            With<AmbientBrightnessIncreaseButton>,
            With<Button>,
        ),
    >,
) {
    let adjust = |debug_ambient: &mut DebugAmbientBrightness, delta: f32| {
        let base = debug_ambient
            .0
            .unwrap_or_else(|| settings.graphics_quality.ambient_brightness());
        debug_ambient.0 = Some((base + delta).clamp(0.0, 10_000.0));
    };
    for interaction in &mut decrease {
        if *interaction == Interaction::Pressed {
            adjust(&mut debug_ambient, -100.0);
        }
    }
    for interaction in &mut increase {
        if *interaction == Interaction::Pressed {
            adjust(&mut debug_ambient, 100.0);
        }
    }
}

pub fn mouse_sensitivity_stepper_buttons(
    mut settings: ResMut<GameSettings>,
    mut decrease: Query<
        &Interaction,
        (
            Changed<Interaction>,
            With<MouseSensDecreaseButton>,
            With<Button>,
        ),
    >,
    mut increase: Query<
        &Interaction,
        (
            Changed<Interaction>,
            With<MouseSensIncreaseButton>,
            With<Button>,
        ),
    >,
) {
    for interaction in &mut decrease {
        if *interaction == Interaction::Pressed {
            settings.mouse_sensitivity =
                adjust_mouse_sensitivity(settings.mouse_sensitivity, false);
        }
    }
    for interaction in &mut increase {
        if *interaction == Interaction::Pressed {
            settings.mouse_sensitivity = adjust_mouse_sensitivity(settings.mouse_sensitivity, true);
        }
    }
}
