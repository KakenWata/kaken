//! 目的地（エレベーター）までの距離を示すHUDインジケータ。
//! エレベーター誘導粒子（Golden Particle Navigation）が出ている間だけ
//! 画面に表示し、粒子が見えない角度・距離でも目的地までの
//! 残り距離が分かるようにする。

use bevy::prelude::*;

use crate::UiFont;
use crate::gameplay::Player;
use crate::gameplay::elevator::{ElevatorGuideState, ElevatorPhase, ElevatorState};
use crate::gameplay::quest::QuestState;
use crate::menu::hud::quest::current_quest_step;

/// 目的地インジケータのルート。
#[derive(Component)]
pub(crate) struct ObjectiveIndicatorRoot;

/// 目的地までの距離テキスト（画面下部固定）。
#[derive(Component)]
pub(crate) struct ObjectiveDistance;

const OBJECTIVE_DISTANCE_FONT_SIZE: f32 = 18.0;

pub(crate) fn setup_objective_indicator(
    mut commands: Commands,
    ui_font: Res<UiFont>,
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
/// このステップ中はエレベーター→闘技場の順に目的地を計算する。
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
/// 目的地までの距離を表示する。
pub(crate) fn update_objective_indicator(
    elevator: Res<ElevatorState>,
    guide: Res<ElevatorGuideState>,
    quest: Res<QuestState>,
    player_query: Query<&Transform, With<Player>>,
    mut distance_query: Query<(&mut Text, &mut Visibility), With<ObjectiveDistance>>,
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
    let Ok(player_transform) = player_query.single() else {
        return;
    };
    let Ok((mut distance_text, mut distance_vis)) = distance_query.single_mut() else {
        return;
    };

    if !active {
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
}
