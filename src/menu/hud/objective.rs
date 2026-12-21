//! 目的地（エレベーター）までの距離と方向を示すHUDインジケータ。
//! エレベーター誘導粒子（Golden Particle Navigation）が出ている間だけ
//! 画面に表示し、粒子が見えない角度・距離でも目的地が分かるようにする。

use bevy::prelude::*;

use crate::UiFont;
use crate::gameplay::JP_FONT;
use crate::gameplay::Player;
use crate::gameplay::camera::TpsCamera;
use crate::gameplay::elevator::{ElevatorGuideState, ElevatorPhase, ElevatorState};
use crate::gameplay::quest::QuestState;
use crate::menu::hud::quest::current_quest_step;

/// 目的地マーカー（画面内/端にクランプされた矢印）のルート。
#[derive(Component)]
pub(crate) struct ObjectiveIndicatorRoot;

/// 目的地方向を指す逆三角形マーカー。画面端にクランプして表示し、
/// 画面内での方向へ回転させる。
#[derive(Component)]
pub(crate) struct ObjectiveMarker;

/// 目的地までの距離テキスト（画面下部固定）。
#[derive(Component)]
pub(crate) struct ObjectiveDistance;

const OBJECTIVE_MARKER_FONT_SIZE: f32 = 30.0;
const OBJECTIVE_DISTANCE_FONT_SIZE: f32 = 18.0;
/// 画面端クランプのマージン（ビューポート割合 0.0-1.0）。
const SCREEN_MARGIN: f32 = 0.08;

pub(crate) fn setup_objective_indicator(
    mut commands: Commands,
    ui_font: Res<UiFont>,
    asset_server: Res<AssetServer>,
) {
    commands
        .spawn((
            ObjectiveIndicatorRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
        ))
        .with_children(|root| {
            // 目的地方向の逆三角形（▼）。位置と回転は
            // update_objective_indicator がカメラ投影から毎フレーム決める。
            // Orbitron には ▼ が無いため和文フォントを使う。
            root.spawn((
                ObjectiveMarker,
                Text::new("▼"),
                TextFont {
                    font: FontSource::Handle(asset_server.load(JP_FONT)),
                    font_size: FontSize::Px(OBJECTIVE_MARKER_FONT_SIZE),
                    ..default()
                },
                TextColor(Color::srgb(1.0, 0.82, 0.35)),
                UiTransform::default(),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(50.0),
                    top: Val::Percent(50.0),
                    ..default()
                },
                Visibility::Hidden,
            ));

            // 距離ラベル。プレイヤーHP数値の上あたりに固定表示する。
            root.spawn((
                ObjectiveDistance,
                Text::new(""),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(OBJECTIVE_DISTANCE_FONT_SIZE),
                    ..default()
                },
                TextColor(Color::srgb(1.0, 0.88, 0.5)),
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(190.0),
                    left: Val::Auto,
                    right: Val::Auto,
                    margin: UiRect::horizontal(Val::Auto),
                    ..default()
                },
                Visibility::Hidden,
            ));
        });
}

