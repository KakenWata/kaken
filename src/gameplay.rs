use avian3d::prelude::*;
use bevy::app::AppExit;
use bevy::gltf::GltfAssetLabel;
use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
use bevy::render::render_resource::Face;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::AppState;

const MOVE_SPEED: f32 = 8.0;
const DASH_SPEED: f32 = 14.0;
const JUMP_SPEED: f32 = 6.0;
const MOUSE_SENSITIVITY: f32 = 0.002;
const PLAYER_HEIGHT: f32 = 1.0;
const INITIAL_PITCH: f32 = -0.25;
const TPS_CAMERA_OFFSET: Vec3 = Vec3::new(0.0, 2.2, 6.0);
const SKY_PMREM_EXR: &str = "sky/belfast_sunset_puresky_4k.exr";
const SKY_DOME_ROTATION: Vec3 = Vec3::new(
    std::f32::consts::FRAC_PI_6,
    std::f32::consts::FRAC_PI_6,
    -std::f32::consts::FRAC_PI_3,
);
const TENT_GLTF: &str = "3d/tent-blockbench/source/model.gltf";

pub struct GameplayPlugin;

impl Plugin for GameplayPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsPlugins::default())
            .init_resource::<PauseMenuState>()
            .add_systems(OnEnter(AppState::InGame), (setup_game, setup_pause_menu))
            .add_systems(
                Update,
                (
                    toggle_pause_menu,
                    pause_menu_buttons,
                    grab_cursor_on_start,
                    (player_look, player_move, update_third_person_camera).chain(),
                )
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(OnExit(AppState::InGame), cleanup_gameplay);
    }
}

#[derive(Component)]
struct GameplayEntity;

#[derive(Component)]
struct Player;

#[derive(Component)]
struct ThirdPersonCamera;

#[derive(Component)]
struct LookAngles {
    yaw: f32,
    pitch: f32,
}

#[derive(Resource, Default)]
struct PauseMenuState {
    open: bool,
}

#[derive(Component)]
struct PauseMenuRoot;

#[derive(Component)]
struct PauseQuitButton;

#[derive(Component)]
struct PauseHomeButton;

