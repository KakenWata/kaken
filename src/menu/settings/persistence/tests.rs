//! `persistence` モジュールのユニットテスト（旧 `persistence.rs` 末尾の `mod tests` を移動）。

use super::*;
use std::path::PathBuf;

#[test]
fn roundtrip_preserves_settings() {
    let settings = GameSettings {
        show_fps: true,
        show_cooldown_debug: true,
        show_player_position: true,
        show_terrain_colors: true,
        show_ik_debug: true,
        show_ray_debug: true,
        show_collider_debug: true,
        fov_degrees: 90.0,
        fullscreen: true,
        mouse_sensitivity: 0.004,
        master_volume: 0.5,
        bgm_volume: 0.25,
        sfx_volume: 0.75,
        sound_enabled: true,
        graphics_quality: GraphicsQuality::Medium,
        key_bindings: KeyBindings {
            forward: KeyCode::KeyT,
            backward: KeyCode::KeyG,
            left: KeyCode::KeyF,
            right: KeyCode::KeyH,
            jump: KeyCode::Space,
            dash: KeyCode::ShiftRight,
            skill_primary: KeyCode::KeyQ,
            skill_secondary: KeyCode::KeyE,
        },
        debug_move_log: true,
        debug_step_up_log: true,
        show_inspector: true,
        show_contact_debug: true,
        show_velocity_debug: true,
        show_fps_graph: true,
        show_perf_overlay: true,
        show_dragon_debug: true,
        show_datetime_debug: true,
        show_hp_numbers: false,
        bloom_enabled: false,
        ssao_enabled: true,
        color_strength: 1.5,
        ambient_volume: 0.6,
        vignette_enabled: true,
        chromatic_aberration_enabled: false,
        motion_blur_enabled: false,
        depth_of_field_enabled: false,
        fx_hitstop_enabled: false,
        fx_screen_shake_enabled: true,
        fx_hit_flash_enabled: false,
        fx_hit_particles_enabled: true,
        fx_parry_effect_enabled: false,
        fx_landing_enabled: true,
        fx_mesh_particles_enabled: false,
        bgm_pause_enabled: true,
    };

    let bytes = serialize_settings(&settings);
    let loaded = deserialize_settings(&bytes).expect("valid settings blob");
    assert_eq!(loaded, settings);
}

#[test]
fn version_two_settings_use_default_player_position_visibility() {
    let settings = GameSettings {
        show_fps: true,
        show_cooldown_debug: true,
        ..GameSettings::default()
    };
    let mut bytes = serialize_settings(&settings);
    bytes[4..8].copy_from_slice(&2u32.to_le_bytes());
    bytes.remove(11);
    bytes.remove(10);

    let loaded = deserialize_settings(&bytes).expect("valid version 2 settings");
    assert!(loaded.show_fps);
    assert!(loaded.show_cooldown_debug);
    assert!(!loaded.show_player_position);
    assert!(!loaded.show_terrain_colors);
}

#[test]
fn version_three_settings_use_default_terrain_color_visibility() {
    let settings = GameSettings {
        show_player_position: true,
        show_terrain_colors: true,
        ..GameSettings::default()
    };
    let mut bytes = serialize_settings(&settings);
    bytes[4..8].copy_from_slice(&3u32.to_le_bytes());
    bytes.remove(11);

    let loaded = deserialize_settings(&bytes).expect("valid version 3 settings");
    assert!(loaded.show_player_position);
    assert!(!loaded.show_terrain_colors);
}

#[test]
fn version_four_settings_use_default_ik_debug_visibility() {
    let settings = GameSettings {
        show_terrain_colors: true,
        show_ik_debug: true,
        ..GameSettings::default()
    };
    let mut bytes = serialize_settings(&settings);
    bytes[4..8].copy_from_slice(&4u32.to_le_bytes());
    bytes.pop();

    let loaded = deserialize_settings(&bytes).expect("valid version 4 settings");
    assert!(loaded.show_terrain_colors);
    assert!(!loaded.show_ik_debug);
}

#[test]
fn corrupted_magic_returns_none() {
    let mut bytes = serialize_settings(&GameSettings::default());
    bytes[0] = b'X';
    assert!(deserialize_settings(&bytes).is_none());
}

#[test]
fn truncated_file_returns_none() {
    let bytes = serialize_settings(&GameSettings::default());
    assert!(deserialize_settings(&bytes[..8]).is_none());
}

#[test]
fn invalid_fov_is_clamped_on_load() {
    let mut settings = GameSettings::default();
    settings.fov_degrees = 999.0;
    let loaded = deserialize_settings(&serialize_settings(&settings)).unwrap();
    assert_eq!(loaded.fov_degrees, FOV_MAX);
}

#[test]
fn invalid_mouse_sensitivity_falls_back_to_default() {
    for value in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert_eq!(
            sanitize_mouse_sensitivity(value),
            DEFAULT_MOUSE_SENSITIVITY,
            "value={value}"
        );
    }
}

#[test]
fn zero_mouse_sensitivity_uses_default_at_runtime() {
    let settings = GameSettings {
        mouse_sensitivity: 0.0,
        ..GameSettings::default()
    };
    assert_eq!(
        settings.sanitized_mouse_sensitivity(),
        DEFAULT_MOUSE_SENSITIVITY
    );
}

#[test]
fn mouse_sensitivity_is_displayed_and_adjusted_in_integer_steps() {
    let mut settings = GameSettings::default();
    assert_eq!(settings.mouse_sensitivity_display_value(), 20);

    settings.mouse_sensitivity = adjust_mouse_sensitivity(settings.mouse_sensitivity, true);
    assert_eq!(settings.mouse_sensitivity_display_value(), 21);

    settings.mouse_sensitivity = adjust_mouse_sensitivity(settings.mouse_sensitivity, false);
    assert_eq!(settings.mouse_sensitivity_display_value(), 20);
}

#[test]
fn mouse_sensitivity_decrease_stops_at_one() {
    assert_eq!(
        adjust_mouse_sensitivity(MOUSE_SENSITIVITY_MIN, false),
        MOUSE_SENSITIVITY_MIN
    );
}

#[test]
fn invalid_key_name_falls_back_to_default_binding() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(MAGIC);
    write_u32(&mut bytes, FORMAT_VERSION);
    bytes.push(0);
    bytes.push(0);
    bytes.push(0);
    write_f32(&mut bytes, DEFAULT_FOV_DEGREES);
    bytes.push(0);
    write_f32(&mut bytes, DEFAULT_MOUSE_SENSITIVITY);
    write_f32(&mut bytes, 1.0);
    write_f32(&mut bytes, 1.0);
    write_f32(&mut bytes, 1.0);
    bytes.push(9);
    bytes.extend_from_slice(b"NotARealK");

    let loaded = deserialize_settings(&bytes).unwrap();
    assert_eq!(loaded.key_bindings.forward, KeyBindings::default().forward);
}

#[test]
fn load_from_missing_file_uses_defaults() {
    let path = PathBuf::from("definitely_missing_settings_file.dat");
    let loaded = load_settings_from_path(&path);
    assert_eq!(loaded, GameSettings::default());
}

#[test]
fn load_from_corrupted_file_on_disk_uses_defaults() {
    let path = std::env::temp_dir().join(format!(
        "kaken_settings_corrupt_test_{}.dat",
        std::process::id()
    ));
    std::fs::write(&path, b"corrupted data").expect("write temp settings");
    let loaded = load_settings_from_path(&path);
    assert_eq!(loaded, GameSettings::default());
    let _ = std::fs::remove_file(path);
}
