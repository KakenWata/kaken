use bevy::prelude::*;

use super::settings::GameSettings;
use crate::AppState;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_fps_overlay)
            .add_systems(Update, (update_fps_overlay, sync_fps_overlay_visibility))
            .add_systems(OnEnter(AppState::InGame), setup_skill_hud)
            .add_systems(
                Update,
                skill_button_interaction.run_if(in_state(AppState::InGame)),
            )
            .add_systems(OnExit(AppState::InGame), cleanup_skill_hud);
    }
}

// ============================================================================
// FPS Overlay (existing)
// ============================================================================

#[derive(Component)]
struct FpsUiCamera;

#[derive(Component)]
struct FpsOverlayRoot;

#[derive(Component)]
struct FpsOverlayText;

fn setup_fps_overlay(mut commands: Commands, settings: Res<GameSettings>) {
    let visibility = if settings.show_fps {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    commands.spawn((
        FpsUiCamera,
        Camera2d,
        Camera {
            order: 100,
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));

    commands
        .spawn((
            FpsOverlayRoot,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(12.0),
                right: Val::Px(16.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            visibility,
            BorderColor::all(Color::srgba(0.35, 0.72, 0.95, 0.35)),
            BackgroundColor(Color::srgba(0.04, 0.05, 0.09, 0.75)),
            ZIndex(100),
        ))
        .with_children(|root| {
            root.spawn((
                FpsOverlayText,
                Text::new("FPS: --"),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::srgba(0.85, 0.9, 0.95, 0.95)),
            ));
        });
}

fn sync_fps_overlay_visibility(
    settings: Res<GameSettings>,
    mut query: Query<&mut Visibility, With<FpsOverlayRoot>>,
) {
    if !settings.is_changed() {
        return;
    }
    for mut visibility in &mut query {
        *visibility = if settings.show_fps {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

fn update_fps_overlay(
    settings: Res<GameSettings>,
    time: Res<Time>,
    mut query: Query<&mut Text, With<FpsOverlayText>>,
) {
    if !settings.show_fps {
        return;
    }

    let fps = 1.0 / time.delta_secs().max(f32::EPSILON);
    for mut text in &mut query {
        **text = format!("FPS: {fps:.0}");
    }
}

// ============================================================================
// Skill HUD (new)
// ============================================================================

/// スキルの種類を識別する列挙型
/// 将来的に `SkillState` リソースと連動する際のキーとして使用
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Component)]
pub enum SkillType {
    /// Qキー: 魔法A
    MagicA,
    /// Eキー: 魔法B
    MagicB,
    /// 右クリック: ガード
    Guard,
}

impl SkillType {
    /// 各スキルに対応するキーバインドのラベル
    fn key_label(&self) -> &'static str {
        match self {
            SkillType::MagicA => "Q",
            SkillType::MagicB => "E",
            SkillType::Guard => "R-Click",
        }
    }

    /// 各スキルに対応するアイコン文字（後で画像に差し替え可能）
    fn icon_label(&self) -> &'static str {
        match self {
            SkillType::MagicA => "a",
            SkillType::MagicB => "B",
            SkillType::Guard => "G",
        }
    }
}

/// スキルボタンにタグ付けするマーカーコンポーネント
/// これにより、特定のスキルボタンのEntityをクエリで識別可能
#[derive(Component)]
pub struct SkillButton {
    pub skill_type: SkillType,
}

/// スキルHUDのルートノードに付与するマーカー
#[derive(Component)]
struct SkillHudRoot;

/// スキルHUD用のカメラ（FPSオーバーレイとは別のレイヤー）
#[derive(Component)]
struct SkillHudCamera;

/// スキルボタンの色状態を保持するコンポーネント
#[derive(Component, Clone, Copy)]
struct SkillButtonColors {
    normal: Color,
    active: Color,
}

/// スキルHUDをセットアップするシステム
/// `OnEnter(AppState::InGame)` で実行される
fn setup_skill_hud(mut commands: Commands) {
    // HUD専用の2Dカメラ（FPSオーバーレイより手前、ゲームシーンより後ろ）
    commands.spawn((
        SkillHudCamera,
        Camera2d,
        Camera {
            order: 50,
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));

    // HUDルートノード: 画面下部に3つのボタンをFlexboxで横並び
    commands
        .spawn((
            SkillHudRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::FlexEnd,
                align_items: AlignItems::Center,
                padding: UiRect::bottom(Val::Px(24.0)),
                ..default()
            },
            // 背景はクリック透過（子要素のボタンのみインタラクションを受け付ける）
        ))
        .with_children(|root| {
            // ボタンコンテナ: 3つのボタンを横並び
            root.spawn((
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(16.0),
                    ..default()
                },
                // ボタン領域のみクリック受付
            ))
            .with_children(|container| {
                // 3つのスキルボタンを生成
                for skill_type in &[SkillType::MagicA, SkillType::MagicB, SkillType::Guard] {
                    spawn_skill_button(container, *skill_type);
                }
            });
        });
}

/// 個別のスキルボタンを生成するヘルパー関数
fn spawn_skill_button(parent: &mut ChildSpawnerCommands, skill_type: SkillType) {
    let normal_color = Color::srgb(0.25, 0.25, 0.28); // 灰色(Normal)
    let active_color = Color::srgb(0.2, 0.7, 0.3); // 緑色(Active)

    parent
        .spawn((
            SkillButton { skill_type },
            Button,
            Node {
                width: Val::Px(80.0),
                height: Val::Px(80.0),
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(4.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BorderColor::all(Color::srgba(0.5, 0.5, 0.6, 0.6)),
            BackgroundColor(normal_color),
            SkillButtonColors {
                normal: normal_color,
                active: active_color,
            },
        ))
        .with_children(|btn| {
            // アイコン文字
            btn.spawn((
                Text::new(skill_type.icon_label()),
                TextFont {
                    font_size: FontSize::Px(28.0),
                    ..default()
                },
                TextColor(Color::srgb(0.9, 0.9, 0.95)),
            ));
            // キーバインドラベル
            btn.spawn((
                Text::new(skill_type.key_label()),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(Color::srgba(0.7, 0.7, 0.8, 0.8)),
            ));
        });
}

/// スキルボタンの色をキー/マウス入力に応じて更新するシステム
/// カーソルロック中でも正しく動作するよう、Interactionではなくキー入力を監視する
fn skill_button_interaction(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut buttons: Query<(&SkillButton, &SkillButtonColors, &mut BackgroundColor)>,
) {
    for (skill_button, colors, mut background_color) in &mut buttons {
        let is_pressed = match skill_button.skill_type {
            SkillType::MagicA => keys.pressed(KeyCode::KeyQ),
            SkillType::MagicB => keys.pressed(KeyCode::KeyE),
            SkillType::Guard => mouse.pressed(MouseButton::Right),
        };

        if is_pressed {
            // 押下中 → 緑色 (Active)
            *background_color = BackgroundColor(colors.active);
        } else {
            // 通常状態 → 灰色 (Normal)
            *background_color = BackgroundColor(colors.normal);
        }
    }
}

/// スキルHUDのクリーンアップ
/// `OnExit(AppState::InGame)` で実行される
fn cleanup_skill_hud(
    mut commands: Commands,
    roots: Query<Entity, Or<(With<SkillHudRoot>, With<SkillHudCamera>)>>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}
