use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::math::primitives::Annulus;
use bevy::prelude::*;

use crate::gameplay::breakable::BreakableBarrel;
use crate::gameplay::camera::TpsCamera;
use crate::gameplay::quest::QuestState;
use crate::gameplay::{JP_FONT, Player, PauseMenuState, SHOW_CONTROLS_TUTORIAL};

/// チュートリアル専用カメラ。HPバー(60)・スキルHUD(50)より手前に描画する。
#[derive(Component)]
pub(crate) struct TutorialCamera;

/// WASDキーガイドのルート。キー入力または実際に動き出したら消える。
#[derive(Component)]
pub(crate) struct ControlsTutorialRoot;

/// 樽の足元に出すパルスリング（攻撃対象を視覚的に示す）。
#[derive(Component)]
pub(crate) struct BarrelPromptRing;

fn tutorial_font(asset_server: &AssetServer, size: f32) -> TextFont {
    TextFont {
        font: FontSource::Handle(asset_server.load(JP_FONT)),
        font_size: FontSize::Px(size),
        ..default()
    }
}

/// キーキャップ風の小さなキー表示。ゲームUIの定石に倣い、
/// 「キーの形」を持つ箱に文字を入れて実キーのように見せる。
fn spawn_keycap(
    parent: &mut ChildSpawnerCommands<'_>,
    asset_server: &AssetServer,
    label: &'static str,
    size: f32,
) {
    parent
        .spawn((
            Node {
                min_width: Val::Px(30.0),
                height: Val::Px(34.0),
                padding: UiRect::horizontal(Val::Px(8.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(7.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.09)),
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.30)),
        ))
        .with_child((
            Text::new(label),
            tutorial_font(asset_server, size),
            TextColor(Color::srgb(0.92, 0.95, 1.0)),
        ));
}

pub(crate) fn setup_controls_tutorial(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
) {
    if !SHOW_CONTROLS_TUTORIAL {
        return;
    }

    commands.spawn((
        TutorialCamera,
        Camera2d,
        Camera {
            order: 70,
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));

    // 画面左下のコンパクトなキーガイド。
    // 中央を塞がず世界が見える配置で、スキルHUD(右下)とも被らない。
    commands
        .spawn((
            ControlsTutorialRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(24.0),
                bottom: Val::Px(24.0),
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(10.0),
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(9.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(10.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.03, 0.04, 0.07, 0.80)),
                BorderColor::all(Color::srgba(0.55, 0.8, 1.0, 0.35)),
            ))
            .with_children(|plate| {
                plate
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(5.0),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|keys| {
                        for key in ["W", "A", "S", "D"] {
                            spawn_keycap(keys, &asset_server, key, 18.0);
                        }
                    });
                plate.spawn((
                    Text::new("移動"),
                    tutorial_font(&asset_server, 16.0),
                    TextColor(Color::srgba(0.75, 0.85, 0.95, 0.9)),
                    Node {
                        margin: UiRect::left(Val::Px(5.0)),
                        ..default()
                    },
                ));
            });
        });
}

/// 何かキー/マウスボタンが押されたら、または実際に歩き始めたら
/// チュートリアルを閉じる。
pub(crate) fn dismiss_controls_tutorial(
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    quest: Option<Res<QuestState>>,
    tutorial_roots: Query<Entity, With<ControlsTutorialRoot>>,
    mut commands: Commands,
) {
    let Ok(root) = tutorial_roots.single() else {
        return;
    };

    let key_pressed = keys.get_just_pressed().next().is_some();
    let mouse_pressed = mouse_buttons.get_just_pressed().next().is_some();
    // キーを押さなくても動き出したら用済みとみなす。
    let started_moving = quest
        .as_ref()
        .is_some_and(|state| state.walk_distance_m > 0.8);

    if key_pressed || mouse_pressed || started_moving {
        commands.entity(root).despawn();
    }
}

