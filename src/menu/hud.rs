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
    /// 左クリック: 攻撃
    Attack,
    /// Qキー: 魔法A
    MagicA,
    /// Eキー: 魔法B
    MagicB,
    /// 右クリック: ガード
    Guard,
    /// Shiftキー: ダッシュ
    Sprint,
}

impl SkillType {
    /// 各スキルに対応するキーバインドのラベル
    fn key_label(&self) -> &'static str {
        match self {
            SkillType::Attack => "L-Click",
            SkillType::MagicA => "Q",
            SkillType::MagicB => "E",
            SkillType::Guard => "R-Click",
            SkillType::Sprint => "Shift",
        }
    }

    /// 通常状態のアイコン画像パス（assets/ からの相対パス）
    fn icon_path(&self) -> &'static str {
        match self {
            SkillType::Attack => "hud/buttons/CLICK_LEFT.png",
            SkillType::MagicA => "hud/buttons/Q.png",
            SkillType::MagicB => "hud/buttons/E.png",
            SkillType::Guard => "hud/buttons/CLICK_RIGHT.png",
            SkillType::Sprint => "hud/buttons/SHIFT.png",
        }
    }

    /// 押下中（アクティブ）状態のアイコン画像パス
    fn icon_path_on(&self) -> &'static str {
        match self {
            SkillType::Attack => "hud/buttons/CLICK_LEFT_ON.png",
            SkillType::MagicA => "hud/buttons/Q_ON.png",
            SkillType::MagicB => "hud/buttons/E_ON.png",
            SkillType::Guard => "hud/buttons/CLICK_RIGHT_ON.png",
            SkillType::Sprint => "hud/buttons/SHIFT_ON.png",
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

/// スキルボタンの通常/押下中それぞれの画像ハンドルを保持するコンポーネント
#[derive(Component, Clone)]
struct SkillButtonIcons {
    normal: Handle<Image>,
    active: Handle<Image>,
}

/// アイコン画像要素に付けるマーカー（子エンティティを特定するために使用）
#[derive(Component)]
struct SkillButtonIcon;

/// スキルHUDをセットアップするシステム
/// `OnEnter(AppState::InGame)` で実行される
fn setup_skill_hud(mut commands: Commands, asset_server: Res<AssetServer>) {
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

    // HUDルートノード: 画面右下にスキルボタンをflexboxで横並び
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
                align_items: AlignItems::FlexEnd,
                padding: UiRect::new(Val::Px(0.0), Val::Px(20.0), Val::Px(0.0), Val::Px(24.0)),
                ..default()
            },
            // 背景はクリック透過（子要素のボタンのみインタラクションを受け付ける）
        ))
        .with_children(|root| {
            // ボタンコンテナ: スキルボタンを横並び（右端寄せ + 下部寄せ）
            root.spawn((
                Node {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::FlexEnd,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(12.0),
                    ..default()
                },
                // ボタン領域のみクリック受付
            ))
            .with_children(|container| {
                // スキルボタンを生成（左から: 攻撃, Q, E, ガード, ダッシュ）
                for skill_type in &[
                    SkillType::Attack,
                    SkillType::MagicA,
                    SkillType::MagicB,
                    SkillType::Guard,
                    SkillType::Sprint,
                ] {
                    spawn_skill_button(container, &asset_server, *skill_type);
                }
            });
        });
}

/// 個別のスキルボタンを生成するヘルパー関数
fn spawn_skill_button(
    parent: &mut ChildSpawnerCommands,
    asset_server: &AssetServer,
    skill_type: SkillType,
) {
    let normal_handle: Handle<Image> = asset_server.load(skill_type.icon_path());
    let active_handle: Handle<Image> = asset_server.load(skill_type.icon_path_on());

    parent
        .spawn((
            SkillButton { skill_type },
            Button,
            Node {
                position_type: PositionType::Relative,
                width: Val::Px(128.0),
                height: Val::Px(128.0),
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::FlexEnd,
                align_items: AlignItems::Center,
                ..default()
            },
            SkillButtonIcons {
                normal: normal_handle.clone(),
                active: active_handle,
            },
        ))
        .with_children(|btn| {
            // アイコン画像（ボタン全体を覆う）
            btn.spawn((
                SkillButtonIcon,
                ImageNode::new(normal_handle),
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
            ));
            // キーバインドラベル（アイコン下部に重ねて表示）
            btn.spawn((
                Text::new(skill_type.key_label()),
                TextFont {
                    font_size: FontSize::Px(11.0),
                    ..default()
                },
                TextColor(Color::srgba(0.95, 0.95, 1.0, 0.9)),
                Node {
                    margin: UiRect::bottom(Val::Px(2.0)),
                    ..default()
                },
            ));
        });
}

/// スキルボタンの画像をキー/マウス入力に応じて切り替えるシステム
/// 押している間のみ `_ON` 画像を表示する。カーソルロック中でも正しく動作するよう、
/// Interactionではなくキー/マウス入力を直接監視する
fn skill_button_interaction(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    buttons: Query<(&SkillButton, &SkillButtonIcons, &Children)>,
    mut icons: Query<&mut ImageNode, With<SkillButtonIcon>>,
) {
    for (skill_button, button_icons, children) in &buttons {
        let is_pressed = match skill_button.skill_type {
            SkillType::Attack => mouse.pressed(MouseButton::Left),
            SkillType::MagicA => keys.pressed(KeyCode::KeyQ),
            SkillType::MagicB => keys.pressed(KeyCode::KeyE),
            SkillType::Guard => mouse.pressed(MouseButton::Right),
            SkillType::Sprint => {
                keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight)
            }
        };

        let target = if is_pressed {
            &button_icons.active
        } else {
            &button_icons.normal
        };

        for child in children.iter() {
            if let Ok(mut image_node) = icons.get_mut(child) {
                if image_node.image != *target {
                    image_node.image = target.clone();
                }
            }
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