pub(crate) fn cleanup_objective_indicator(
    mut commands: Commands,
    roots: Query<Entity, With<ObjectiveIndicatorRoot>>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

/// クエスト「ドラゴンのもとへ向かう」ステップのインデックス。
/// このステップ中はエレベーター→闘技場の順に目的地マーカーを出す。
const QUEST_TRAVEL_STEP: usize = 2;

/// 現在のクエスト目標のワールド座標を返す。
/// 「ドラゴンのもとへ向かう」ステップ中は：
/// * 乗車前 → エレベーター乗り場（start）
/// * エレベーター移動中 → 到着地点（destination）
/// * 到着後 → 闘技場（destination。ドラゴン出現地点の直下）
/// それ以外のステップでは None（既存の誘導経路ベース表示に任せる）。
fn quest_objective_target(quest: &QuestState, elevator: &ElevatorState) -> Option<Vec3> {
    if current_quest_step(quest) != Some(QUEST_TRAVEL_STEP) {
        return None;
    }
    match elevator.phase {
        Some(ElevatorPhase::Arrived) => {
            // エレベーター到着後は闘技場が目的地。
            elevator.destination.map(|p| p + Vec3::Y)
        }
        Some(ElevatorPhase::Moving) => {
            // 移動中は光柱と同じ到着地点を目的地にする。
            elevator.destination.map(|p| p + Vec3::Y)
        }
        Some(ElevatorPhase::Idle) | None => {
            // まだ乗っていない間はエレベーター乗り場へ誘導する。
            elevator.start.map(|p| p + Vec3::Y)
        }
    }
}

/// 誘導粒子が有効な間（エレベーターが Idle で経路が構築済み）、
/// またはクエストの「ドラゴンのもとへ向かう」ステップ中は、
/// 目的地までの距離を表示する。エレベーター行きの矢印は光柱に置き換える。
pub(crate) fn update_objective_indicator(
    elevator: Res<ElevatorState>,
    guide: Res<ElevatorGuideState>,
    quest: Res<QuestState>,
    player_query: Query<&Transform, With<Player>>,
    camera_query: Query<(&Camera, &GlobalTransform), With<TpsCamera>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    // マーカーと距離ラベルは別エンティティだが Node/Visibility を
    // 両方が変更するため Without で disjoint を証明する（B0001対策）。
    mut marker_query: Query<
        (&mut Node, &mut Visibility, &mut UiTransform),
        (With<ObjectiveMarker>, Without<ObjectiveDistance>),
    >,
    mut distance_query: Query<
        (&mut Text, &mut Visibility),
        (With<ObjectiveDistance>, Without<ObjectiveMarker>),
    >,
) {
    // 誘導経路が構築されている＝モートが流れている状態か、
    // クエストの目的地ステップ中だけ表示する。
    // クエスト側のターゲットを優先し、無ければ誘導経路のエレベーターを指す。
    let guide_active = elevator.phase == Some(ElevatorPhase::Idle)
        && elevator.start.is_some()
        && guide.path.length > 0.0;
    let quest_target = quest_objective_target(&quest, &elevator);
    let active = guide_active || quest_target.is_some();
    let target = quest_target.or_else(|| elevator.start.map(|p| p + Vec3::Y));
    let elevator_beacon_active = match elevator.phase {
        Some(ElevatorPhase::Idle) => elevator.start.is_some(),
        Some(ElevatorPhase::Moving) => elevator.destination.is_some(),
        Some(ElevatorPhase::Arrived) | None => false,
    };
    let Ok(player_transform) = player_query.single() else {
        return;
    };

    let Ok((mut marker_node, mut marker_vis, mut marker_ui)) = marker_query.single_mut()
    else {
        return;
    };
    let Ok((mut distance_text, mut distance_vis)) = distance_query.single_mut() else {
        return;
    };

    if !active {
        if *marker_vis != Visibility::Hidden {
            *marker_vis = Visibility::Hidden;
        }
        if *distance_vis != Visibility::Hidden {
            *distance_vis = Visibility::Hidden;
        }
        return;
    }
    // active が true なら target は必ず Some（上の分岐条件より）。
    let Some(target) = target else {
        return;
    };

    let player_pos = player_transform.translation;
    let distance = Vec2::new(target.x - player_pos.x, target.z - player_pos.z).length();

    // 距離ラベル（常に画面下部固定）。
    let distance_label = format!("OBJECTIVE  {:.0}m", distance);
    if distance_text.0 != distance_label {
        *distance_text = Text::new(distance_label);
    }
    if *distance_vis != Visibility::Visible {
        *distance_vis = Visibility::Visible;
    }

    if elevator_beacon_active {
        if *marker_vis != Visibility::Hidden {
            *marker_vis = Visibility::Hidden;
        }
        return;
    }

    // 目的地をカメラでビューポート投影し、画面外なら端にクランプする。
    let Ok((camera, camera_transform)) = camera_query.single() else {
        return;
    };
    let Ok(window) = windows.single() else {
        return;
    };
    let viewport = camera.world_to_viewport(camera_transform, target).ok();

    // 目的地をカメラでビューポート投影し、画面外なら端にクランプする。
    // 投影できない（カメラ背後など）場合はマーカーを出さない。
    // かつては画面中央に「?」を出していたが、開始直後などに
    // 一瞬表示されて紛らわしかったため非表示にする。
    let Some(vp) = viewport else {
        if *marker_vis != Visibility::Hidden {
            *marker_vis = Visibility::Hidden;
        }
        return;
    };

    let w = window.width().max(1.0);
    let h = window.height().max(1.0);
    let mut nx = (vp.x / w) * 2.0 - 1.0; // -1..1, 右が正
    let mut ny = 1.0 - (vp.y / h) * 2.0; // -1..1, 上が正
    let to_target = target - camera_transform.translation();
    let in_front = camera_transform.forward().dot(to_target) > 0.0;
    if !in_front {
        nx = -nx;
        ny = -ny;
    }

    // 逆三角形（▼）はデフォルトで画面下を指す。
    // 画面内での目的地方向 (nx, ny)（y上向き正）へ頂点が向くよう
    // 回転角を求める。UiTransform の正の回転は画面上で時計回り。
    let rotation = Rot2::radians(objective_marker_rotation(nx, ny));

    nx = nx.clamp(-1.0 + SCREEN_MARGIN * 2.0, 1.0 - SCREEN_MARGIN * 2.0);
    ny = ny.clamp(-1.0 + SCREEN_MARGIN * 2.0, 1.0 - SCREEN_MARGIN * 2.0);
    let left = Val::Percent((nx * 0.5 + 0.5) * 100.0);
    let top = Val::Percent((0.5 - ny * 0.5) * 100.0);
    if marker_node.left != left {
        marker_node.left = left;
    }
    if marker_node.top != top {
        marker_node.top = top;
    }
    if marker_ui.rotation != rotation {
        marker_ui.rotation = rotation;
    }
    if *marker_vis != Visibility::Visible {
        *marker_vis = Visibility::Visible;
    }
}

/// 逆三角形マーカーが目的地方向を指すための回転角[rad]を返す。
/// `nx`, `ny` は画面内の相対方向（-1..1、右・上が正）。
fn objective_marker_rotation(nx: f32, ny: f32) -> f32 {
    // 画面座標（y下向き）での方向は (nx, -ny)。
    // ▼ の頂点は画面下 (0, +1) を向くので、そこからの時計回り角を求める。
    (-nx).atan2(-ny)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objective_marker_rotation_points_apex_toward_target() {
        // 右 → 頂点が右を向く（▼を時計回りに90°）。
        let right = objective_marker_rotation(1.0, 0.0);
        let apex = Rot2::radians(right) * Vec2::new(0.0, 1.0);
        assert!((apex - Vec2::X).length() < 1e-4, "apex={apex:?}");

        // 上 → 頂点が上を向く（180°回転で▲になる）。
        let up = objective_marker_rotation(0.0, 1.0);
        let apex = Rot2::radians(up) * Vec2::new(0.0, 1.0);
        assert!((apex - Vec2::NEG_Y).length() < 1e-4, "apex={apex:?}");

        // 下 → 回転なしで▼のまま。
        let down = objective_marker_rotation(0.0, -1.0);
        assert!(down.abs() < 1e-4, "down={down}");

        // 左 → 頂点が左を向く。
        let left = objective_marker_rotation(-1.0, 0.0);
        let apex = Rot2::radians(left) * Vec2::new(0.0, 1.0);
        assert!((apex - Vec2::NEG_X).length() < 1e-4, "apex={apex:?}");
    }
}
