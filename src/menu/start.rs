use super::settings::{
    SettingsBackButton, SettingsPanel, SettingsReturnMenu, ambient_brightness_stepper_buttons,
    collider_debug_toggle_button, color_strength_stepper_buttons, cooldown_debug_toggle_button,
    create_settings_panel, credit_readme_button, flame_method_cycle_button, fov_stepper_buttons,
    fps_toggle_button, fullscreen_toggle_button, ik_debug_toggle_button, keybind_buttons,
    keybind_capture, mouse_sensitivity_stepper_buttons, player_position_toggle_button,
    quality_cycle_button, ray_debug_toggle_button, readme_close_button, scroll_developer_tab,
    settings_reset_button, settings_save_button, settings_tab_buttons, settings_toggle_button,
    sync_ambient_brightness_label, sync_collider_debug_label, sync_flame_method_label,
    sync_generic_toggle_labels, sync_settings_ui_labels, sync_volume_sliders,
    terrain_colors_toggle_button, update_settings_content, volume_slider_interaction,
};
use crate::gameplay::Difficulty;
use crate::gameplay::MENU_BTN_SELECTED_TEXTURE;
use crate::gameplay::sound::{SoundAssets, SoundSettings, play_ui_menu_back, play_ui_menu_decide};
use crate::menu::leaderboard::{self, LeaderboardPanel};
use crate::{AppState, UiFont};
use bevy::app::AppExit;
use bevy::prelude::*;

const CLOCK_GLB: &str = "3d/clock.glb";
const MENU_ITEM_COUNT: usize = 4;
// 時計は+Xを向いている。このヨー角で+Z方向のカメラへ向ける。
const CLOCK_FACE_YAW_RADIANS: f32 = -std::f32::consts::FRAC_PI_2;
const CLOCK_POSITION: Vec3 = Vec3::new(-4.4, -3.0, 0.0);
const CLOCK_SCALE: f32 = 3.0;
const HAND_ROTATION_OFFSET_DEGREES: f32 = 0.0;
const HAND_SELECTION_ANGLES_DEGREES: [f32; MENU_ITEM_COUNT] = [31.5, 59.0, 88.0, 117.0];
const HAND_ROTATION_EXTRA_TURNS: f32 = 0.0;
const HAND_ROTATION_DURATION_SECONDS: f32 = 0.3;
// 歯車メッシュはローカルY軸を中心に回転する。-1.0で回転を逆転する。
const GEAR_ROTATION_RADIANS_PER_SECOND: f32 = 0.35;
const GEAR_ROTATION_DIRECTION: f32 = -1.0;
const MENU_CAMERA_POSITION: Vec3 = Vec3::new(0.0, 0.0, 12.0);

const KEY_LIGHT_COLOR: Color = Color::WHITE;

/// タイトルの3Dカメラ用トーンマッピング。
/// ゲーム内カメラ（gameplay/camera.rs）と同じ設定を共有する。
fn menu_tonemapping() -> bevy::core_pipeline::tonemapping::Tonemapping {
    use bevy::core_pipeline::tonemapping::Tonemapping;
    if crate::gameplay::BLENDER_AGX_TONEMAPPING {
        Tonemapping::AgX
    } else {
        Tonemapping::TonyMcMapface
    }
}

/// 時計／ロゴに合わせたモノクロ金属調。選択時は象牙色、非選択は鈍いグレー。
// 選択中テキスト：白プレート上で読める黒。
const MENU_TEXT_SELECTED: Color = Color::srgb(0.05, 0.05, 0.06);
const MENU_TEXT_IDLE: Color = Color::srgba(0.42, 0.46, 0.52, 0.92);
const MENU_TEXT_HOVER: Color = Color::srgb(0.78, 0.82, 0.88);
const SUBTLE: Color = Color::srgba(0.38, 0.42, 0.48, 0.9);
const DIFF_SELECTED: Color = Color::srgb(0.02, 0.02, 0.03);
const DIFF_IDLE: Color = Color::srgba(0.05, 0.05, 0.06, 0.88);
const DIFF_FRAME: Color = Color::srgba(0.55, 0.6, 0.68, 0.35);
const DIFF_FRAME_SELECTED: Color = Color::BLACK;
const MENU_BUTTON_BACKGROUND: Color = Color::NONE;

