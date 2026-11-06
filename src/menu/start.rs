use super::settings::{
    SettingsBackButton, SettingsPanel, SettingsReturnMenu, cooldown_debug_toggle_button,
    create_settings_panel, fov_stepper_buttons, fps_toggle_button, fullscreen_toggle_button,
    ik_debug_toggle_button, keybind_buttons, keybind_capture, mouse_sensitivity_stepper_buttons,
    player_position_toggle_button, settings_reset_button, settings_save_button,
    settings_tab_buttons, sync_settings_ui_labels, terrain_colors_toggle_button,
    update_settings_content, volume_stepper_buttons,
};
use crate::{AppState, UiFont};
use bevy::app::AppExit;
use bevy::prelude::*;

const CLOCK_GLB: &str = "3d/clock.glb";
const MENU_TEXT_GLB: &str = "3d/selectText.glb";
const MENU_ITEM_COUNT: usize = 3;
const CLOCK_NUMBER_NODE_PREFIX: &str = "number";
// Both GLBs face +X; this yaw turns their faces toward the +Z camera.
const CLOCK_FACE_YAW_RADIANS: f32 = -std::f32::consts::FRAC_PI_2;
const CLOCK_POSITION: Vec3 = Vec3::new(-4.4, -3.0, 0.0);
const CLOCK_SCALE: f32 = 3.0;
const HAND_ROTATION_OFFSET_RADIANS: f32 = 0.0;
// Gear meshes spin around their local Y axle; use -1.0 to reverse the spin.
const GEAR_ROTATION_RADIANS_PER_SECOND: f32 = 0.35;
const GEAR_ROTATION_DIRECTION: f32 = -1.0;
// Menu items and the hand turn around the clock face's local X axis.
const MENU_SELECTION_ROTATION_DIRECTION: f32 = -1.0;
const MENU_ROTATION_SPEED: f32 = 3.0;

const MENU_INTRO_DURATION_SECONDS: f32 = 3.8;
const CLOCK_NUMBER_FADE_START_SECONDS: f32 = 0.45;
const CLOCK_NUMBER_FADE_DURATION_SECONDS: f32 = 1.35;
const MENU_TEXT_REVEAL_DELAY_SECONDS: f32 = 2.05;
const MENU_TEXT_REVEAL_DURATION_SECONDS: f32 = 1.25;
const MENU_INTRO_CAMERA_START: Vec3 = Vec3::new(4.0, 2.4, 17.0);
const MENU_INTRO_CAMERA_TARGET: Vec3 = Vec3::new(-0.4, -0.5, 0.0);
const MENU_CAMERA_FINAL: Vec3 = Vec3::new(0.0, 0.0, 9.0);
const CLOCK_INTRO_OFFSET: Vec3 = Vec3::new(0.0, 1.2, -1.2);
const CLOCK_INTRO_TILT_RADIANS: f32 = -0.22;

const KEY_LIGHT_COLOR: Color = Color::WHITE;
const CLOCK_NUMBER_COLOR: Color = Color::srgb(0.12, 0.16, 0.22);

const ACCENT: Color = Color::srgb(0.12, 0.24, 0.38);
const SUBTLE: Color = Color::srgba(0.2, 0.24, 0.3, 0.85);

pub struct StartMenuPlugin;

impl Plugin for StartMenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MenuSelection>()
            .init_resource::<MenuIntro>()
            .add_systems(OnEnter(AppState::StartMenu), setup_start_menu)
            .add_systems(
                Update,
                (initialize_clock_numbers, animate_clock_numbers)
                    .chain()
                    .run_if(in_state(AppState::StartMenu))
                    .after(animate_menu_intro),
            )
            .add_systems(
                Update,
                (
                    menu_input,
                    animate_clock_and_menu,
                    update_selection_label,
                    settings_back_button,
                    settings_tab_buttons,
                    update_settings_content,
                    fps_toggle_button,
                    cooldown_debug_toggle_button,
                    player_position_toggle_button,
                    ik_debug_toggle_button,
                    terrain_colors_toggle_button,
                    fullscreen_toggle_button,
                    fov_stepper_buttons,
                    mouse_sensitivity_stepper_buttons,
                    volume_stepper_buttons,
                    keybind_buttons,
                    keybind_capture,
                    settings_reset_button,
                    settings_save_button,
                    sync_settings_ui_labels,
                )
                    .run_if(in_state(AppState::StartMenu))
                    .after(animate_menu_intro),
            )
            .add_systems(
                Update,
                animate_menu_intro.run_if(in_state(AppState::StartMenu)),
            )
            .add_systems(OnExit(AppState::StartMenu), cleanup_start_menu);
    }
}

