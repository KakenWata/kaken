use super::settings::{
    SettingsBackButton, SettingsPanel, SettingsReturnMenu, cooldown_debug_toggle_button,
    credit_readme_button, readme_close_button,
    create_settings_panel, fov_stepper_buttons, fps_toggle_button, fullscreen_toggle_button,
    ik_debug_toggle_button, keybind_buttons, keybind_capture, mouse_sensitivity_stepper_buttons,
    player_position_toggle_button, quality_cycle_button, ray_debug_toggle_button,
    ambient_brightness_stepper_buttons, collider_debug_toggle_button, scroll_developer_tab,
    settings_reset_button, settings_save_button,
    settings_tab_buttons, sync_ambient_brightness_label, sync_collider_debug_label,
    settings_toggle_button, color_strength_stepper_buttons, sync_generic_toggle_labels,
    sync_settings_ui_labels, sync_volume_sliders, terrain_colors_toggle_button,
    update_settings_content, volume_slider_interaction,
};
use crate::gameplay::sound::{SoundAssets, SoundSettings, play_ui_menu_decide};
use crate::{AppState, UiFont};
use bevy::app::AppExit;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::pbr::MeshMaterial3d;
use bevy::prelude::*;
use rand::{Rng, seq::SliceRandom};

const CLOCK_GLB: &str = "3d/clock.glb";
const MENU_ITEM_COUNT: usize = 3;
// 時計は+Xを向いている。このヨー角で+Z方向のカメラへ向ける。
const CLOCK_FACE_YAW_RADIANS: f32 = -std::f32::consts::FRAC_PI_2;
const CLOCK_POSITION: Vec3 = Vec3::new(-4.4, -3.0, 0.0);
const CLOCK_SCALE: f32 = 3.0;
const CLOCK_BREAK_DISTANCE_MIN: f32 = 0.0;
const CLOCK_BREAK_DISTANCE_MAX: f32 = 0.0;
const CLOCK_MAX_MESH_SHARDS: usize = 0;
const CLOCK_SHARD_BREAK_DISTANCE_MIN: f32 = 0.0;
const CLOCK_SHARD_BREAK_DISTANCE_MAX: f32 = 0.0;
const CLOCK_BREAK_DURATION_SECONDS: f32 = 0.0;
const HAND_ROTATION_OFFSET_DEGREES: f32 = 0.0;
const HAND_SELECTION_ANGLES_DEGREES: [f32; MENU_ITEM_COUNT] = [31.5, 59.0, 88.0];
const HAND_ROTATION_EXTRA_TURNS: f32 = 0.0;
const HAND_ROTATION_DURATION_SECONDS: f32 = 0.3;
// 歯車メッシュはローカルY軸を中心に回転する。-1.0で回転を逆転する。
const GEAR_ROTATION_RADIANS_PER_SECOND: f32 = 0.35;
const GEAR_ROTATION_DIRECTION: f32 = -1.0;
const MENU_CAMERA_POSITION: Vec3 = Vec3::new(0.0, 0.0, 12.0);

const KEY_LIGHT_COLOR: Color = Color::WHITE;

const ACCENT: Color = Color::srgb(0.12, 0.24, 0.38);
const SUBTLE: Color = Color::srgba(0.2, 0.24, 0.3, 0.85);
const MENU_BUTTON_BACKGROUND: Color = Color::srgba(0.08, 0.12, 0.18, 0.82);
const MENU_BUTTON_SELECTED_BACKGROUND: Color = Color::srgb(0.12, 0.24, 0.38);
const MENU_BUTTON_HOVER_BACKGROUND: Color = Color::srgb(0.1, 0.45, 0.65);

pub struct StartMenuPlugin;

