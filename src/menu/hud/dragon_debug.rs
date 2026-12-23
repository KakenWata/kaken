//! ドラゴンの現在の行動（状態・技・タイマー）を右上に表示するデバッグHUD。
//!
//! 設定 Dev タブの "Dragon Attack Debug" トグル
//! （`GameSettings::show_dragon_debug`）で表示/非表示を切り替える。
//! ドラゴンが存在しない場面（タイトル・ローディング等）では
//! オーバーレイ自体は残し、テキストだけ "(none)" にする。

use bevy::prelude::*;

use super::debug_column::DebugOverlayColumn;
use crate::gameplay::{Dragon, DragonBehavior, DragonBehaviorState, DragonSpawnIntro};
use crate::menu::settings::GameSettings;

#[derive(Component)]
pub(crate) struct DragonDebugRoot;

#[derive(Component)]
pub(crate) struct DragonDebugText;

pub(crate) fn setup_dragon_debug_overlay(
    mut commands: Commands,
    settings: Res<GameSettings>,
    columns: Query<Entity, With<DebugOverlayColumn>>,
) {
    let visibility = if settings.show_dragon_debug {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    // 右上カラムがあれば子にして縦積みに参加させる。
    // カラムが無い場合（単体テスト等）は従来通り右上に絶対配置する。
    let in_column = columns.single().is_ok();
    let root_id = {
        let mut root = commands.spawn((
            DragonDebugRoot,
            Node {
                position_type: if in_column {
                    PositionType::Relative
                } else {
                    PositionType::Absolute
                },
                top: if in_column { Val::Auto } else { Val::Px(16.0) },
                right: if in_column { Val::Auto } else { Val::Px(16.0) },
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            visibility,
            BorderColor::all(Color::srgba(0.55, 0.35, 0.9, 0.5)),
            BackgroundColor(Color::srgba(0.06, 0.04, 0.09, 0.78)),
            ZIndex(100),
        ));
        root.with_children(|root| {
            root.spawn((
                DragonDebugText,
                Text::new("Dragon: --"),
                TextFont {
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(Color::srgba(0.9, 0.85, 1.0, 0.95)),
            ));
        });
        root.id()
    };
    if let Ok(column) = columns.single() {
        commands.entity(root_id).insert(ChildOf(column));
    }
}

pub(crate) fn sync_dragon_debug_visibility(
    settings: Res<GameSettings>,
    mut query: Query<&mut Visibility, With<DragonDebugRoot>>,
) {
    if !settings.is_changed() {
        return;
    }

    for mut visibility in &mut query {
        *visibility = if settings.show_dragon_debug {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

fn act_label(state: DragonBehaviorState) -> Option<crate::gameplay::DragonAct> {
    match state {
        DragonBehaviorState::Telegraph(act) | DragonBehaviorState::Attack(act) => Some(act),
        _ => None,
    }
}

/// ドラゴンの行動状態をテキストへ反映する。毎フレーム呼ばれるが、
/// テキストが変わった時だけ書き換える。
pub(crate) fn update_dragon_debug(
    settings: Res<GameSettings>,
    mut text_query: Query<&mut Text, With<DragonDebugText>>,
    dragon_query: Query<(Option<&DragonBehavior>, Option<&DragonSpawnIntro>), With<Dragon>>,
) {
    if !settings.show_dragon_debug {
        return;
    }

    let text = match dragon_query.iter().next() {
        None => "Dragon: (none)".to_string(),
        Some((behavior, intro)) => {
            if intro.is_some() {
                "Dragon: SpawnIntro".to_string()
            } else if let Some(behavior) = behavior {
                let state_name = match behavior.state {
                    DragonBehaviorState::Idle => "Idle".to_string(),
                    DragonBehaviorState::Telegraph(_) => "Telegraph".to_string(),
                    DragonBehaviorState::Attack(_) => "Attack".to_string(),
                    DragonBehaviorState::Recover => "Recover".to_string(),
                    DragonBehaviorState::Stagger => "Stagger".to_string(),
                };
                let act = act_label(behavior.state)
                    .map(|act| format!(" {:?}", act))
                    .unwrap_or_default();
                format!(
                    "Dragon: {}{}\nState T: {:.2}s  CD: {:.2}s\nPhase: {}  Grounded T: {:.2}s",
                    state_name,
                    act,
                    behavior.state_timer,
                    behavior.cooldown_timer,
                    behavior.phase,
                    behavior.grounded_timer,
                )
            } else {
                "Dragon: (no behavior)".to_string()
            }
        }
    };

    for mut label in &mut text_query {
        if label.0 != text {
            **label = text.clone();
        }
    }
}