/// InGame を抜ける際に残っていれば掃除する。
pub(crate) fn cleanup_controls_tutorial(
    mut commands: Commands,
    tutorial_entities: Query<
        Entity,
        Or<(
            With<ControlsTutorialRoot>,
            With<TutorialCamera>,
            With<BarrelAttackPrompt>,
            With<BarrelPromptRing>,
        )>,
    >,
) {
    for entity in &tutorial_entities {
        commands.entity(entity).despawn();
    }
}

// ============================================================================
// 樽への攻撃合図（WASDチュートリアルの次の段階）
// ============================================================================

/// 未破壊の樽に近づいた時に出す「左クリックで攻撃」の誘導。
/// 画面中央テキストではなく、樽の頭上へ追従するワールドアンカー型UIと、
/// 樽の足元をなぞるパルスリングの2層で構成する。
#[derive(Component)]
pub(crate) struct BarrelAttackPrompt;

/// プロンプトを出す水平距離[ m ]。
const BARREL_PROMPT_RADIUS: f32 = 3.4;
/// 誘導が出る最低歩行距離[ m ]（スポーン直後の誤表示を防ぐ）。
const BARREL_PROMPT_MIN_WALK_M: f32 = 1.5;
/// 樽上端からの追加高さ[ m ]。
const BARREL_PROMPT_HEIGHT: f32 = 1.15;
/// プロンプトUIのサイズ[ px ]。
const PROMPT_WIDTH: f32 = 216.0;
const PROMPT_HEIGHT: f32 = 76.0;
/// 足元リングの基本半径（Annulus外周=1.0に対するスケール）。
const RING_BASE_SCALE: f32 = 1.15;
/// リングの地面からの高さ[ m ]（z-fight回避）。
const RING_HEIGHT: f32 = 0.06;

