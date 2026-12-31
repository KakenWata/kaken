//! 目的地インジケータのルート。
//!
//! 旧仕様ではエレベーター/クエスト目標までの距離テキスト
//! （"OBJECTIVE 123m"）を画面下部に表示していたが、
//! 距離表示は不要となったため現在は空のルートのみを spawn する。
//! `ObjectiveIndicatorRoot` 自体はキャプチャ系（auto/dragon/parry
//! capture）がHUD非表示対象として参照しているため残す。

use bevy::prelude::*;

/// 目的地インジケータのルート。
#[derive(Component)]
pub(crate) struct ObjectiveIndicatorRoot;

pub(crate) fn setup_objective_indicator(mut commands: Commands) {
    commands.spawn((
        ObjectiveIndicatorRoot,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        Visibility::Hidden,
    ));
}

pub(crate) fn cleanup_objective_indicator(
    mut commands: Commands,
    roots: Query<Entity, With<ObjectiveIndicatorRoot>>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}
