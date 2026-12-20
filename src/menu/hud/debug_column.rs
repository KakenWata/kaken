//! 右上に並ぶデバッグオーバーレイを縦積みする共有カラム。
//!
//! FPS・座標・ドラゴンデバッグ・日時など、個別に absolute 配置すると
//! 互いに重なってしまう。ここに1本の flex カラムを用意し、
//! 各オーバーレイは `ChildOf` でぶら下げて自動で縦に並べる。

use bevy::prelude::*;

/// 右上デバッグオーバーレイの共有カラム。
#[derive(Component)]
pub(crate) struct DebugOverlayColumn;

pub(crate) fn setup_debug_overlay_column(mut commands: Commands) {
    commands.spawn((
        DebugOverlayColumn,
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(12.0),
            right: Val::Px(16.0),
            flex_direction: FlexDirection::Column,
            // 各オーバーレイの右端を揃える（カラム幅=最も広い子）。
            align_items: AlignItems::FlexEnd,
            row_gap: Val::Px(8.0),
            ..default()
        },
        // オーバーレイ自身は ZIndex(100) を持つので、カラムはそれより
        // 手前に置いても問題ないが、他UIとの前後関係を保つため 99 にする。
        ZIndex(99),
    ));
}
