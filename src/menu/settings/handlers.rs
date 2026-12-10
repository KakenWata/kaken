use super::panel::{SLIDER_THUMB_SIZE, SLIDER_TRAVEL};
use super::{
    DebugAmbientBrightness, GameSettings, KeyBindingAction, KeyRebindState, SettingsTab,
    components::*,
    persistence::{
        adjust_mouse_sensitivity, is_rebindable_key, key_code_display_name, sanitize_color_strength,
        sanitize_fov_degrees, sanitize_volume, save_settings,
    },
};
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap};
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use bevy::ui_widgets::{SliderThumb, SliderValue};
use bevy::window::{PrimaryWindow, WindowMode};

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

fn volume_percent(value: f32) -> String {
    format!("{}%", (sanitize_volume(value) * 100.0).round() as i32)
}

pub fn apply_initial_window_mode(
    settings: Res<GameSettings>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if let Ok(mut window) = windows.single_mut() {
        window.mode = if settings.fullscreen {
            WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
        } else {
            WindowMode::Windowed
        };
    }
}

pub fn apply_window_mode(
    settings: Res<GameSettings>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if !settings.is_changed() {
        return;
    }
    if let Ok(mut window) = windows.single_mut() {
        let desired = if settings.fullscreen {
            WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
        } else {
            WindowMode::Windowed
        };
        if window.mode != desired {
            window.mode = desired;
        }
    }
}

pub fn apply_camera_fov(
    settings: Res<GameSettings>,
    mut cameras: Query<&mut Projection, With<crate::gameplay::ThirdPersonCamera>>,
) {
    let fov = settings.sanitized_fov_radians();
    for mut projection in &mut cameras {
        if let Projection::Perspective(perspective) = &mut *projection {
            perspective.fov = fov;
        }
    }
}

/// 画質プリセットをレンダーリソースとエンティティごとの
/// コンポーネントへ適用する。すべての書き込みは等値チェックで
/// ガードし、すでに一致しているエンティティをdirtyにしない
/// （dirtyになると抽出処理が再実行される）。
pub fn apply_graphics_quality(
    settings: Res<GameSettings>,
    mut shadow_map: ResMut<DirectionalLightShadowMap>,
    mut cascades: Query<&mut CascadeShadowConfig>,
    mut lights: Query<&mut DirectionalLight>,
    mut cameras: Query<&mut Msaa>,
    mut ambient_light: ResMut<GlobalAmbientLight>,
    debug_ambient: Res<DebugAmbientBrightness>,
) {
    let quality = settings.graphics_quality;

    let shadow_map_size = quality.shadow_map_size();
    if shadow_map.size != shadow_map_size {
        shadow_map.size = shadow_map_size;
    }

    let cascade_count = quality.cascade_count();
    for mut config in &mut cascades {
        if config.bounds.len() == cascade_count {
            continue;
        }
        // CascadeShadowConfig は計算済みのboundsを保持するため、
        // 既存の距離とオーバーラップを保ったままビルダーで再構築する。
        // 先頭カスケード遠端は1カスケード(=Low)を経由するとboundsから
        // 復元できないため、画質側の既定値を使う。
        let Some(&max_distance) = config.bounds.last() else {
            continue;
        };
        let minimum_distance = config.minimum_distance;
        let overlap_proportion = config.overlap_proportion;
        *config = CascadeShadowConfigBuilder {
            num_cascades: cascade_count,
            minimum_distance,
            maximum_distance: max_distance,
            first_cascade_far_bound: quality.first_cascade_far_bound(),
            overlap_proportion,
        }
        .build();
    }

    let shadows_enabled = quality.shadows_enabled();
    for mut light in &mut lights {
        if light.shadow_maps_enabled != shadows_enabled {
            light.shadow_maps_enabled = shadows_enabled;
        }
    }

    let msaa = if settings.ssao_enabled {
        // SSAO は Msaa::Off が必須（Msaa 有効時はパスがエラーでスキップされる）。
        Msaa::Off
    } else {
        quality.msaa()
    };
    for mut camera_msaa in &mut cameras {
        if *camera_msaa != msaa {
            *camera_msaa = msaa;
        }
    }

    // シャドウが有効な画質では影の中が暗くなりすぎるため、
    // 画質に応じてアンビエント光を強める。
    // Dev タブのデバッグ上書きがあればそちらを優先する。
    let ambient_brightness = debug_ambient
        .0
        .unwrap_or_else(|| quality.ambient_brightness());
    if ambient_light.brightness != ambient_brightness {
        ambient_light.brightness = ambient_brightness;
    }
}

