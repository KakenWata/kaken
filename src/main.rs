use avian3d::prelude::*;
use bevy::app::AppExit;
use bevy::gltf::GltfAssetLabel;
use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
use bevy::window::CursorGrabMode;
use bevy::window::CursorOptions;
use bevy::window::PrimaryWindow;
use bevy_embedded_assets::{EmbeddedAssetPlugin, PluginMode};

const MOVE_SPEED: f32 = 8.0;
const JUMP_SPEED: f32 = 6.0;
const MOUSE_SENSITIVITY: f32 = 0.002;
const PLAYER_HEIGHT: f32 = 1.0;
const INITIAL_PITCH: f32 = -0.25;
const TPS_CAMERA_OFFSET: Vec3 = Vec3::new(0.0, 2.2, 6.0);

fn main() {
    App::new()
        .add_plugins((
            EmbeddedAssetPlugin {
                mode: PluginMode::ReplaceDefault,
            },
            DefaultPlugins,
        ))
        .add_plugins(PhysicsPlugins::default())
        .insert_resource(PauseMenuState::default())
        .add_systems(
            Startup,
            (setup, setup_pause_menu, maximize_window_on_startup),
        )
        .add_systems(
            Update,
            (
                toggle_pause_menu,
                pause_menu_buttons,
                grab_cursor_on_start,
                (player_look, player_move, update_third_person_camera).chain(),
            ),
        )
        .run();
}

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
struct QuitButton;

const TENT_GLTF: &str = "3d/tent-blockbench/source/model.gltf";

fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Ground
    commands.spawn((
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

    // Cube
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.0, 1.0, 1.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.8, 0.8, 0.8),
            metallic: 0.2,
            perceptual_roughness: 0.4,
            ..default()
        })),
        Transform::from_xyz(0.0, 0.0, 5.0),
        RigidBody::Dynamic, // movable
        Collider::cuboid(0.5, 1.0, 0.5),
    ));

    // glTF Tent
    commands.spawn((
        SceneRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(TENT_GLTF))),
        Transform::from_xyz(1.2, 0.0, 5.0),
    ));

    // Light
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.6, 0.7, 1.0),
        brightness: 100.0,
        ..default()
    });

    // Directional Light
    commands.spawn((
        DirectionalLight {
            illuminance: 10000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(5.0, 8.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Background color
    commands.insert_resource(ClearColor(Color::srgb(0.5, 0.7, 1.0)));

    // Player
    commands.spawn((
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
        ThirdPersonCamera,
        Camera3d::default(),
        Transform::from_xyz(0.0, PLAYER_HEIGHT + 2.2, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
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

fn maximize_window_on_startup(mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    if let Ok(mut window) = windows.single_mut() {
        window.set_maximized(true);
    }
}

fn setup_pause_menu(mut commands: Commands) {
    commands
        .spawn((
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
            QuitButton,
            Button,
            Node {
                width: Val::Px(160.0),
                height: Val::Px(50.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.75, 0.2, 0.2)),
        ))
        .with_child((
            Text::new("Quit"),
            TextFont {
                font_size: 26.0,
                ..default()
            },
            TextColor(Color::WHITE),
        ));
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
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<QuitButton>, With<Button>),
    >,
    mut app_exit: MessageWriter<AppExit>,
) {
    if !pause_menu.open {
        return;
    }

    for (interaction, mut color) in &mut button_query {
        match *interaction {
            Interaction::Pressed => {
                *color = BackgroundColor(Color::srgb(0.55, 0.15, 0.15));
                app_exit.write(AppExit::Success);
            }
            Interaction::Hovered => {
                *color = BackgroundColor(Color::srgb(0.85, 0.25, 0.25));
            }
            Interaction::None => {
                *color = BackgroundColor(Color::srgb(0.75, 0.2, 0.2));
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

        velocity.x = move_dir.x * MOVE_SPEED;
        velocity.z = move_dir.z * MOVE_SPEED;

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