/// 最も近い未破壊の樽を探し、その頭上ラベルと足元リングを追従させる。
/// `quest.barrels_broken > 0` になった時点で役目を終えて非表示にする。
pub(crate) fn update_barrel_attack_prompt(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    quest: Res<QuestState>,
    asset_server: Res<AssetServer>,
    // rings が Transform/Visibility を書き換えるため、読み取り側・
    // 別マーカー側とは `Without` で弾いて B0001（クエリ競合）を防ぐ。
    players: Query<&Transform, (With<Player>, Without<BarrelPromptRing>)>,
    barrels: Query<
        (&Transform, &BreakableBarrel),
        Without<BarrelPromptRing>,
    >,
    mut prompts: Query<
        (&mut Node, &mut BackgroundColor, &mut Visibility),
        (With<BarrelAttackPrompt>, Without<BarrelPromptRing>),
    >,
    mut rings: Query<
        (&mut Transform, &mut Visibility),
        (
            With<BarrelPromptRing>,
            Without<BarrelAttackPrompt>,
            Without<Player>,
            Without<BreakableBarrel>,
        ),
    >,
    mut meshes: ResMut<Assets<Mesh>>,
    mut std_materials: ResMut<Assets<StandardMaterial>>,
    camera: Query<(&Camera, &GlobalTransform), With<TpsCamera>>,
) {
    if pause_menu.open {
        return;
    }
    let Ok(player_transform) = players.single() else {
        return;
    };
    let player_pos = player_transform.translation;

    // WASDチュートリアル無効時・歩き始める前・既に樽を壊した後は出さない。
    let tutorial_active = SHOW_CONTROLS_TUTORIAL
        && quest.barrels_broken == 0
        && quest.walk_distance_m >= BARREL_PROMPT_MIN_WALK_M;

    // 最も近い未破壊の樽を探す。
    let mut nearest: Option<Vec3> = None;
    let mut nearest_dist = f32::MAX;
    if tutorial_active {
        for (barrel_transform, barrel) in &barrels {
            if barrel.broken {
                continue;
            }
            let pos = barrel_transform.translation;
            let dist = Vec2::new(pos.x - player_pos.x, pos.z - player_pos.z).length();
            if dist <= BARREL_PROMPT_RADIUS && dist < nearest_dist {
                nearest_dist = dist;
                nearest = Some(pos);
            }
        }
    }

    let Some(barrel_pos) = nearest else {
        // 対象がいなければ既存プロンプトを隠す（再接近で再表示）。
        for (_, _, mut visibility) in &mut prompts {
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
            }
        }
        for (_, mut visibility) in &mut rings {
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
            }
        }
        return;
    };

    // --- 足元リング：初回スポーン＋追従＋パルス ---
    if rings.is_empty() {
        let ring_material = std_materials.add(StandardMaterial {
            base_color: Color::srgba(0.45, 0.85, 1.0, 0.55),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        });
        commands.spawn((
            BarrelPromptRing,
            Mesh3d(meshes.add(Annulus::new(0.74, 1.0))),
            MeshMaterial3d(ring_material),
            Transform::from_translation(barrel_pos + Vec3::Y * RING_HEIGHT)
                .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
                .with_scale(Vec3::splat(RING_BASE_SCALE)),
            Visibility::Visible,
        ));
    } else {
        let pulse = 1.0 + 0.15 * (time.elapsed_secs() * 4.0).sin();
        for (mut ring_transform, mut visibility) in &mut rings {
            ring_transform.translation = barrel_pos + Vec3::Y * RING_HEIGHT;
            ring_transform.scale = Vec3::splat(RING_BASE_SCALE * pulse);
            if *visibility != Visibility::Visible {
                *visibility = Visibility::Visible;
            }
        }
    }

    // カメラが無い画面ではラベルを出さない（リングは既に更新済み）。
    let Ok((camera, camera_transform)) = camera.single() else {
        return;
    };
    // 樽の頭上のワールド座標をスクリーン座標へ投影する。
    let anchor = barrel_pos + Vec3::Y * (1.0 + BARREL_PROMPT_HEIGHT);
    let Ok(viewport_pos) = camera.world_to_viewport(camera_transform, anchor) else {
        for (_, _, mut visibility) in &mut prompts {
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
            }
        }
        return;
    };

    // 初回だけプロンプトUIを生成する。
    if prompts.is_empty() {
        commands
            .spawn((
                BarrelAttackPrompt,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(PROMPT_WIDTH),
                    height: Val::Px(PROMPT_HEIGHT),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(3.0),
                    padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(10.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.04, 0.06, 0.10, 0.88)),
                BorderColor::all(Color::srgba(0.55, 0.85, 1.0, 0.9)),
                Visibility::Hidden,
            ))
            .with_children(|prompt| {
                // キーキャップ「左クリック」＋説明文の1行。
                prompt
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(8.0),
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_keycap(row, &asset_server, "左クリック", 14.0);
                        row.spawn((
                            Text::new("で攻撃！"),
                            tutorial_font(&asset_server, 15.0),
                            TextColor(Color::srgb(0.95, 0.97, 1.0)),
                        ));
                    });
                prompt.spawn((
                    Text::new("▼"),
                    tutorial_font(&asset_server, 12.0),
                    TextColor(Color::srgb(0.55, 0.85, 1.0)),
                ));
            });
        return;
    }

    // ゆるい上下動＋点滅で「今押せ」を強調する。
    let bob = (time.elapsed_secs() * 3.2).sin() * 5.0;
    let pulse = 0.72 + 0.28 * (time.elapsed_secs() * 4.5).sin();
    let x = viewport_pos.x - PROMPT_WIDTH * 0.5;
    let y = viewport_pos.y - PROMPT_HEIGHT - 14.0 + bob;

    for (mut node, mut bg, mut visibility) in &mut prompts {
        if node.left != Val::Px(x) {
            node.left = Val::Px(x);
        }
        if node.top != Val::Px(y) {
            node.top = Val::Px(y);
        }
        let tinted = Color::srgba(0.04, 0.06, 0.10, 0.88 * pulse);
        if *bg != BackgroundColor(tinted) {
            *bg = BackgroundColor(tinted);
        }
        if *visibility != Visibility::Visible {
            *visibility = Visibility::Visible;
        }
    }
}