fn setup_game(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut pause_menu: ResMut<PauseMenuState>,
) {
    pause_menu.open = false;

    commands.spawn((
        GameplayEntity,
        Mesh3d(meshes.add(Cuboid::new(20.0, 0.1, 20.0))),
        Transform::from_xyz(0.0, 0.0, 0.0),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.3, 0.1, 0.3),
            perceptual_roughness: 0.9,
            ..default()
        })),
        RigidBody::Static,
        Collider::cuboid(20.0, 0.1, 20.0),
    ));

    commands.spawn((
        GameplayEntity,
        Mesh3d(meshes.add(Cuboid::new(1.0, 1.0, 1.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.8, 0.8, 0.8),
            metallic: 0.2,
            perceptual_roughness: 0.4,
            ..default()
        })),
        Transform::from_xyz(0.0, 0.0, 5.0),
        RigidBody::Dynamic,
        Collider::cuboid(0.5, 1.0, 0.5),
    ));

    commands.spawn((
        GameplayEntity,
        SceneRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(TENT_GLTF))),
        Transform::from_xyz(1.2, 0.0, 5.0),
    ));

    let sky_texture: Handle<Image> = asset_server.load(SKY_PMREM_EXR);
    commands.spawn((
        GameplayEntity,
        Mesh3d(meshes.add(Sphere::new(800.0).mesh().uv(64, 32))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(sky_texture),
            unlit: true,
            cull_mode: Some(Face::Front),
            ..default()
        })),
        Transform::from_rotation(Quat::from_euler(
            EulerRot::XYZ,
            SKY_DOME_ROTATION.x,
            SKY_DOME_ROTATION.y,
            SKY_DOME_ROTATION.z,
        )),
    ));

    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.6, 0.7, 1.0),
        brightness: 100.0,
        ..default()
    });
    commands.insert_resource(ClearColor(Color::srgb(0.5, 0.7, 1.0)));

    commands.spawn((
        GameplayEntity,
        DirectionalLight {
            illuminance: 10000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(5.0, 8.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    commands.spawn((
        GameplayEntity,
        Player,
        LookAngles {
            yaw: 0.0,
            pitch: INITIAL_PITCH,
        },
        Transform::from_xyz(0.0, PLAYER_HEIGHT + 0.5, 5.0)
            .looking_at(Vec3::new(0.0, 0.5, 0.0), Vec3::Y),
        Mesh3d(meshes.add(Cuboid::new(1.0, 1.0, 1.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.2, 0.6, 1.0),
            ..default()
        })),
        RigidBody::Dynamic,
        Collider::cuboid(0.5, 1.0, 0.5),
        SweptCcd::default(),
        LockedAxes::ROTATION_LOCKED,
        LinearVelocity::ZERO,
        AngularVelocity::ZERO,
        Visibility::Visible,
    ));

    commands.spawn((
        GameplayEntity,
        ThirdPersonCamera,
        Camera3d::default(),
        Transform::from_xyz(0.0, PLAYER_HEIGHT + 2.2, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn setup_pause_menu(mut commands: Commands) {
    commands
        .spawn((
            GameplayEntity,
            PauseMenuRoot,
            Visibility::Hidden,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
        ))
        .with_child((
            Node {
                width: Val::Px(220.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(12.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            children![
                (
                    PauseHomeButton,
                    Button,
                    Node {
                        width: Val::Px(200.0),
                        height: Val::Px(50.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.2, 0.4, 0.75)),
                    children![(
                        Text::new("Home"),
                        TextFont {
                            font_size: 26.0,
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    )]
                ),
                (
                    PauseQuitButton,
                    Button,
                    Node {
                        width: Val::Px(200.0),
                        height: Val::Px(50.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.75, 0.2, 0.2)),
                    children![(
                        Text::new("Quit"),
                        TextFont {
                            font_size: 26.0,
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    )]
                )
            ],
        ));
}

fn cleanup_gameplay(
    mut commands: Commands,
    entities: Query<Entity, With<GameplayEntity>>,
    mut pause_menu: ResMut<PauseMenuState>,
    mut windows: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    pause_menu.open = false;
    if let Ok(mut cursor) = windows.single_mut() {
        cursor.visible = true;
        cursor.grab_mode = CursorGrabMode::None;
    }
    for entity in &entities {
        commands.entity(entity).despawn();
    }
}

fn grab_cursor_on_start(
    mut windows: Query<&mut CursorOptions, With<PrimaryWindow>>,
    pause_menu: Res<PauseMenuState>,
    mut done: Local<bool>,
) {
    if *done || pause_menu.open {
        return;
    }
    if let Ok(mut cursor_options) = windows.single_mut() {
        cursor_options.visible = false;
        cursor_options.grab_mode = CursorGrabMode::Locked;
        *done = true;
    }
}

fn toggle_pause_menu(
    keys: Res<ButtonInput<KeyCode>>,
    mut pause_menu: ResMut<PauseMenuState>,
    mut menu_query: Query<&mut Visibility, With<PauseMenuRoot>>,
    mut cursor_query: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    if !keys.just_pressed(KeyCode::Escape) {
        return;
    }

    pause_menu.open = !pause_menu.open;

    if let Ok(mut visibility) = menu_query.single_mut() {
        *visibility = if pause_menu.open {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }

    if let Ok(mut cursor_options) = cursor_query.single_mut() {
        if pause_menu.open {
            cursor_options.visible = true;
            cursor_options.grab_mode = CursorGrabMode::None;
        } else {
            cursor_options.visible = false;
            cursor_options.grab_mode = CursorGrabMode::Locked;
        }
    }
}

fn pause_menu_buttons(
    pause_menu: Res<PauseMenuState>,
    mut button_query: Query<
        (
            &Interaction,
            &mut BackgroundColor,
            Option<&PauseHomeButton>,
            Option<&PauseQuitButton>,
        ),
        (
            Changed<Interaction>,
            Or<(With<PauseHomeButton>, With<PauseQuitButton>)>,
            With<Button>,
        ),
    >,
    mut app_exit: MessageWriter<AppExit>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    if !pause_menu.open {
        return;
    }

    for (interaction, mut color, home, quit) in &mut button_query {
        match *interaction {
            Interaction::Pressed => {
                if home.is_some() {
                    *color = BackgroundColor(Color::srgb(0.15, 0.3, 0.55));
                    next_state.set(AppState::StartMenu);
                } else if quit.is_some() {
                    *color = BackgroundColor(Color::srgb(0.55, 0.15, 0.15));
                    app_exit.write(AppExit::Success);
                }
            }
            Interaction::Hovered => {
                if home.is_some() {
                    *color = BackgroundColor(Color::srgb(0.3, 0.5, 0.85));
                } else if quit.is_some() {
                    *color = BackgroundColor(Color::srgb(0.85, 0.25, 0.25));
                }
            }
            Interaction::None => {
                if home.is_some() {
                    *color = BackgroundColor(Color::srgb(0.2, 0.4, 0.75));
                } else if quit.is_some() {
                    *color = BackgroundColor(Color::srgb(0.75, 0.2, 0.2));
                }
            }
        }
    }
}

fn player_look(
    mut mouse_motion_events: MessageReader<MouseMotion>,
    pause_menu: Res<PauseMenuState>,
    mut player_query: Query<(&mut Transform, &mut LookAngles), With<Player>>,
) {
    if pause_menu.open {
        return;
    }

    let mut delta = Vec2::ZERO;
    for event in mouse_motion_events.read() {
        delta += event.delta;
    }
    if delta == Vec2::ZERO {
        return;
    }

    if let Ok((mut player_transform, mut look)) = player_query.single_mut() {
        look.yaw -= delta.x * MOUSE_SENSITIVITY;
        look.pitch = (look.pitch - delta.y * MOUSE_SENSITIVITY).clamp(-1.54, 1.54);
        player_transform.rotation = Quat::from_rotation_y(look.yaw);
    }
}

fn player_move(
    keys: Res<ButtonInput<KeyCode>>,
    pause_menu: Res<PauseMenuState>,
    spatial_query: SpatialQuery,
    mut query: Query<(Entity, &Transform, &mut LinearVelocity), With<Player>>,
) {
    if pause_menu.open {
        return;
    }

    if let Ok((player_entity, transform, mut velocity)) = query.single_mut() {
        let mut input = Vec3::ZERO;
        if keys.pressed(KeyCode::KeyW) {
            input.z -= 1.0;
        }
        if keys.pressed(KeyCode::KeyS) {
            input.z += 1.0;
        }
        if keys.pressed(KeyCode::KeyA) {
            input.x -= 1.0;
        }
        if keys.pressed(KeyCode::KeyD) {
            input.x += 1.0;
        }

        let forward = transform.forward();
        let right = transform.right();
        let move_dir = (forward * -input.z + right * input.x).normalize_or_zero();
        let speed = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
            DASH_SPEED
        } else {
            MOVE_SPEED
        };
        velocity.x = move_dir.x * speed;
        velocity.z = move_dir.z * speed;

        let ray_origin = transform.translation + Vec3::Y * 0.2;
        let ground_check_distance = PLAYER_HEIGHT * 0.6 + 0.4;
        let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);
        let grounded = spatial_query
            .cast_ray(
                ray_origin,
                Dir3::NEG_Y,
                ground_check_distance,
                true,
                &filter,
            )
            .is_some();

        if grounded && keys.just_pressed(KeyCode::Space) {
            velocity.y = JUMP_SPEED;
        }
    }
}

fn update_third_person_camera(
    player_query: Query<(&Transform, &LookAngles), With<Player>>,
    mut camera_query: Query<&mut Transform, (With<ThirdPersonCamera>, Without<Player>)>,
) {
    if let (Ok((player_transform, look)), Ok(mut camera_transform)) =
        (player_query.single(), camera_query.single_mut())
    {
        let yaw_rotation = Quat::from_rotation_y(look.yaw);
        let pitch_rotation = Quat::from_rotation_x(look.pitch * 0.7);
        let camera_offset = yaw_rotation * (pitch_rotation * TPS_CAMERA_OFFSET);

        let focus = player_transform.translation + Vec3::new(0.0, 1.0, 0.0);
        camera_transform.translation = focus + camera_offset;
        camera_transform.look_at(focus, Vec3::Y);
    }
}
