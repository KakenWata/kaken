use bevy::app::AppExit;
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use std::path::Path;

use crate::AppState;

pub struct StartMenuPlugin;

impl Plugin for StartMenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::StartMenu), setup_start_menu)
            .add_systems(
                Update,
                (menu_buttons, settings_back_button).run_if(in_state(AppState::StartMenu)),
            )
            .add_systems(OnExit(AppState::StartMenu), cleanup_start_menu);
    }
}

#[derive(Component)]
struct StartMenuRoot;

#[derive(Component)]
struct StartMenuWorld;

#[derive(Component)]
struct MainMenuPanel;

#[derive(Component)]
struct StartButton;

#[derive(Component)]
struct SettingsButton;

#[derive(Component)]
struct CloseButton;

#[derive(Component)]
struct SettingsPanel;

#[derive(Component)]
struct SettingsBackButton;

const MENU_CLOCK_MODEL: &str = "3d/clock/CLOCK.glb";
const MENU_FALLBACK_MODEL: &str = "3d/tent-blockbench/source/model.gltf";
fn setup_start_menu(mut commands: Commands, asset_server: Res<AssetServer>) {
    let menu_model_path = if Path::new("assets").join(MENU_CLOCK_MODEL).exists() {
        MENU_CLOCK_MODEL
    } else {
        MENU_FALLBACK_MODEL
    };

    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.75, 0.8, 0.9),
        brightness: 120.0,
        ..default()
    });

    commands.spawn((
        StartMenuRoot,
        StartMenuWorld,
        Camera3d::default(),
        Transform::from_xyz(0.0, 2.0, 7.0).looking_at(Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
    ));
    commands.spawn((
        StartMenuRoot,
        StartMenuWorld,
        DirectionalLight {
            illuminance: 12000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(2.8, 4.5, 3.2).looking_at(Vec3::new(0.0, 0.9, 0.0), Vec3::Y),
    ));
    commands.spawn((
        StartMenuRoot,
        StartMenuWorld,
        PointLight {
            intensity: 18000.0,
            range: 14.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(-2.2, 1.8, 2.8),
    ));
    commands.spawn((
        StartMenuRoot,
        StartMenuWorld,
        PointLight {
            intensity: 9000.0,
            range: 12.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(2.0, 1.2, -2.4),
    ));
    commands.spawn((
        StartMenuRoot,
        StartMenuWorld,
        SceneRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(menu_model_path))),
        Transform {
            translation: Vec3::new(4.0, 2.0, 0.0),
            rotation: Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            scale: Vec3::splat(8.5),
            ..default()
        },
    ));

    commands
        .spawn((
            StartMenuRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::all(Val::Px(24.0)),
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn((
                MainMenuPanel,
                Node {
                    width: Val::Px(420.0),
                    height: Val::Px(320.0),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(16.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BorderColor::all(Color::srgb(0.4, 0.4, 0.5)),
                BackgroundColor(Color::srgba(0.08, 0.08, 0.12, 0.88)),
                children![
                    (
                        Text::new("Physics Test"),
                        TextFont {
                            font_size: 42.0,
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ),
                    menu_button::<StartButton>("Start"),
                    menu_button::<SettingsButton>("Settings"),
                    menu_button::<CloseButton>("Close"),
                ],
            ));
        });

    commands
        .spawn((
            StartMenuRoot,
            SettingsPanel,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(420.0),
                height: Val::Px(240.0),
                left: Val::Percent(50.0),
                top: Val::Percent(50.0),
                margin: UiRect::all(Val::Px(-210.0)),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceEvenly,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BorderColor::all(Color::srgb(0.45, 0.45, 0.6)),
            BackgroundColor(Color::srgba(0.06, 0.06, 0.1, 0.95)),
        ))
        .with_child((
            Text::new("Settings (WIP)"),
            TextFont {
                font_size: 32.0,
                ..default()
            },
            TextColor(Color::WHITE),
        ))
        .with_child((
            Text::new("Add settings items here"),
            TextFont {
                font_size: 20.0,
                ..default()
            },
            TextColor(Color::srgb(0.8, 0.8, 0.9)),
        ))
        .with_child(menu_button::<SettingsBackButton>("Home"));
}

fn menu_button<T: DefaultMarker>(label: &str) -> impl Bundle {
    (
        T::default_marker(),
        Button,
        Node {
            width: Val::Px(220.0),
            height: Val::Px(52.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
        children![(
            Text::new(label),
            TextFont {
                font_size: 26.0,
                ..default()
            },
            TextColor(Color::WHITE),
        )],
    )
}

fn menu_buttons(
    mut next_state: ResMut<NextState<AppState>>,
    mut app_exit: MessageWriter<AppExit>,
    mut visibility_queries: ParamSet<(
        Query<&mut Visibility, With<SettingsPanel>>,
        Query<&mut Visibility, With<MainMenuPanel>>,
    )>,
    mut buttons: Query<
        (
            &Interaction,
            &mut BackgroundColor,
            Option<&StartButton>,
            Option<&SettingsButton>,
            Option<&CloseButton>,
        ),
        (With<Button>, Changed<Interaction>),
    >,
) {
    for (interaction, mut color, start, settings, close) in &mut buttons {
        match *interaction {
            Interaction::Pressed => {
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
                if start.is_some() {
                    next_state.set(AppState::InGame);
                } else if settings.is_some() {
                    if let Ok(mut visibility) = visibility_queries.p0().single_mut() {
                        *visibility = Visibility::Inherited;
                    }
                    if let Ok(mut visibility) = visibility_queries.p1().single_mut() {
                        *visibility = Visibility::Hidden;
                    }
                } else if close.is_some() {
                    app_exit.write(AppExit::Success);
                }
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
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
                *color = BackgroundColor(Color::srgb(0.14, 0.5, 0.2));
                if let Ok(mut visibility) = visibility_queries.p0().single_mut() {
                    *visibility = Visibility::Hidden;
                }
                if let Ok(mut visibility) = visibility_queries.p1().single_mut() {
                    *visibility = Visibility::Inherited;
                }
            }
            Interaction::Hovered => *color = BackgroundColor(Color::srgb(0.28, 0.28, 0.4)),
            Interaction::None => *color = BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
        }
    }
}

fn cleanup_start_menu(mut commands: Commands, roots: Query<Entity, With<StartMenuRoot>>) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

trait DefaultMarker: Component {
    fn default_marker() -> Self;
}

impl DefaultMarker for StartButton {
    fn default_marker() -> Self {
        Self
    }
}
impl DefaultMarker for SettingsButton {
    fn default_marker() -> Self {
        Self
    }
}
impl DefaultMarker for CloseButton {
    fn default_marker() -> Self {
        Self
    }
}
impl DefaultMarker for SettingsBackButton {
    fn default_marker() -> Self {
        Self
    }
}