// 白いホーム背景でも見える、黒系の記録プレート配色。
const RANKING_FRAME_IDLE: Color = Color::srgba(0.12, 0.15, 0.20, 0.78);
const RANKING_FRAME_HOVER: Color = Color::srgb(0.05, 0.08, 0.12);
const RANKING_FRAME_SELECTED: Color = Color::BLACK;
const RANKING_BG_IDLE: Color = Color::srgba(0.99, 0.99, 1.0, 0.78);
const RANKING_BG_HOVER: Color = Color::srgba(0.91, 0.94, 0.97, 0.95);
const RANKING_BG_SELECTED: Color = Color::srgba(0.06, 0.08, 0.12, 0.96);
const RANKING_TEXT_IDLE: Color = Color::srgb(0.20, 0.24, 0.30);
const RANKING_TEXT_HOVER: Color = Color::srgb(0.08, 0.12, 0.18);
const RANKING_TEXT_SELECTED: Color = Color::srgb(0.97, 0.98, 1.0);
const RANKING_ORNAMENT_IDLE: Color = Color::srgba(0.16, 0.20, 0.28, 0.90);
const RANKING_ORNAMENT_HOVER: Color = Color::srgb(0.05, 0.08, 0.12);
const RANKING_ORNAMENT_SELECTED: Color = Color::srgb(0.84, 0.90, 0.96);

pub struct StartMenuPlugin;

impl Plugin for StartMenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MenuSelection>()
            .init_resource::<Difficulty>()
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
                        flame_method_cycle_button,
                        ambient_brightness_stepper_buttons,
                        color_strength_stepper_buttons,
                        sync_ambient_brightness_label,
                        sync_collider_debug_label,
                        sync_generic_toggle_labels,
                        sync_flame_method_label,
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
            .add_systems(
                Update,
                leaderboard::handle_buttons
                    .before(menu_input)
                    .before(leaderboard::LeaderboardTabSyncSet)
                    .run_if(in_state(AppState::StartMenu)),
            )
            .add_systems(
                Update,
                (
                    leaderboard::sync_tab_view.in_set(leaderboard::LeaderboardTabSyncSet),
                    leaderboard::animate_panel,
                    leaderboard::update_row_hover,
                    leaderboard::request_online_on_open,
                    leaderboard::online::poll_online_leaderboard,
                    leaderboard::refresh_leaderboard_lists,
                    crate::menu::name_entry::update_name_entry,
                )
                    .run_if(in_state(AppState::StartMenu)),
            )
            // システムタプルの上限（20）対策で難易度UIとRANKING装飾は別登録にする。
            .add_systems(
                Update,
                (
                    difficulty_button_input,
                    update_difficulty_buttons,
                    update_ranking_menu_button,
                )
                    .run_if(in_state(AppState::StartMenu)),
            )
            .add_systems(OnExit(AppState::StartMenu), cleanup_start_menu);
    }
}

#[derive(Component)]
pub(crate) struct StartMenuRoot;

#[derive(Component)]
struct MainMenuPanel;

#[derive(Component)]
struct MainMenuButton {
    index: usize,
}

/// 選択中ボタンの背後プレート（金属枠アセット）。
#[derive(Component)]
struct MenuSelectPlate;

/// メインメニューボタン上のラベル文字。
#[derive(Component)]
struct MenuButtonLabel;

/// 難易度選択ボタン（EASY / NORMAL / HARD）。
#[derive(Component, Clone, Copy)]
struct DifficultyButton {
    level: Difficulty,
}

/// RANKING 専用ボタン。メインメニュー項目とは別デザインの
/// 「記録装置」プレート。`MainMenuButton{index}` を併記して
/// 既存の選択・入力系をそのまま利用する。
#[derive(Component)]
struct RankingMenuButton;

/// RANKING プレート内の文字ラベル。
#[derive(Component)]
struct RankingMenuLabel;

/// RANKING プレートの装飾要素（メダル・時計文字盤）。
/// 選択状態に合わせて色を更新する。
#[derive(Component)]
struct RankingOrnament;

/// 難易度の切り替え順。
const DIFFICULTY_ORDER: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];