/// Bloom/SSAO を使う HDR カメラと LDR カメラが同じウィンドウを
/// 共有すると 3D 出力が真っ黒になる Bevy の既知問題への対策
/// (bevyengine/bevy#22000)。全カメラに Hdr を保証する。
pub fn ensure_hdr_on_all_cameras(
    mut commands: Commands,
    cameras: Query<Entity, (With<Camera>, Without<bevy::camera::Hdr>)>,
) {
    for entity in &cameras {
        commands.entity(entity).insert(bevy::camera::Hdr);
    }
}

/// Bloom / SSAO / 色の濃さを TPS カメラへ適用する。
/// コンポーネントの付け外しは Commands 経由で行い、
/// 既存コンポーネントの値更新は等値チェックでガードする。
pub fn apply_post_process_settings(
    settings: Res<GameSettings>,
    mut commands: Commands,
    mut cameras: Query<
        (
            Entity,
            Option<&mut bevy::post_process::bloom::Bloom>,
            Option<&mut bevy::pbr::ScreenSpaceAmbientOcclusion>,
            Option<&mut bevy::render::view::ColorGrading>,
            Option<&mut bevy::post_process::effect_stack::Vignette>,
            Option<&mut bevy::post_process::effect_stack::ChromaticAberration>,
            Option<&mut bevy::post_process::motion_blur::MotionBlur>,
            Option<&mut bevy::post_process::dof::DepthOfField>,
        ),
        With<crate::gameplay::camera::TpsCamera>,
    >,
) {
    let color_strength = sanitize_color_strength(settings.color_strength);
    for (entity, bloom, ssao, grading, vignette, chromatic, motion_blur, dof) in &mut cameras {
        match (settings.bloom_enabled, bloom) {
            (true, None) => {
                // Hdr は #[require] で自動追加されるはずだが、
                // コマンド経由の挿入で漏れると抽出クエリ(With<Hdr>)が
                // スキップされて画面が真っ黒になるため明示的に付ける。
                commands.entity(entity).insert((
                    bevy::camera::Hdr,
                    bevy::post_process::bloom::Bloom::NATURAL,
                ));
            }
            (false, Some(_)) => {
                commands.entity(entity).remove::<bevy::post_process::bloom::Bloom>();
            }
            _ => {}
        }
        match (settings.ssao_enabled, ssao) {
            (true, None) => {
                commands
                    .entity(entity)
                    .insert(bevy::pbr::ScreenSpaceAmbientOcclusion::default());
            }
            (false, Some(_)) => {
                commands
                    .entity(entity)
                    .remove::<bevy::pbr::ScreenSpaceAmbientOcclusion>();
            }
            _ => {}
        }
        match grading {
            Some(mut grading) => {
                if grading.global.post_saturation != color_strength {
                    grading.global.post_saturation = color_strength;
                }
            }
            None => {
                commands.entity(entity).insert(bevy::render::view::ColorGrading {
                    global: bevy::render::view::ColorGradingGlobal {
                        post_saturation: color_strength,
                        ..default()
                    },
                    ..default()
                });
            }
        }
        match (settings.vignette_enabled, vignette) {
            (true, None) => {
                commands.entity(entity).insert(bevy::post_process::effect_stack::Vignette {
                    intensity: 0.35,
                    radius: 0.75,
                    smoothness: 0.6,
                    ..default()
                });
            }
            (false, Some(_)) => {
                commands
                    .entity(entity)
                    .remove::<bevy::post_process::effect_stack::Vignette>();
            }
            _ => {}
        }
        match (settings.chromatic_aberration_enabled, chromatic) {
            (true, None) => {
                commands.entity(entity).insert(
                    bevy::post_process::effect_stack::ChromaticAberration {
                        intensity: 0.012,
                        max_samples: 4,
                        ..default()
                    },
                );
            }
            (false, Some(_)) => {
                commands.entity(entity).remove::<bevy::post_process::effect_stack::ChromaticAberration>();
            }
            _ => {}
        }
        match (settings.motion_blur_enabled, motion_blur) {
            (true, None) => {
                commands.entity(entity).insert(bevy::post_process::motion_blur::MotionBlur {
                    shutter_angle: 0.5,
                    samples: 1,
                });
            }
            (false, Some(_)) => {
                commands
                    .entity(entity)
                    .remove::<bevy::post_process::motion_blur::MotionBlur>();
            }
            _ => {}
        }
        match (settings.depth_of_field_enabled, dof) {
            (true, None) => {
                commands.entity(entity).insert(bevy::post_process::dof::DepthOfField {
                    mode: bevy::post_process::dof::DepthOfFieldMode::Gaussian,
                    focal_distance: 7.0,
                    aperture_f_stops: 2.8,
                    ..default()
                });
            }
            (false, Some(_)) => {
                commands
                    .entity(entity)
                    .remove::<bevy::post_process::dof::DepthOfField>();
            }
            _ => {}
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
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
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
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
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
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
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
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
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
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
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
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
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
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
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
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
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
            settings.color_strength =
                sanitize_color_strength(settings.color_strength - 0.1);
        }
    }
    for interaction in &mut increase {
        if *interaction == Interaction::Pressed {
            settings.color_strength =
                sanitize_color_strength(settings.color_strength + 0.1);
        }
    }
}