impl Plugin for StartMenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MenuSelection>()
            .init_resource::<ClockBreakAnimation>()
            .add_systems(OnEnter(AppState::StartMenu), setup_start_menu)
            .add_systems(
                Update,
                (
                    menu_input,
                    animate_clock_and_menu,
                    update_main_menu_buttons,
                    settings_back_button,
                    settings_tab_buttons,
                    update_settings_content,
                    fps_toggle_button,
                    cooldown_debug_toggle_button,
                    player_position_toggle_button,
                    ik_debug_toggle_button,
                    (
                        ray_debug_toggle_button,
                        terrain_colors_toggle_button,
                        collider_debug_toggle_button,
                        credit_readme_button,
                        readme_close_button,
                        settings_toggle_button,
                        quality_cycle_button,
                        ambient_brightness_stepper_buttons,
                        color_strength_stepper_buttons,
                        sync_ambient_brightness_label,
                        sync_collider_debug_label,
                        sync_generic_toggle_labels,
                        scroll_developer_tab,
                    ),
                    fullscreen_toggle_button,
                    fov_stepper_buttons,
                    mouse_sensitivity_stepper_buttons,
                    (volume_slider_interaction, sync_volume_sliders).chain(),
                    keybind_buttons,
                    keybind_capture,
                    settings_reset_button,
                    settings_save_button,
                    sync_settings_ui_labels,
                )
                    .run_if(in_state(AppState::StartMenu)),
            )
            .add_systems(OnExit(AppState::StartMenu), cleanup_start_menu);
    }
}

#[derive(Component)]
struct StartMenuRoot;

#[derive(Component)]
struct MainMenuPanel;

#[derive(Component)]
struct MainMenuButton {
    index: usize,
}

#[derive(Component)]
struct ClockRoot;

#[derive(Component)]
struct ClockFragment {
    base_translation: Vec3,
    break_offset: Vec3,
}

struct ClockMeshShard {
    mesh: Mesh,
    center: Vec3,
    break_direction: Vec3,
}

#[derive(Resource, Default)]
struct ClockBreakAnimation {
    progress: f32,
    reversing: bool,
}

#[derive(Resource, Default)]
struct MenuSelection {
    index: usize,
    clock_base_rotation: Option<Quat>,
    hand_rotation_selection: Option<usize>,
    hand_rotation_start_degrees: f32,
    hand_rotation_target_degrees: f32,
    hand_rotation_elapsed_seconds: f32,
    hand_rotation_current_degrees: f32,
}