#[derive(Component)]
struct StartMenuRoot;

#[derive(Component)]
struct MainMenuPanel;

#[derive(Component)]
struct SelectionLabel;

#[derive(Component)]
struct StartMenuCamera;

#[derive(Component)]
struct ClockRoot;

#[derive(Component)]
struct MenuTextRoot;

#[derive(Component)]
struct ClockNumber {
    material: Handle<StandardMaterial>,
    base_color: Color,
}

#[derive(Resource)]
struct MenuIntro {
    elapsed: f32,
    finished: bool,
}

impl Default for MenuIntro {
    fn default() -> Self {
        Self {
            elapsed: 0.0,
            finished: false,
        }
    }
}

#[derive(Resource, Default)]
struct MenuSelection {
    index: usize,
    clock_base_rotation: Option<Quat>,
    text_base_rotation: Option<Quat>,
}

fn smooth_cinematic_curve(progress: f32) -> f32 {
    let t = progress.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn clock_number_alpha(elapsed: f32) -> f32 {
    let progress = ((elapsed - CLOCK_NUMBER_FADE_START_SECONDS)
        / CLOCK_NUMBER_FADE_DURATION_SECONDS)
        .clamp(0.0, 1.0);
    1.0 - smooth_cinematic_curve(progress)
}

fn menu_text_reveal_scale(elapsed: f32) -> f32 {
    let progress = ((elapsed - MENU_TEXT_REVEAL_DELAY_SECONDS) / MENU_TEXT_REVEAL_DURATION_SECONDS)
        .clamp(0.0, 1.0);
    CLOCK_SCALE * smooth_cinematic_curve(progress)
}

fn setup_start_menu(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    ui_font: Res<UiFont>,
    mut selection: ResMut<MenuSelection>,
    mut intro: ResMut<MenuIntro>,
) {
    *selection = MenuSelection::default();
    *intro = MenuIntro::default();

    let clock_rotation = Quat::from_rotation_y(CLOCK_FACE_YAW_RADIANS);

    commands.spawn((
        StartMenuRoot,
        StartMenuCamera,
        Camera3d::default(),
        Camera::default(),
        AmbientLight {
            color: Color::WHITE,
            brightness: 2_500.0,
            ..default()
        },
        Transform::from_translation(MENU_INTRO_CAMERA_START)
            .looking_at(MENU_INTRO_CAMERA_TARGET, Vec3::Y),
    ));

    commands.spawn((
        StartMenuRoot,
        Camera2d,
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));

    commands.spawn((
        StartMenuRoot,
        DirectionalLight {
            color: KEY_LIGHT_COLOR,
            illuminance: 4_200.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.72, -0.58, 0.0)),
    ));

    commands.spawn((
        StartMenuRoot,
        PointLight {
            color: Color::srgb(0.76, 0.86, 1.0),
            intensity: 1_100.0,
            range: 11.0,
            radius: 0.8,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(3.0, 2.0, -2.0),
    ));

    commands.spawn((
        StartMenuRoot,
        PointLight {
            color: Color::srgb(1.0, 0.82, 0.68),
            intensity: 350.0,
            range: 9.0,
            radius: 0.7,
            ..default()
        },
        Transform::from_xyz(-4.0, -2.0, 3.0),
    ));

    commands.spawn((
        StartMenuRoot,
        ClockRoot,
        WorldAssetRoot(asset_server.load(format!("{CLOCK_GLB}#Scene0"))),
        Transform {
            translation: CLOCK_POSITION + CLOCK_INTRO_OFFSET,
            rotation: clock_rotation * Quat::from_rotation_z(CLOCK_INTRO_TILT_RADIANS),
            scale: Vec3::splat(CLOCK_SCALE * 0.72),
        },
    ));

    commands.spawn((
        StartMenuRoot,
        MenuTextRoot,
        WorldAssetRoot(asset_server.load(format!("{MENU_TEXT_GLB}#Scene0"))),
        Transform {
            translation: CLOCK_POSITION,
            rotation: clock_rotation,
            scale: Vec3::splat(CLOCK_SCALE * 0.08),
        },
    ));

    commands
        .spawn((
            StartMenuRoot,
            MainMenuPanel,
            SettingsReturnMenu,
            Visibility::Hidden,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                padding: UiRect {
                    left: Val::Px(48.0),
                    right: Val::Px(48.0),
                    top: Val::Px(36.0),
                    bottom: Val::Px(36.0),
                },
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.65)),
        ))
        .with_children(|panel| {
            panel.spawn((
                Text::new("COLD COLOSSEUM"),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(38.0),
                    ..default()
                },
                TextColor(ACCENT),
            ));

            panel.spawn((
                SelectionLabel,
                Text::new("START"),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(28.0),
                    ..default()
                },
                TextColor(ACCENT),
            ));

            panel.spawn((
                Text::new("W / S or UP / DOWN   •   ENTER TO SELECT"),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(SUBTLE),
            ));
        });

    commands
        .spawn((
            StartMenuRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
        ))
        .with_children(|parent| create_settings_panel(parent, &ui_font));
}