/// 汎用トグルと Color Strength の値ラベルを同期する。
/// sync_settings_ui_labels の Query タプル上限を超えないよう
/// 別システムに分離している。
pub fn sync_generic_toggle_labels(
    settings: Res<GameSettings>,
    panel_visibility: Query<&Visibility, (With<SettingsPanel>, Changed<Visibility>)>,
    mut toggle_query: Query<(&SettingsToggleValueText, &mut Text)>,
    mut strength_query: Query<&mut Text, (With<ColorStrengthValueText>, Without<SettingsToggleValueText>)>,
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
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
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
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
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

fn volume_slider_target_value(settings: &GameSettings, target: VolumeSliderTarget) -> f32 {
    match target {
        VolumeSliderTarget::Master => settings.master_volume,
        VolumeSliderTarget::Bgm => settings.bgm_volume,
        VolumeSliderTarget::Sfx => settings.sfx_volume,
        VolumeSliderTarget::Ambience => settings.ambient_volume,
    }
}

fn set_volume_slider_target_value(
    settings: &mut GameSettings,
    target: VolumeSliderTarget,
    value: f32,
) {
    let value = sanitize_volume(value);
    match target {
        VolumeSliderTarget::Master => settings.master_volume = value,
        VolumeSliderTarget::Bgm => settings.bgm_volume = value,
        VolumeSliderTarget::Sfx => settings.sfx_volume = value,
        VolumeSliderTarget::Ambience => settings.ambient_volume = value,
    }
}

/// スライダーのドラッグ/トラッククリックで変化した SliderValue を
/// GameSettings へ書き戻し、つまみとフィルの見た目を更新する。
/// GameSettings→スライダー方向は sync_volume_sliders が担当し、
/// 値が同じ場合は書き戻さないため変更検知ループにはならない。
pub fn volume_slider_interaction(
    mut settings: ResMut<GameSettings>,
    sliders: Query<(&VolumeSlider, &SliderValue, &Children), Changed<SliderValue>>,
    mut parts: Query<(&mut Node, Has<VolumeSliderFill>, Has<SliderThumb>)>,
    mut texts: Query<(&VolumeSliderValueText, &mut Text)>,
) {
    for (slider, value, children) in &sliders {
        let target = slider.0;
        let value = sanitize_volume(value.0);
        if (volume_slider_target_value(&settings, target) - value).abs() > f32::EPSILON {
            set_volume_slider_target_value(&mut settings, target, value);
        }

        // フィルはつまみ中心まで、つまみはトラック左端基準でトラベル位置。
        let fill_width = value * SLIDER_TRAVEL + SLIDER_THUMB_SIZE * 0.5;
        let thumb_left = value * SLIDER_TRAVEL;
        for child in children.iter() {
            if let Ok((mut node, is_fill, is_thumb)) = parts.get_mut(child) {
                if is_fill {
                    node.width = Val::Px(fill_width);
                } else if is_thumb {
                    node.left = Val::Px(thumb_left);
                }
            }
        }
    }

    // 値テキストはスライダー変化時にまとめて更新する。
    for (marker, mut text) in &mut texts {
        **text = volume_percent(volume_slider_target_value(&settings, marker.0));
    }
}

/// GameSettings が外部要因(ron ホットリロード・Inspector・リセット・
/// パネル再表示)で変わったとき、スライダーの値と表示テキストへ反映する。
/// SliderValue は immutable コンポーネントなので Commands で置き換える。
pub fn sync_volume_sliders(
    settings: Res<GameSettings>,
    panel_visibility: Query<&Visibility, (With<SettingsPanel>, Changed<Visibility>)>,
    added_sliders: Query<(), Added<VolumeSlider>>,
    sliders: Query<(Entity, &VolumeSlider, &SliderValue)>,
    mut texts: Query<(&VolumeSliderValueText, &mut Text)>,
    mut commands: Commands,
) {
    if !settings.is_changed() && panel_visibility.is_empty() && added_sliders.is_empty() {
        return;
    }

    for (entity, slider, value) in &sliders {
        let target_value = sanitize_volume(volume_slider_target_value(&settings, slider.0));
        if (value.0 - target_value).abs() > f32::EPSILON {
            commands.entity(entity).insert(SliderValue(target_value));
        }
    }
    for (marker, mut text) in &mut texts {
        **text = volume_percent(volume_slider_target_value(&settings, marker.0));
    }
}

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

    let fps_label = if settings.show_fps { "On" } else { "Off" };
    let cooldown_debug_label = if settings.show_cooldown_debug {
        "On"
    } else {
        "Off"
    };
    let player_position_label = if settings.show_player_position {
        "On"
    } else {
        "Off"
    };
    let ik_debug_label = if settings.show_ik_debug { "On" } else { "Off" };
    let ray_debug_label = if settings.show_ray_debug {
        "On"
    } else {
        "Off"
    };
    let terrain_colors_label = if settings.show_terrain_colors {
        "On"
    } else {
        "Off"
    };
    let quality_label = settings.graphics_quality.label();
    let fullscreen_label = if settings.fullscreen { "On" } else { "Off" };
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
                "Press key...".to_string()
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
            "Auto ({:.0})",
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
        "On"
    } else {
        "Off"
    };

    for mut text in &mut query {
        **text = label.to_string();
    }
}

/// 設定タブのコンテンツをマウスホイールでスクロールする。
/// ScrollPosition のクランプは bevy_ui のレイアウト側で行われる。
pub fn scroll_developer_tab(
    mut wheel_events: MessageReader<MouseWheel>,
    mut areas: Query<(&RelativeCursorPosition, &mut ScrollPosition), With<SettingsScrollArea>>,
) {
    let mut delta = 0.0f32;
    for event in wheel_events.read() {
        let scale = match event.unit {
            MouseScrollUnit::Line => 40.0,
            MouseScrollUnit::Pixel => 1.0,
        };
        delta += event.y * scale;
    }
    if delta == 0.0 {
        return;
    }

    for (cursor, mut scroll) in &mut areas {
        if cursor.cursor_over() {
            scroll.0.y -= delta;
        }
    }
}