/// 難易度を `dir` 分だけ巡回させる（dir: -1=前, +1=次）。
fn cycle_difficulty(difficulty: &mut Difficulty, dir: i32) {
    let current = DIFFICULTY_ORDER
        .iter()
        .position(|level| *level == *difficulty)
        .unwrap_or(1);
    let len = DIFFICULTY_ORDER.len() as i32;
    let next = (current as i32 + dir).rem_euclid(len) as usize;
    *difficulty = DIFFICULTY_ORDER[next];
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
) {
    *selection = MenuSelection::default();

    let clock_rotation = Quat::from_rotation_y(CLOCK_FACE_YAW_RADIANS);

    commands.spawn((
        StartMenuRoot,
        Camera3d::default(),
        Camera::default(),
        // ゲーム内カメラと同じトーンマッピングに揃える
        // （constants::BLENDER_AGX_TONEMAPPING で切替可能）。
        menu_tonemapping(),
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
            // メニューでは影を一切落とさない（時計まわりの影を消す要件）。
            shadow_maps_enabled: false,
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
            shadow_maps_enabled: false,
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
            // メニューでは影を一切落とさない（時計まわりの影を消す要件）。
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(-4.0, -2.0, 3.0),
    ));

    commands.spawn((
        StartMenuRoot,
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
                        row_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|buttons| {
                        // START / CONFIG / QUIT は従来デザインのまま。
                        // RANKING はこの列には含めず、下で独立プレートとして spawn する。
                        for (index, label) in ["START", "CONFIG", "QUIT"]
                            .into_iter()
                            .enumerate()
                        {
                            buttons
                                .spawn((
                                    MainMenuButton { index },
                                    Button,
                                    Node {
                                        width: Val::Px(260.0),
                                        height: Val::Px(64.0),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BackgroundColor(MENU_BUTTON_BACKGROUND),
                                ))
                                .with_children(|button| {
                                    // 選択プレート（背面）。選択時のみ可視化。
                                    button.spawn((
                                        MenuSelectPlate,
                                        ImageNode {
                                            image: asset_server.load(MENU_BTN_SELECTED_TEXTURE),
                                            // 白プレートを黒のアンダーライン／横棒に。
                                            color: Color::srgb(0.02, 0.02, 0.03),
                                            ..default()
                                        },
                                        Node {
                                            position_type: PositionType::Absolute,
                                            left: Val::Px(0.0),
                                            top: Val::Px(0.0),
                                            width: Val::Percent(100.0),
                                            height: Val::Percent(100.0),
                                            ..default()
                                        },
                                        Visibility::Hidden,
                                    ));
                                    button.spawn((
                                        MenuButtonLabel,
                                        Text::new(label),
                                        TextFont {
                                            font: FontSource::Handle(ui_font.0.clone()),
                                            font_size: FontSize::Px(26.0),
                                            ..default()
                                        },
                                        TextColor(MENU_TEXT_IDLE),
                                        // プレート下線と被らないよう少し上へ。
                                        Node {
                                            margin: UiRect::bottom(Val::Px(8.0)),
                                            ..default()
                                        },
                                    ));
                                    // プレート側に下線があるので追加バーは出さない。
                                });
                        }

                        // RANKING: メインメニューとは別デザインの
                        // 「記録装置」プレート。QUIT から十分な余白を取り、
                        // 左にメダル装飾・中央に文字・右に時計文字盤モチーフ。
                        buttons
                            .spawn((
                                MainMenuButton { index: 3 },
                                RankingMenuButton,
                                Button,
                                Node {
                                    width: Val::Px(320.0),
                                    height: Val::Px(56.0),
                                    flex_direction: FlexDirection::Row,
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(16.0),
                                    padding: UiRect::horizontal(Val::Px(20.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    margin: UiRect::top(Val::Px(30.0)),
                                    ..default()
                                },
                                BorderColor::all(RANKING_FRAME_IDLE),
                                BackgroundColor(RANKING_BG_IDLE),
                            ))
                            .with_children(|plate| {
                                // 左: 順位メダル（リング＋中のドット）。
                                plate
                                    .spawn((
                                        RankingOrnament,
                                        Node {
                                            width: Val::Px(22.0),
                                            height: Val::Px(22.0),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            border: UiRect::all(Val::Px(1.0)),
                                            border_radius: BorderRadius::all(
                                                Val::Percent(50.0),
                                            ),
                                            ..default()
                                        },
                                        BorderColor::all(RANKING_ORNAMENT_IDLE),
                                        BackgroundColor(Color::NONE),
                                    ))
                                    .with_child((
                                        RankingOrnament,
                                        Node {
                                            width: Val::Px(8.0),
                                            height: Val::Px(8.0),
                                            border_radius: BorderRadius::all(
                                                Val::Percent(50.0),
                                            ),
                                            ..default()
                                        },
                                        BorderColor::all(Color::NONE),
                                        BackgroundColor(RANKING_ORNAMENT_IDLE),
                                    ));

                                // 中央: RANKING 文字。
                                plate.spawn((
                                    RankingMenuLabel,
                                    Text::new("RANKING"),
                                    TextFont {
                                        font: FontSource::Handle(ui_font.0.clone()),
                                        font_size: FontSize::Px(24.0),
                                        ..default()
                                    },
                                    TextColor(RANKING_TEXT_IDLE),
                                ));

                                // 右: 時計文字盤モチーフ（円輪郭＋十字の針）。
                                plate
                                    .spawn((
                                        RankingOrnament,
                                        Node {
                                            width: Val::Px(18.0),
                                            height: Val::Px(18.0),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            border: UiRect::all(Val::Px(1.0)),
                                            border_radius: BorderRadius::all(
                                                Val::Percent(50.0),
                                            ),
                                            ..default()
                                        },
                                        BorderColor::all(RANKING_ORNAMENT_IDLE),
                                        BackgroundColor(Color::NONE),
                                    ))
                                    .with_children(|dial| {
                                        // 縦の針。
                                        dial.spawn((
                                            RankingOrnament,
                                            Node {
                                                position_type: PositionType::Absolute,
                                                left: Val::Percent(50.0),
                                                top: Val::Px(2.0),
                                                width: Val::Px(1.0),
                                                height: Val::Px(7.0),
                                                margin: UiRect::left(Val::Px(-0.5)),
                                                ..default()
                                            },
                                            BorderColor::all(Color::NONE),
                                            BackgroundColor(RANKING_ORNAMENT_IDLE),
                                        ));
                                        // 横の針。
                                        dial.spawn((
                                            RankingOrnament,
                                            Node {
                                                position_type: PositionType::Absolute,
                                                left: Val::Px(2.0),
                                                top: Val::Percent(50.0),
                                                width: Val::Px(7.0),
                                                height: Val::Px(1.0),
                                                margin: UiRect::top(Val::Px(-0.5)),
                                                ..default()
                                            },
                                            BorderColor::all(Color::NONE),
                                            BackgroundColor(RANKING_ORNAMENT_IDLE),
                                        ));
                                    });
                            });
                    });

                    // 難易度選択：セグメント風の枠で EASY / NORMAL / HARD。
                    // RANKING プレートとの間に余白を取り、別グループに見せる。
                    menu.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(8.0),
                        margin: UiRect::top(Val::Px(22.0)),
                        ..default()
                    })
                    .with_children(|block| {
                        block.spawn((
                            Text::new("DIFFICULTY"),
                            TextFont {
                                font: FontSource::Handle(ui_font.0.clone()),
                                font_size: FontSize::Px(11.0),
                                ..default()
                            },
                            TextColor(SUBTLE),
                        ));
                        block
                            .spawn((
                                Node {
                                    flex_direction: FlexDirection::Row,
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(2.0),
                                    padding: UiRect::all(Val::Px(3.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    ..default()
                                },
                                BorderColor::all(DIFF_FRAME),
                                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.18)),
                            ))
                            .with_children(|row| {
                                for level in DIFFICULTY_ORDER {
                                    row.spawn((
                                        DifficultyButton { level },
                                        Button,
                                        Node {
                                            width: Val::Px(78.0),
                                            height: Val::Px(28.0),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            border: UiRect::all(Val::Px(2.0)),
                                            ..default()
                                        },
                                        BorderColor::all(Color::NONE),
                                        BackgroundColor(MENU_BUTTON_BACKGROUND),
                                    ))
                                    .with_children(|button| {
                                        button.spawn((
                                            MenuButtonLabel,
                                            Text::new(level.label()),
                                            TextFont {
                                                font: FontSource::Handle(ui_font.0.clone()),
                                                font_size: FontSize::Px(12.0),
                                                ..default()
                                            },
                                            TextColor(DIFF_IDLE),
                                        ));
                                    });
                                }
                            });
                    });

                    menu.spawn((
                        Text::new("W / S  ·  ENTER"),
                        TextFont {
                            font: FontSource::Handle(ui_font.0.clone()),
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(SUBTLE),
                        TextLayout::justify(Justify::Center),
                        Node {
                            margin: UiRect::top(Val::Px(6.0)),
                            ..default()
                        },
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
        .with_children(|parent| {
            create_settings_panel(parent, &ui_font);
            leaderboard::spawn_panel(parent, &ui_font, &leaderboard::load(), true);
        });
}

fn menu_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut selection: ResMut<MenuSelection>,
    mut difficulty: ResMut<Difficulty>,
    mut next_state: ResMut<NextState<AppState>>,
    mut app_exit: MessageWriter<AppExit>,
    mut menu_buttons: Query<(&Interaction, &MainMenuButton), Changed<Interaction>>,
    mut visibility_queries: ParamSet<(
        Query<&mut Visibility, With<SettingsPanel>>,
        Query<&mut Visibility, With<MainMenuPanel>>,
        Query<&mut Visibility, With<LeaderboardPanel>>,
    )>,
    sound_assets: Option<Res<SoundAssets>>,
    sound_settings: Option<Res<SoundSettings>>,
    audio: Option<Res<bevy_kira_audio::Audio>>,
) {
    let leaderboard_open = visibility_queries
        .p2()
        .iter_mut()
        .any(|visibility| *visibility != Visibility::Hidden);
    if leaderboard_open {
        if keyboard.just_pressed(KeyCode::Escape) {
            leaderboard::close(&mut visibility_queries.p2());
        }
        return;
    }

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

    // START を選択中は ←/→（A/D）で難易度を切り替えられる。
    if selection.index == 0 {
        if keyboard.just_pressed(KeyCode::ArrowLeft) || keyboard.just_pressed(KeyCode::KeyA) {
            cycle_difficulty(&mut difficulty, -1);
        } else if keyboard.just_pressed(KeyCode::ArrowRight) || keyboard.just_pressed(KeyCode::KeyD)
        {
            cycle_difficulty(&mut difficulty, 1);
        }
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
            // index 2 = QUIT（終了）、index 3 = RANKING（ランキング表示）。
            2 => {
                app_exit.write(AppExit::Success);
            }
            3 => {
                for mut visibility in &mut visibility_queries.p2() {
                    *visibility = Visibility::Inherited;
                }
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
    if let (Some(assets), Some(settings), Some(audio)) = (
        sound_assets.as_ref(),
        sound_settings.as_ref(),
        audio.as_ref(),
    ) {
        play_ui_menu_decide(assets, settings, audio);
    }
}

/// 難易度ボタンのクリックを `Difficulty` リソースへ反映する。
fn difficulty_button_input(
    mut buttons: Query<(&Interaction, &DifficultyButton), Changed<Interaction>>,
    mut difficulty: ResMut<Difficulty>,
    sound_assets: Option<Res<SoundAssets>>,
    sound_settings: Option<Res<SoundSettings>>,
    audio: Option<Res<bevy_kira_audio::Audio>>,
) {
    for (interaction, button) in &mut buttons {
        if *interaction == Interaction::Pressed {
            *difficulty = button.level;
            play_menu_decide(&sound_assets, &sound_settings, &audio);
        }
    }
}

/// 難易度ボタンの選択状態を枠＋文字色で表示する。
fn update_difficulty_buttons(
    difficulty: Res<Difficulty>,
    mut buttons: Query<(
        &DifficultyButton,
        &Children,
        &mut BorderColor,
        &mut BackgroundColor,
    )>,
    mut labels: Query<&mut TextColor, With<MenuButtonLabel>>,
) {
    for (button, children, mut border, mut bg) in &mut buttons {
        let selected = button.level == *difficulty;
        *border = BorderColor::all(if selected {
            DIFF_FRAME_SELECTED
        } else {
            Color::NONE
        });
        *bg = BackgroundColor(if selected {
            Color::srgba(1.0, 1.0, 1.0, 0.1)
        } else {
            Color::NONE
        });
        for child in children {
            if let Ok(mut color) = labels.get_mut(*child) {
                color.0 = if selected { DIFF_SELECTED } else { DIFF_IDLE };
            }
        }
    }
}

fn update_main_menu_buttons(
    selection: Res<MenuSelection>,
    buttons: Query<(&MainMenuButton, &Children, &Interaction)>,
    mut plates: Query<&mut Visibility, With<MenuSelectPlate>>,
    mut labels: Query<&mut TextColor, With<MenuButtonLabel>>,
) {
    for (button, children, interaction) in &buttons {
        let selected = button.index == selection.index;
        let hovered = matches!(*interaction, Interaction::Hovered) && !selected;
        for child in children {
            if let Ok(mut visibility) = plates.get_mut(*child) {
                *visibility = if selected {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
            if let Ok(mut color) = labels.get_mut(*child) {
                color.0 = if selected {
                    MENU_TEXT_SELECTED
                } else if hovered {
                    MENU_TEXT_HOVER
                } else {
                    MENU_TEXT_IDLE
                };
            }
        }
    }
}

/// RANKING プレート専用の状態反映。
/// メインメニューの黒プレート方式ではなく、銀系の枠・背景・文字・
/// 装飾を Idle/Hover/Selected で切り替える。
fn update_ranking_menu_button(
    selection: Res<MenuSelection>,
    children_query: Query<&Children>,
    mut buttons: Query<
        (
            &RankingMenuButton,
            &MainMenuButton,
            &Interaction,
            &mut BorderColor,
            &mut BackgroundColor,
            &Children,
        ),
    >,
    mut labels: Query<&mut TextColor, With<RankingMenuLabel>>,
    mut ornaments: Query<
        (&mut BorderColor, Option<&mut BackgroundColor>),
        (With<RankingOrnament>, Without<MainMenuButton>),
    >,
) {
    for (_ranking, menu_button, interaction, mut frame, mut bg, children) in &mut buttons {
        let selected = menu_button.index == selection.index;
        let hovered = matches!(*interaction, Interaction::Hovered) && !selected;

        *frame = BorderColor::all(if selected {
            RANKING_FRAME_SELECTED
        } else if hovered {
            RANKING_FRAME_HOVER
        } else {
            RANKING_FRAME_IDLE
        });
        *bg = BackgroundColor(if selected {
            RANKING_BG_SELECTED
        } else if hovered {
            RANKING_BG_HOVER
        } else {
            RANKING_BG_IDLE
        });

        let label_color = if selected {
            RANKING_TEXT_SELECTED
        } else if hovered {
            RANKING_TEXT_HOVER
        } else {
            RANKING_TEXT_IDLE
        };
        let ornament_color = if selected {
            RANKING_ORNAMENT_SELECTED
        } else if hovered {
            RANKING_ORNAMENT_HOVER
        } else {
            RANKING_ORNAMENT_IDLE
        };

        // ラベルと装飾はプレートの子孫（メダル内ドット・針は孫）なので
        // Children を辿って全子孫を集める。
        let mut descendants = Vec::new();
        let mut stack: Vec<Entity> = children.iter().collect();
        while let Some(entity) = stack.pop() {
            descendants.push(entity);
            if let Ok(grandchildren) = children_query.get(entity) {
                stack.extend(grandchildren.iter());
            }
        }
        for entity in descendants {
            if let Ok(mut color) = labels.get_mut(entity) {
                color.0 = label_color;
            }
            if let Ok((mut border, bg_color)) = ornaments.get_mut(entity) {
                *border = BorderColor::all(ornament_color);
                if let Some(mut bg_color) = bg_color {
                    // BackgroundColor を持つ装飾（ドット・針）は塗りつぶし色、
                    // 持たない装飾（リング）は枠線色のみ更新する。
                    // ただし Color::NONE の背景を持つリングに色を入れると
                    // 円が塗りつぶされるため、NONE の場合は触らない。
                    if bg_color.0 != Color::NONE {
                        bg_color.0 = ornament_color;
                    }
                }
            }
        }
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
    // サウンド系リソースはサウンドプラグインなしのテストでも
    // 動くよう Option で受け取る。
    sound_assets: Option<Res<SoundAssets>>,
    sound_settings: Option<Res<SoundSettings>>,
    audio: Option<Res<bevy_kira_audio::Audio>>,
) {
    for (interaction, mut color) in &mut back_button {
        match *interaction {
            Interaction::Pressed => {
                *color = BackgroundColor(Color::srgb(0.1, 0.45, 0.65));
                if let (Some(assets), Some(settings), Some(audio)) = (
                    sound_assets.as_ref(),
                    sound_settings.as_ref(),
                    audio.as_ref(),
                ) {
                    play_ui_menu_back(assets, settings, audio);
                }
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
    fn clicking_the_start_button_starts_the_game() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<NextState<AppState>>()
            .init_resource::<MenuSelection>()
            .init_resource::<Difficulty>()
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
    fn ranking_menu_item_opens_the_leaderboard() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<NextState<AppState>>()
            .init_resource::<MenuSelection>()
            .init_resource::<Difficulty>()
            .add_message::<AppExit>()
            .add_systems(Update, menu_input);
        // RANKING は新レイアウトで index 3（START=0, CONFIG=1, QUIT=2, RANKING=3）。
        app.world_mut().resource_mut::<MenuSelection>().index = 3;
        let panel = app
            .world_mut()
            .spawn((LeaderboardPanel, Visibility::Hidden))
            .id();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Enter);

        app.update();

        assert_eq!(
            app.world().get::<Visibility>(panel),
            Some(&Visibility::Inherited)
        );
    }
}