fn initialize_clock_numbers(
    mut commands: Commands,
    clock_roots: Query<&Children, With<ClockRoot>>,
    children_query: Query<&Children>,
    named_meshes: Query<(
        Entity,
        &Name,
        Option<&MeshMaterial3d<StandardMaterial>>,
        Option<&ClockNumber>,
    )>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut stack = Vec::new();
    for children in &clock_roots {
        stack.extend(children.iter());
    }

    while let Some(entity) = stack.pop() {
        if let Ok(children) = children_query.get(entity) {
            stack.extend(children.iter());
        }

        let Ok((entity, name, existing_material, number)) = named_meshes.get(entity) else {
            continue;
        };
        if !name.as_str().starts_with(CLOCK_NUMBER_NODE_PREFIX) || number.is_some() {
            continue;
        }

        let mut material = existing_material
            .and_then(|handle| materials.get(&handle.0))
            .cloned()
            .unwrap_or_default();
        material.base_color = CLOCK_NUMBER_COLOR;
        material.metallic = 0.55;
        material.perceptual_roughness = 0.32;
        material.alpha_mode = AlphaMode::Blend;

        let handle = materials.add(material);
        commands.entity(entity).insert((
            ClockNumber {
                material: handle.clone(),
                base_color: CLOCK_NUMBER_COLOR,
            },
            MeshMaterial3d(handle),
        ));
    }
}

fn animate_clock_numbers(
    intro: Res<MenuIntro>,
    numbers: Query<&ClockNumber>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let alpha = clock_number_alpha(intro.elapsed);

    for number in &numbers {
        if let Some(mut material) = materials.get_mut(&number.material) {
            let color = number.base_color.to_srgba();
            material.base_color = Color::srgba(color.red, color.green, color.blue, alpha);
        }
    }
}