fn smooth_cinematic_curve(progress: f32) -> f32 {
    let t = progress.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn hand_selection_angle_degrees(selection_index: usize) -> f32 {
    HAND_SELECTION_ANGLES_DEGREES[selection_index]
}

fn hand_local_angle_degrees(selection_index: usize, base_rotation: Quat) -> f32 {
    let base_x_degrees = base_rotation.to_euler(EulerRot::XYZ).0.to_degrees();
    -hand_selection_angle_degrees(selection_index) - base_x_degrees - HAND_ROTATION_OFFSET_DEGREES
}

fn hand_display_angle_degrees(local_angle_degrees: f32, base_rotation: Quat) -> f32 {
    let base_x_degrees = base_rotation.to_euler(EulerRot::XYZ).0.to_degrees();
    (-(base_x_degrees + local_angle_degrees + HAND_ROTATION_OFFSET_DEGREES)).rem_euclid(360.0)
}

fn hand_rotation_target_degrees(
    current_degrees: f32,
    selection_index: usize,
    base_rotation: Quat,
) -> f32 {
    let current_display_angle = hand_display_angle_degrees(current_degrees, base_rotation);
    let clockwise_delta =
        (hand_selection_angle_degrees(selection_index) - current_display_angle).rem_euclid(360.0);
    current_degrees - clockwise_delta - HAND_ROTATION_EXTRA_TURNS * 360.0
}

fn interpolate_hand_rotation_degrees(start: f32, target: f32, progress: f32) -> f32 {
    start + (target - start) * smooth_cinematic_curve(progress)
}

fn setup_start_menu(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    ui_font: Res<UiFont>,
    mut selection: ResMut<MenuSelection>,
    mut break_animation: ResMut<ClockBreakAnimation>,
) {
    *selection = MenuSelection::default();
    *break_animation = ClockBreakAnimation::default();

    let clock_rotation = Quat::from_rotation_y(CLOCK_FACE_YAW_RADIANS);

    commands.spawn((
        StartMenuRoot,
        Camera3d::default(),
        Camera::default(),
        AmbientLight {
            color: Color::WHITE,
            brightness: 2_500.0,
            ..default()
        },
        Transform::from_translation(MENU_CAMERA_POSITION).looking_at(Vec3::ZERO, Vec3::Y),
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
            translation: CLOCK_POSITION,
            rotation: clock_rotation,
            scale: Vec3::splat(CLOCK_SCALE),
        },
    ));

    commands
        .spawn((
            StartMenuRoot,
            MainMenuPanel,
            SettingsReturnMenu,
            Visibility::Inherited,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::FlexEnd,
                align_items: AlignItems::Center,
                padding: UiRect {
                    left: Val::Px(48.0),
                    right: Val::Px(80.0),
                    top: Val::Px(36.0),
                    bottom: Val::Px(36.0),
                },
                ..default()
            },
            BackgroundColor(Color::NONE),
        ))
        .with_children(|panel| {
            panel
                .spawn(Node {
                    width: Val::Px(300.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(20.0),
                    ..default()
                })
                .with_children(|menu| {
                    menu.spawn((
                        ImageNode::new(asset_server.load("logo.png")),
                        Node {
                            width: Val::Px(280.0),
                            height: Val::Px(218.0),
                            margin: UiRect::bottom(Val::Px(8.0)),
                            ..default()
                        },
                    ));

                    menu.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(14.0),
                        ..default()
                    })
                    .with_children(|buttons| {
                        for (index, label) in ["START", "CONFIG", "QUIT"].into_iter().enumerate() {
                            buttons
                                .spawn((
                                    MainMenuButton { index },
                                    Button,
                                    Node {
                                        width: Val::Px(210.0),
                                        height: Val::Px(58.0),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BackgroundColor(MENU_BUTTON_BACKGROUND),
                                ))
                                .with_children(|button| {
                                    button.spawn((
                                        Text::new(label),
                                        TextFont {
                                            font: FontSource::Handle(ui_font.0.clone()),
                                            font_size: FontSize::Px(22.0),
                                            ..default()
                                        },
                                        TextColor(ACCENT),
                                    ));
                                });
                        }
                    });

                    menu.spawn((
                        Text::new("W / S or UP / DOWN\nENTER / CLICK TO SELECT"),
                        TextFont {
                            font: FontSource::Handle(ui_font.0.clone()),
                            font_size: FontSize::Px(14.0),
                            ..default()
                        },
                        TextColor(SUBTLE),
                        TextLayout::justify(Justify::Center),
                    ));
                });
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

fn initialize_clock_fragments(
    mut commands: Commands,
    clock_roots: Query<&Children, With<ClockRoot>>,
    clock_nodes: Query<(
        Entity,
        Option<&Children>,
        Option<&Transform>,
        Option<&ClockFragment>,
        Option<&Mesh3d>,
        Option<&MeshMaterial3d<StandardMaterial>>,
    )>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let mut stack = Vec::new();
    let mut rng = rand::thread_rng();
    for children in &clock_roots {
        stack.extend(children.iter());
    }

    while let Some(entity) = stack.pop() {
        let Ok((entity, children, transform, fragment, mesh_handle, material)) =
            clock_nodes.get(entity)
        else {
            continue;
        };

        if let Some(children) = children {
            stack.extend(children.iter());
        }

        if fragment.is_some() {
            continue;
        }
        let Some(transform) = transform else {
            continue;
        };

        if let (Some(mesh_handle), Some(material)) = (mesh_handle, material) {
            let Some(source_mesh) = meshes.get(&mesh_handle.0) else {
                continue;
            };
            if let Some(shards) = split_clock_mesh(source_mesh, &mut rng) {
                for shard in shards {
                    let break_offset =
                        random_clock_shard_break_offset(&mut rng, shard.break_direction);
                    commands.spawn((
                        Mesh3d(meshes.add(shard.mesh)),
                        MeshMaterial3d(material.0.clone()),
                        Transform::from_translation(shard.center),
                        ClockFragment {
                            base_translation: shard.center,
                            break_offset,
                        },
                        ChildOf(entity),
                    ));
                }
                commands
                    .entity(entity)
                    .remove::<Mesh3d>()
                    .insert(ClockFragment {
                        base_translation: transform.translation,
                        break_offset: random_clock_break_offset(
                            &mut rng,
                            CLOCK_BREAK_DISTANCE_MIN,
                            CLOCK_BREAK_DISTANCE_MAX,
                        ),
                    });
                continue;
            }
        }

        commands.entity(entity).insert(ClockFragment {
            base_translation: transform.translation,
            break_offset: random_clock_break_offset(
                &mut rng,
                CLOCK_BREAK_DISTANCE_MIN,
                CLOCK_BREAK_DISTANCE_MAX,
            ),
        });
    }
}

fn random_clock_break_offset(rng: &mut impl Rng, min_distance: f32, max_distance: f32) -> Vec3 {
    let random_direction = Vec3::new(
        rng.gen_range(-1.0_f32..1.0),
        rng.gen_range(-1.0_f32..1.0),
        rng.gen_range(-1.0_f32..1.0),
    )
    .normalize_or_zero();
    let break_direction = if random_direction == Vec3::ZERO {
        Vec3::Y
    } else {
        random_direction
    };
    break_direction * rng.gen_range(min_distance..max_distance)
}

fn random_clock_shard_break_offset(rng: &mut impl Rng, radial_direction: Vec3) -> Vec3 {
    let jitter = Vec3::new(
        rng.gen_range(-0.4_f32..0.4),
        rng.gen_range(-0.4_f32..0.4),
        rng.gen_range(-0.4_f32..0.4),
    );
    let direction = (radial_direction + jitter).normalize_or_zero();
    let direction = if direction == Vec3::ZERO {
        random_clock_break_offset(rng, 1.0, 2.0).normalize_or_zero()
    } else {
        direction
    };
    direction * rng.gen_range(CLOCK_SHARD_BREAK_DISTANCE_MIN..CLOCK_SHARD_BREAK_DISTANCE_MAX)
}

fn split_clock_mesh(mesh: &Mesh, rng: &mut impl Rng) -> Option<Vec<ClockMeshShard>> {
    let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let triangles = match mesh.indices() {
        Some(Indices::U16(indices)) => indices
            .chunks_exact(3)
            .map(|triangle| {
                [
                    triangle[0] as usize,
                    triangle[1] as usize,
                    triangle[2] as usize,
                ]
            })
            .collect::<Vec<_>>(),
        Some(Indices::U32(indices)) => indices
            .chunks_exact(3)
            .map(|triangle| {
                [
                    triangle[0] as usize,
                    triangle[1] as usize,
                    triangle[2] as usize,
                ]
            })
            .collect::<Vec<_>>(),
        None => (0..positions.len() / 3)
            .map(|triangle| {
                let first = triangle * 3;
                [first, first + 1, first + 2]
            })
            .collect(),
    };
    let triangles = triangles
        .into_iter()
        .filter(|triangle| triangle.iter().all(|index| *index < positions.len()))
        .collect::<Vec<_>>();
    if triangles.len() < 2 {
        return None;
    }

    let shard_count = triangles.len().min(CLOCK_MAX_MESH_SHARDS);
    let mut seeds = (0..triangles.len()).collect::<Vec<_>>();
    seeds.shuffle(rng);
    seeds.truncate(shard_count);
    let triangle_centers = triangles
        .iter()
        .map(|triangle| {
            triangle
                .iter()
                .map(|index| Vec3::from_array(positions[*index]))
                .sum::<Vec3>()
                / 3.0
        })
        .collect::<Vec<_>>();
    let mesh_center =
        triangle_centers.iter().copied().sum::<Vec3>() / triangle_centers.len() as f32;
    let mut groups = vec![Vec::new(); shard_count];
    let mut is_seed = vec![false; triangles.len()];
    for (group_index, seed) in seeds.iter().copied().enumerate() {
        groups[group_index].push(seed);
        is_seed[seed] = true;
    }
    for (triangle_index, center) in triangle_centers.iter().enumerate() {
        if is_seed[triangle_index] {
            continue;
        }
        let nearest_group = seeds
            .iter()
            .enumerate()
            .min_by(|(_, left), (_, right)| {
                center
                    .distance_squared(triangle_centers[**left])
                    .total_cmp(&center.distance_squared(triangle_centers[**right]))
            })
            .map(|(group_index, _)| group_index)?;
        groups[nearest_group].push(triangle_index);
    }

    let source_normals = mesh
        .attribute(Mesh::ATTRIBUTE_NORMAL)
        .and_then(|attribute| attribute.as_float3());
    let source_uvs = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
        Some(VertexAttributeValues::Float32x2(uvs)) => Some(uvs.as_slice()),
        _ => None,
    };
    let source_colors = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
        Some(VertexAttributeValues::Float32x4(colors)) => Some(colors.as_slice()),
        _ => None,
    };
    let source_tangents = match mesh.attribute(Mesh::ATTRIBUTE_TANGENT) {
        Some(VertexAttributeValues::Float32x4(tangents)) => Some(tangents.as_slice()),
        _ => None,
    };

    groups
        .into_iter()
        .map(|group| {
            let center = group
                .iter()
                .flat_map(|triangle_index| triangles[*triangle_index])
                .map(|index| Vec3::from_array(positions[index]))
                .sum::<Vec3>()
                / (group.len() * 3) as f32;
            let break_direction = (center - mesh_center).normalize_or_zero();
            let mut shard_positions = Vec::with_capacity(group.len() * 3);
            let mut shard_normals = Vec::with_capacity(group.len() * 3);
            let mut shard_uvs = Vec::with_capacity(group.len() * 3);
            let mut shard_colors = Vec::with_capacity(group.len() * 3);
            let mut shard_tangents = Vec::with_capacity(group.len() * 3);

            for triangle_index in group {
                let triangle = triangles[triangle_index];
                let a = Vec3::from_array(positions[triangle[0]]);
                let b = Vec3::from_array(positions[triangle[1]]);
                let c = Vec3::from_array(positions[triangle[2]]);
                let face_normal = (b - a).cross(c - a).normalize_or_zero();
                for index in triangle {
                    shard_positions.push((Vec3::from_array(positions[index]) - center).to_array());
                    let normal = source_normals
                        .and_then(|normals| normals.get(index).copied())
                        .unwrap_or_else(|| {
                            if face_normal == Vec3::ZERO {
                                Vec3::Y.to_array()
                            } else {
                                face_normal.to_array()
                            }
                        });
                    shard_normals.push(normal);
                    if let Some(uvs) = source_uvs.and_then(|uvs| uvs.get(index)) {
                        shard_uvs.push(*uvs);
                    }
                    if let Some(colors) = source_colors.and_then(|colors| colors.get(index)) {
                        shard_colors.push(*colors);
                    }
                    if let Some(tangents) = source_tangents.and_then(|tangents| tangents.get(index))
                    {
                        shard_tangents.push(*tangents);
                    }
                }
            }

            let mut shard_mesh = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
            );
            shard_mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, shard_positions);
            shard_mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, shard_normals);
            if !shard_uvs.is_empty() {
                shard_mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, shard_uvs);
            }
            if !shard_colors.is_empty() {
                shard_mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, shard_colors);
            }
            if !shard_tangents.is_empty() {
                shard_mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, shard_tangents);
            }
            ClockMeshShard {
                mesh: shard_mesh,
                center,
                break_direction,
            }
        })
        .collect::<Vec<_>>()
        .into()
}

