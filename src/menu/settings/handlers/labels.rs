use super::super::components::*;
use super::super::persistence::{
    key_code_display_name, sanitize_color_strength, sanitize_fov_degrees,
};
use super::super::{DebugAmbientBrightness, GameSettings, KeyRebindState};
use super::key_for_action;
use bevy::prelude::*;

pub fn sync_generic_toggle_labels(
    settings: Res<GameSettings>,
    panel_visibility: Query<&Visibility, (With<SettingsPanel>, Changed<Visibility>)>,
    mut toggle_query: Query<(&SettingsToggleValueText, &mut Text)>,
    mut strength_query: Query<
        &mut Text,
        (
            With<ColorStrengthValueText>,
            Without<SettingsToggleValueText>,
        ),
    >,
) {
    if !settings.is_changed() && panel_visibility.is_empty() {
        return;
    }

    for (target, mut text) in &mut toggle_query {
        **text = target.0.label(&settings).to_string();
    }
    for mut text in &mut strength_query {
        **text = format!("{:.1}", sanitize_color_strength(settings.color_strength));
    }
}

pub fn sync_settings_ui_labels(
    settings: Res<GameSettings>,
    rebind_state: Res<KeyRebindState>,
    panel_visibility: Query<&Visibility, (With<SettingsPanel>, Changed<Visibility>)>,
    mut query: Query<(
        &mut Text,
        Option<&FpsToggleValueText>,
        Option<&CooldownDebugToggleValueText>,
        Option<&PlayerPositionToggleValueText>,
        Option<&IkDebugToggleValueText>,
        Option<&RayDebugToggleValueText>,
        Option<&TerrainColorsToggleValueText>,
        Option<&QualityValueText>,
        Option<&FullscreenToggleValueText>,
        Option<&FovValueText>,
        Option<&MouseSensValueText>,
        Option<&KeybindValueText>,
    )>,
) {
    // 設定パネルはメニューへ再入するたびに "..." のプレースホルダー
    // ラベルで再構築されるため、表示状態の変化でも同期する。
    if !settings.is_changed() && !rebind_state.is_changed() && panel_visibility.is_empty() {
        return;
    }

    let fps_label = if settings.show_fps {
        "オン"
    } else {
        "オフ"
    };
    let cooldown_debug_label = if settings.show_cooldown_debug {
        "オン"
    } else {
        "オフ"
    };
    let player_position_label = if settings.show_player_position {
        "オン"
    } else {
        "オフ"
    };
    let ik_debug_label = if settings.show_ik_debug {
        "オン"
    } else {
        "オフ"
    };
    let ray_debug_label = if settings.show_ray_debug {
        "オン"
    } else {
        "オフ"
    };
    let terrain_colors_label = if settings.show_terrain_colors {
        "オン"
    } else {
        "オフ"
    };
    let quality_label = settings.graphics_quality.display_label();
    let fullscreen_label = if settings.fullscreen {
        "オン"
    } else {
        "オフ"
    };
    let fov_label = format!("{:.0}", sanitize_fov_degrees(settings.fov_degrees));
    let mouse_label = settings.mouse_sensitivity_display_value().to_string();

    for (
        mut text,
        fps,
        cooldown_debug,
        player_position,
        ik_debug,
        ray_debug,
        terrain_colors,
        quality,
        fullscreen,
        fov,
        mouse,
        keybind,
    ) in &mut query
    {
        if fps.is_some() {
            **text = fps_label.to_string();
        } else if cooldown_debug.is_some() {
            **text = cooldown_debug_label.to_string();
        } else if player_position.is_some() {
            **text = player_position_label.to_string();
        } else if ik_debug.is_some() {
            **text = ik_debug_label.to_string();
        } else if ray_debug.is_some() {
            **text = ray_debug_label.to_string();
        } else if terrain_colors.is_some() {
            **text = terrain_colors_label.to_string();
        } else if quality.is_some() {
            **text = quality_label.to_string();
        } else if fullscreen.is_some() {
            **text = fullscreen_label.to_string();
        } else if fov.is_some() {
            **text = fov_label.clone();
        } else if mouse.is_some() {
            **text = mouse_label.clone();
        } else if let Some(action) = keybind {
            **text = if rebind_state.waiting == Some(action.0) {
                "キー入力待ち…".to_string()
            } else {
                key_code_display_name(key_for_action(&settings, action.0))
            };
        }
    }
}

/// Dev タブの Ambient Brightness 値ラベルを同期する。
/// sync_settings_ui_labels の Query タプル上限を超えないよう
/// 別システムに分離している。
pub fn sync_ambient_brightness_label(
    settings: Res<GameSettings>,
    debug_ambient: Res<DebugAmbientBrightness>,
    panel_visibility: Query<&Visibility, (With<SettingsPanel>, Changed<Visibility>)>,
    mut query: Query<&mut Text, With<AmbientBrightnessValueText>>,
) {
    if !settings.is_changed() && !debug_ambient.is_changed() && panel_visibility.is_empty() {
        return;
    }

    let label = match debug_ambient.0 {
        Some(value) => format!("{value:.0}"),
        None => format!(
            "自動 ({:.0})",
            settings.graphics_quality.ambient_brightness()
        ),
    };

    for mut text in &mut query {
        **text = label.clone();
    }
}

/// Dev タブの Collider Debug 値ラベルを同期する。
pub fn sync_collider_debug_label(
    settings: Res<GameSettings>,
    panel_visibility: Query<&Visibility, (With<SettingsPanel>, Changed<Visibility>)>,
    mut query: Query<&mut Text, With<ColliderDebugToggleValueText>>,
) {
    if !settings.is_changed() && panel_visibility.is_empty() {
        return;
    }

    let label = if settings.show_collider_debug {
        "オン"
    } else {
        "オフ"
    };

    for mut text in &mut query {
        **text = label.to_string();
    }
}

/// Dev タブのドラゴン炎方式ラベルを同期する。
pub fn sync_flame_method_label(
    settings: Res<GameSettings>,
    panel_visibility: Query<&Visibility, (With<SettingsPanel>, Changed<Visibility>)>,
    mut query: Query<&mut Text, With<FlameMethodValueText>>,
) {
    if !settings.is_changed() && panel_visibility.is_empty() {
        return;
    }

    let label = settings.dragon_flame_method.display_label();
    for mut text in &mut query {
        **text = label.to_string();
    }
}