fn animate_menu_intro(
    time: Res<Time>,
    mut intro: ResMut<MenuIntro>,
    mut cameras: Query<&mut Transform, With<StartMenuCamera>>,
    mut clocks: Query<&mut Transform, (With<ClockRoot>, Without<StartMenuCamera>)>,
    mut menu_texts: Query<
        &mut Transform,
        (
            With<MenuTextRoot>,
            Without<ClockRoot>,
            Without<StartMenuCamera>,
        ),
    >,
    mut menu_panels: Query<&mut Visibility, With<MainMenuPanel>>,
) {
    if intro.finished {
        return;
    }

    intro.elapsed = (intro.elapsed + time.delta_secs()).min(MENU_INTRO_DURATION_SECONDS);
    let progress = intro.elapsed / MENU_INTRO_DURATION_SECONDS;
    let eased = smooth_cinematic_curve(progress);
    let camera_arc = (progress * std::f32::consts::PI).sin();

    for mut camera in &mut cameras {
        let camera_position = MENU_INTRO_CAMERA_START.lerp(MENU_CAMERA_FINAL, eased)
            + Vec3::new(-1.3 * camera_arc, 0.65 * camera_arc, 0.0);
        let camera_target = MENU_INTRO_CAMERA_TARGET.lerp(Vec3::ZERO, eased);
        *camera = Transform::from_translation(camera_position).looking_at(camera_target, Vec3::Y);
    }

    for mut clock in &mut clocks {
        clock.translation = (CLOCK_POSITION + CLOCK_INTRO_OFFSET).lerp(CLOCK_POSITION, eased);
        clock.rotation = (Quat::from_rotation_y(CLOCK_FACE_YAW_RADIANS)
            * Quat::from_rotation_z(CLOCK_INTRO_TILT_RADIANS))
        .slerp(Quat::from_rotation_y(CLOCK_FACE_YAW_RADIANS), eased);
        clock.scale = Vec3::splat(CLOCK_SCALE * (0.72 + 0.28 * eased));
    }

    for mut menu_text in &mut menu_texts {
        menu_text.scale = Vec3::splat(menu_text_reveal_scale(intro.elapsed));
    }

    if progress >= 1.0 {
        intro.finished = true;
        for mut visibility in &mut menu_panels {
            *visibility = Visibility::Inherited;
        }
    }
}

fn menu_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut selection: ResMut<MenuSelection>,
    mut intro: ResMut<MenuIntro>,
    mut next_state: ResMut<NextState<AppState>>,
    mut app_exit: MessageWriter<AppExit>,
    mut visibility_queries: ParamSet<(
        Query<&mut Visibility, With<SettingsPanel>>,
        Query<&mut Visibility, With<MainMenuPanel>>,
    )>,
) {
    if !intro.finished {
        if keyboard.just_pressed(KeyCode::Enter) || keyboard.just_pressed(KeyCode::Space) {
            intro.elapsed = MENU_INTRO_DURATION_SECONDS;
        }
        return;
    }

    if visibility_queries
        .p0()
        .single()
        .is_ok_and(|visibility| *visibility != Visibility::Hidden)
    {
        return;
    }

    if keyboard.just_pressed(KeyCode::ArrowUp) || keyboard.just_pressed(KeyCode::KeyW) {
        selection.index = (selection.index + MENU_ITEM_COUNT - 1) % MENU_ITEM_COUNT;
    } else if keyboard.just_pressed(KeyCode::ArrowDown) || keyboard.just_pressed(KeyCode::KeyS) {
        selection.index = (selection.index + 1) % MENU_ITEM_COUNT;
    }

    if keyboard.just_pressed(KeyCode::Enter) || keyboard.just_pressed(KeyCode::Space) {
        match selection.index {
            0 => next_state.set(AppState::Loading),
            1 => {
                if let Ok(mut visibility) = visibility_queries.p0().single_mut() {
                    *visibility = Visibility::Inherited;
                }
                if let Ok(mut visibility) = visibility_queries.p1().single_mut() {
                    *visibility = Visibility::Hidden;
                }
            }
            2 => {
                app_exit.write(AppExit::Success);
            }
            _ => unreachable!("menu selection is always a valid index"),
        }
    }
}

