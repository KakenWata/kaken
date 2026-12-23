//! 被弾方向インジケータ。
//!
//! プレイヤーがダメージを受けた瞬間、`Character::last_damage_dir`
//! （ダメージ源へのワールド水平方向）を TPS カメラの画面座標へ
//! 変換し、画面端の赤いマーカーとして約1.4秒表示する。
//! 「どこから殴られたか」を即座に伝え、回避・パリィの判断を早める。

use bevy::prelude::*;

use crate::gameplay::Player;
use crate::gameplay::camera::TpsCamera;
use crate::gameplay::character::Character;
use crate::gameplay::character::damage::DAMAGE_DIR_INDICATOR_SECS;

/// 画面端マーカーの一辺 [px]。
const MARKER_SIZE: f32 = 14.0;
/// 画面中心からマーカー中心までの距離（画面短辺比）。
const EDGE_RADIUS_RATIO: f32 = 0.40;
const MARKER_COLOR: Color = Color::srgb(1.0, 0.3, 0.25);

#[derive(Component)]
pub(crate) struct DamageDirCamera;

#[derive(Component)]
pub(crate) struct DamageDirMarker;

pub(crate) fn setup_damage_direction(mut commands: Commands) {
    commands.spawn((
        DamageDirCamera,
        Camera2d,
        Camera {
            order: 54,
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));

    // 画面中央基準で left/top を毎フレーム書き換える単一マーカー。
    commands.spawn((
        DamageDirMarker,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Percent(50.0),
            width: Val::Px(MARKER_SIZE),
            height: Val::Px(MARKER_SIZE),
            margin: UiRect::new(
                Val::Px(-MARKER_SIZE / 2.0),
                Val::Px(0.0),
                Val::Px(-MARKER_SIZE / 2.0),
                Val::Px(0.0),
            ),
            ..default()
        },
        BackgroundColor(MARKER_COLOR),
        Visibility::Hidden,
    ));
}

/// プレイヤーの `last_damage_dir` を画面端座標へ写してマーカーを動かす。
/// タイマー残量に応じてアルファを減衰させる。
pub(crate) fn update_damage_direction(
    player_query: Query<&Character, With<Player>>,
    camera_query: Query<&GlobalTransform, With<TpsCamera>>,
    mut markers: Query<(&mut Node, &mut BackgroundColor, &mut Visibility), With<DamageDirMarker>>,
) {
    let Ok(player) = player_query.single() else {
        return;
    };
    let Ok(camera) = camera_query.single() else {
        return;
    };
    let Ok((mut node, mut bg, mut visibility)) = markers.single_mut() else {
        return;
    };

    let Some(dir) = player.last_damage_dir else {
        if *visibility != Visibility::Hidden {
            *visibility = Visibility::Hidden;
        }
        return;
    };

    // ワールド方向をカメラの右・上軸へ射影してスクリーン方向を得る。
    let cam_rot = camera.rotation();
    let cam_right = (cam_rot * Vec3::X).normalize_or_zero();
    let cam_up = (cam_rot * Vec3::Y).normalize_or_zero();
    let sx = dir.dot(cam_right);
    let sy = dir.dot(cam_up);
    let screen_dir = Vec2::new(sx, sy);
    if screen_dir.length_squared() < 1e-6 {
        return;
    }
    let screen_dir = screen_dir.normalize();

    // 画面中央から EDGE_RADIUS_RATIO の位置（%座標）。
    // left/top は % で指定し、ノード自身の負マージンで中心合わせ済み。
    let left_pct = 50.0 + screen_dir.x * EDGE_RADIUS_RATIO * 100.0;
    let top_pct = 50.0 - screen_dir.y * EDGE_RADIUS_RATIO * 100.0;
    let want_left = Val::Percent(left_pct);
    let want_top = Val::Percent(top_pct);
    if node.left != want_left {
        node.left = want_left;
    }
    if node.top != want_top {
        node.top = want_top;
    }

    // 残り時間でフェードアウト。
    let t = (player.last_damage_dir_timer / DAMAGE_DIR_INDICATOR_SECS).clamp(0.0, 1.0);
    let base = MARKER_COLOR.to_srgba();
    *bg = BackgroundColor(Color::srgba(
        base.red,
        base.green,
        base.blue,
        0.35 + 0.65 * t,
    ));
    if *visibility != Visibility::Inherited {
        *visibility = Visibility::Inherited;
    }
}

pub(crate) fn cleanup_damage_direction(
    mut commands: Commands,
    roots: Query<Entity, Or<(With<DamageDirCamera>, With<DamageDirMarker>)>>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}