fn animate_clock_fragments(
    time: Res<Time>,
    mut animation: ResMut<ClockBreakAnimation>,
    mut fragments: Query<(&ClockFragment, &mut Transform)>,
) {
    let direction = if animation.reversing { -1.0 } else { 1.0 };
    animation.progress = (animation.progress
        + direction * time.delta_secs() / CLOCK_BREAK_DURATION_SECONDS)
        .clamp(0.0, 1.0);
    let eased_progress = smooth_cinematic_curve(animation.progress);

    for (fragment, mut transform) in &mut fragments {
        transform.translation = fragment.base_translation + fragment.break_offset * eased_progress;
    }
}

fn menu_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut selection: ResMut<MenuSelection>,
    mut break_animation: ResMut<ClockBreakAnimation>,
    mut next_state: ResMut<NextState<AppState>>,
    mut app_exit: MessageWriter<AppExit>,
    mut menu_buttons: Query<(&Interaction, &MainMenuButton), Changed<Interaction>>,
    mut visibility_queries: ParamSet<(
        Query<&mut Visibility, With<SettingsPanel>>,
        Query<&mut Visibility, With<MainMenuPanel>>,
    )>,
    sound_assets: Option<Res<SoundAssets>>,
    sound_settings: Option<Res<SoundSettings>>,
    audio: Option<Res<bevy_kira_audio::Audio>>,
) {
    let previous_index = selection.index;
    let mut clicked_index = None;
    for (interaction, button) in &mut menu_buttons {
        match *interaction {
            Interaction::Hovered => selection.index = button.index,
            Interaction::Pressed => clicked_index = Some(button.index),
            Interaction::None => {}
        }
    }

    if visibility_queries
        .p0()
        .single()
        .is_ok_and(|visibility| *visibility != Visibility::Hidden)
    {
        // 設定画面では Esc を Back ボタンと同じ「設定を閉じてメニューへ戻る」として扱う。
        if keyboard.just_pressed(KeyCode::Escape) {
            play_menu_decide(&sound_assets, &sound_settings, &audio);
            if let Ok(mut visibility) = visibility_queries.p0().single_mut() {
                *visibility = Visibility::Hidden;
            }
            if let Ok(mut visibility) = visibility_queries.p1().single_mut() {
                *visibility = Visibility::Inherited;
            }
        }
        return;
    }

    if let Some(index) = clicked_index {
        selection.index = index;
    } else if keyboard.just_pressed(KeyCode::ArrowUp) || keyboard.just_pressed(KeyCode::KeyW) {
        selection.index = (selection.index + MENU_ITEM_COUNT - 1) % MENU_ITEM_COUNT;
    } else if keyboard.just_pressed(KeyCode::ArrowDown) || keyboard.just_pressed(KeyCode::KeyS) {
        selection.index = (selection.index + 1) % MENU_ITEM_COUNT;
    }

    if selection.index != previous_index {
        break_animation.reversing = true;
    }

    if clicked_index.is_some()
        || keyboard.just_pressed(KeyCode::Enter)
        || keyboard.just_pressed(KeyCode::Space)
    {
        // マウスクリックは ui_decide_sound が鳴らすので、
        // ここではキーボード決定のときだけ鳴らす。
        if clicked_index.is_none() {
            play_menu_decide(&sound_assets, &sound_settings, &audio);
        }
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

/// サウンド系リソースが揃っているときだけUI決定音を鳴らす。
/// サウンドプラグインなしで menu_input だけを検証する
/// ユニットテストでも動くように Option で受け取る。
fn play_menu_decide(
    sound_assets: &Option<Res<SoundAssets>>,
    sound_settings: &Option<Res<SoundSettings>>,
    audio: &Option<Res<bevy_kira_audio::Audio>>,
) {
    if let (Some(assets), Some(settings), Some(audio)) =
        (sound_assets.as_ref(), sound_settings.as_ref(), audio.as_ref())
    {
        play_ui_menu_decide(assets, settings, audio);
    }
}

fn update_main_menu_buttons(
    selection: Res<MenuSelection>,
    mut buttons: Query<(&MainMenuButton, &Interaction, &mut BackgroundColor)>,
) {
    for (button, interaction, mut background) in &mut buttons {
        let color = match *interaction {
            Interaction::Pressed | Interaction::Hovered => MENU_BUTTON_HOVER_BACKGROUND,
            Interaction::None if button.index == selection.index => MENU_BUTTON_SELECTED_BACKGROUND,
            Interaction::None => MENU_BUTTON_BACKGROUND,
        };
        *background = BackgroundColor(color);
    }
}

fn animate_clock_and_menu(
    time: Res<Time>,
    mut named_transforms: Query<(&Name, &mut Transform)>,
    mut menu_selection: ResMut<MenuSelection>,
) {
    let delta_seconds = time.delta_secs();

    for (name, mut transform) in &mut named_transforms {
        let lower_name = name.as_str().to_ascii_lowercase();

        if lower_name.contains("gear") {
            transform.rotate_local_y(
                GEAR_ROTATION_DIRECTION * GEAR_ROTATION_RADIANS_PER_SECOND * delta_seconds,
            );
        } else if lower_name == "hand" {
            let base_rotation = *menu_selection
                .clock_base_rotation
                .get_or_insert(transform.rotation);
            if menu_selection.hand_rotation_selection.is_none() {
                menu_selection.hand_rotation_current_degrees =
                    hand_local_angle_degrees(menu_selection.index, base_rotation);
                menu_selection.hand_rotation_start_degrees =
                    menu_selection.hand_rotation_current_degrees;
                menu_selection.hand_rotation_target_degrees =
                    menu_selection.hand_rotation_current_degrees;
                menu_selection.hand_rotation_selection = Some(menu_selection.index);
            } else if menu_selection.hand_rotation_selection != Some(menu_selection.index) {
                menu_selection.hand_rotation_selection = Some(menu_selection.index);
                menu_selection.hand_rotation_start_degrees =
                    menu_selection.hand_rotation_current_degrees;
                menu_selection.hand_rotation_target_degrees = hand_rotation_target_degrees(
                    menu_selection.hand_rotation_current_degrees,
                    menu_selection.index,
                    base_rotation,
                );
                menu_selection.hand_rotation_elapsed_seconds = 0.0;
            }
            menu_selection.hand_rotation_elapsed_seconds =
                (menu_selection.hand_rotation_elapsed_seconds + delta_seconds)
                    .min(HAND_ROTATION_DURATION_SECONDS);
            let progress =
                menu_selection.hand_rotation_elapsed_seconds / HAND_ROTATION_DURATION_SECONDS;
            menu_selection.hand_rotation_current_degrees = interpolate_hand_rotation_degrees(
                menu_selection.hand_rotation_start_degrees,
                menu_selection.hand_rotation_target_degrees,
                progress,
            );
            let hand_selection_rotation =
                Quat::from_rotation_x(menu_selection.hand_rotation_current_degrees.to_radians());
            let hand_offset = Quat::from_rotation_x(HAND_ROTATION_OFFSET_DEGREES.to_radians());
            transform.rotation = base_rotation * hand_selection_rotation * hand_offset;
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
    use std::time::Duration;

    #[test]
    fn cinematic_curve_starts_and_finishes_smoothly() {
        assert_eq!(smooth_cinematic_curve(0.0), 0.0);
        assert_eq!(smooth_cinematic_curve(1.0), 1.0);
        assert!(smooth_cinematic_curve(0.5) > 0.0);
        assert!(smooth_cinematic_curve(0.5) < 1.0);
    }

    #[test]
    fn clock_fragments_reverse_to_their_original_positions_without_hiding_numbers() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Assets<Mesh>>()
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::ZERO,
            ))
            .init_resource::<ClockBreakAnimation>()
            .add_systems(
                Update,
                (initialize_clock_fragments, animate_clock_fragments).chain(),
            );

        let clock = app.world_mut().spawn((ClockRoot, Transform::IDENTITY)).id();
        let number = app
            .world_mut()
            .spawn((
                Name::new("number"),
                Visibility::Inherited,
                Transform {
                    translation: Vec3::Y,
                    scale: Vec3::splat(1.7),
                    ..default()
                },
                ChildOf(clock),
            ))
            .id();

        app.update();
        assert_eq!(
            app.world().get::<Transform>(number).unwrap().translation,
            Vec3::Y
        );

        *app.world_mut()
            .resource_mut::<bevy::time::TimeUpdateStrategy>() =
            bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                CLOCK_BREAK_DURATION_SECONDS / 2.0,
            ));
        app.update();

        let halfway_position = app.world().get::<Transform>(number).unwrap().translation;
        assert_ne!(halfway_position, Vec3::Y);
        assert_eq!(
            app.world().get::<Transform>(number).unwrap().scale,
            Vec3::splat(1.7)
        );
        assert_eq!(
            app.world().get::<Visibility>(number),
            Some(&Visibility::Inherited)
        );
        let fragment = app.world().get::<ClockFragment>(number).unwrap();
        assert!(
            (CLOCK_BREAK_DISTANCE_MIN..CLOCK_BREAK_DISTANCE_MAX)
                .contains(&fragment.break_offset.length())
        );

        app.world_mut()
            .resource_mut::<ClockBreakAnimation>()
            .reversing = true;
        app.update();

        assert_eq!(
            app.world().get::<Transform>(number).unwrap().translation,
            Vec3::Y
        );
        assert_eq!(
            app.world().get::<Transform>(number).unwrap().scale,
            Vec3::splat(1.7)
        );
        assert_eq!(
            app.world().get::<Visibility>(number),
            Some(&Visibility::Inherited)
        );
    }

    #[test]
    fn clock_mesh_splits_into_randomized_triangle_shards() {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        );
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [2.0, 0.0, 0.0],
                [3.0, 0.0, 0.0],
                [2.0, 1.0, 0.0],
                [4.0, 0.0, 0.0],
                [5.0, 0.0, 0.0],
                [4.0, 1.0, 0.0],
            ],
        );

        let shards = split_clock_mesh(&mesh, &mut rand::thread_rng()).unwrap();

        assert!(shards.len() >= 2);
        assert_eq!(shards.len(), 3);
        assert!(shards.iter().all(|shard| {
            shard
                .mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .len()
                == 3
        }));
    }

    #[test]
    fn hand_targets_are_exact_and_rotate_clockwise_with_a_full_turn() {
        let base_rotation = Quat::from_rotation_x((-43.7_f32).to_radians());
        let angles = (0..MENU_ITEM_COUNT)
            .map(hand_selection_angle_degrees)
            .collect::<Vec<_>>();

        assert_eq!(angles, vec![0.0, 45.0, 85.0]);
        assert!(angles.iter().all(|angle| (0.0..90.0).contains(angle)));

        let first = hand_local_angle_degrees(0, base_rotation);
        assert!((hand_display_angle_degrees(first, base_rotation) - 0.0).abs() < 0.001);

        let second = hand_rotation_target_degrees(first, 1, base_rotation);
        assert!((second - first + 405.0).abs() < 0.001);
        assert!((hand_display_angle_degrees(second, base_rotation) - 45.0).abs() < 0.001);

        let third = hand_rotation_target_degrees(second, 2, base_rotation);
        assert!((third - second + 400.0).abs() < 0.001);
        assert!((hand_display_angle_degrees(third, base_rotation) - 85.0).abs() < 0.001);

        let wrapped = hand_rotation_target_degrees(third, 0, base_rotation);
        assert!((wrapped - third + 635.0).abs() < 0.001);
        assert!((hand_display_angle_degrees(wrapped, base_rotation) - 0.0).abs() < 0.001);
        assert!((interpolate_hand_rotation_degrees(third, wrapped, 1.0) - wrapped).abs() < 0.001);
    }

    #[test]
    fn clicking_the_start_button_starts_the_game() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<NextState<AppState>>()
            .init_resource::<MenuSelection>()
            .init_resource::<ClockBreakAnimation>()
            .add_message::<AppExit>()
            .add_systems(Update, menu_input);

        app.update();
        let button = app
            .world_mut()
            .spawn((MainMenuButton { index: 0 }, Button, Interaction::None))
            .id();
        app.update();
        *app.world_mut().get_mut::<Interaction>(button).unwrap() = Interaction::Pressed;
        app.update();

        assert!(matches!(
            app.world().resource::<NextState<AppState>>(),
            NextState::Pending(AppState::Loading)
        ));
    }

    #[test]
    fn changing_the_keyboard_selection_reverses_the_clock_break_animation() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<NextState<AppState>>()
            .init_resource::<MenuSelection>()
            .init_resource::<ClockBreakAnimation>()
            .add_message::<AppExit>()
            .add_systems(Update, menu_input);

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ArrowDown);
        app.update();

        assert_eq!(app.world().resource::<MenuSelection>().index, 1);
        assert!(app.world().resource::<ClockBreakAnimation>().reversing);
    }
}