fn animate_clock_and_menu(
    time: Res<Time>,
    mut named_transforms: Query<(&Name, &mut Transform)>,
    mut menu_selection: ResMut<MenuSelection>,
) {
    let delta_seconds = time.delta_secs();
    let selected_angle =
        MENU_SELECTION_ROTATION_DIRECTION * menu_selection.index as f32 * std::f32::consts::TAU
            / MENU_ITEM_COUNT as f32;
    let selection_rotation = Quat::from_rotation_x(selected_angle);
    let interpolation = 1.0 - (-MENU_ROTATION_SPEED * delta_seconds).exp();

    for (name, mut transform) in &mut named_transforms {
        let lower_name = name.as_str().to_ascii_lowercase();

        if lower_name.contains("gear") {
            transform.rotate_local_y(
                GEAR_ROTATION_DIRECTION * GEAR_ROTATION_RADIANS_PER_SECOND * delta_seconds,
            );
        } else if lower_name == "texts" {
            let base_rotation = *menu_selection
                .text_base_rotation
                .get_or_insert(transform.rotation);
            transform.rotation = transform
                .rotation
                .slerp(base_rotation * selection_rotation, interpolation);
        } else if lower_name == "hand" {
            let base_rotation = *menu_selection
                .clock_base_rotation
                .get_or_insert(transform.rotation);
            let hand_offset = Quat::from_rotation_x(HAND_ROTATION_OFFSET_RADIANS);
            transform.rotation = transform.rotation.slerp(
                base_rotation * selection_rotation * hand_offset,
                interpolation,
            );
        }
    }
}

fn update_selection_label(
    selection: Res<MenuSelection>,
    mut labels: Query<&mut Text, With<SelectionLabel>>,
) {
    let label = match selection.index {
        0 => "START",
        1 => "CONFIG",
        2 => "QUIT",
        _ => unreachable!("menu selection is always a valid index"),
    };

    for mut text in &mut labels {
        if text.0 != label {
            text.0 = label.to_owned();
        }
    }
}

fn settings_back_button(
    mut visibility_queries: ParamSet<(
        Query<&mut Visibility, With<SettingsPanel>>,
        Query<&mut Visibility, With<MainMenuPanel>>,
    )>,
    mut back_button: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<SettingsBackButton>, With<Button>),
    >,
) {
    for (interaction, mut color) in &mut back_button {
        match *interaction {
            Interaction::Pressed => {
                *color = BackgroundColor(Color::srgb(0.1, 0.45, 0.65));
                if let Ok(mut visibility) = visibility_queries.p0().single_mut() {
                    *visibility = Visibility::Hidden;
                }
                if let Ok(mut visibility) = visibility_queries.p1().single_mut() {
                    *visibility = Visibility::Inherited;
                }
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.18, 0.22, 0.32)),
            Interaction::None => *color = BackgroundColor(Color::srgb(0.12, 0.14, 0.2)),
        }
    }
}

fn cleanup_start_menu(mut commands: Commands, roots: Query<Entity, With<StartMenuRoot>>) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cinematic_curve_starts_and_finishes_smoothly() {
        assert_eq!(smooth_cinematic_curve(0.0), 0.0);
        assert_eq!(smooth_cinematic_curve(1.0), 1.0);
        assert!(smooth_cinematic_curve(0.5) > 0.0);
        assert!(smooth_cinematic_curve(0.5) < 1.0);
    }

    #[test]
    fn clock_numbers_fade_out_before_selection_text_appears() {
        let number_fade_end = CLOCK_NUMBER_FADE_START_SECONDS + CLOCK_NUMBER_FADE_DURATION_SECONDS;

        assert_eq!(clock_number_alpha(0.0), 1.0);
        assert!(clock_number_alpha(CLOCK_NUMBER_FADE_START_SECONDS) > 0.99);
        assert!(clock_number_alpha(number_fade_end) < 0.001);
        assert_eq!(menu_text_reveal_scale(number_fade_end), 0.0);
        assert_eq!(menu_text_reveal_scale(MENU_TEXT_REVEAL_DELAY_SECONDS), 0.0);
        assert!(
            (menu_text_reveal_scale(
                MENU_TEXT_REVEAL_DELAY_SECONDS + MENU_TEXT_REVEAL_DURATION_SECONDS
            ) - CLOCK_SCALE)
                .abs()
                < f32::EPSILON
        );
    }
}
