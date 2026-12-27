//! ドラゴンの現在の行動（状態・技・タイマー・距離・旋回履歴）を右上に表示するデバッグHUD。
//!
//! 設定 Dev タブの "Dragon Attack Debug" トグル
//! （`GameSettings::show_dragon_debug`）で表示/非表示を切り替える。
//! ドラゴンが存在しない場面（タイトル・ローディング等）では
//! オーバーレイ自体は残し、テキストだけ "(none)" にする。

use bevy::prelude::*;

use super::debug_column::DebugOverlayColumn;
use crate::gameplay::{
    Dragon, DragonAct, DragonBehavior, DragonBehaviorState, DragonSpawnIntro, Player,
};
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

fn act_short(act: DragonAct) -> &'static str {
    match act {
        DragonAct::Breath => "Breath",
        DragonAct::Charge => "Charge",
        DragonAct::TailSweep => "TailSweep",
        DragonAct::Bite => "Bite",
        DragonAct::Swoop => "Swoop",
        DragonAct::Idle => "Idle",
        DragonAct::Telegraph => "Telegraph",
        DragonAct::Stagger => "Stagger",
        DragonAct::Recover => "Recover",
    }
}

fn recent_acts_label(recent: [Option<DragonAct>; 2]) -> String {
    let r0 = recent[0].map(act_short).unwrap_or("--");
    let r1 = recent[1].map(act_short).unwrap_or("--");
    format!("{r0} / {r1}")
}

/// ドラゴンの行動状態をテキストへ反映する。毎フレーム呼ばれるが、
/// テキストが変わった時だけ書き換える。
///
/// 表示項目（拡張版）:
/// - 状態名・アクション名
/// - state_timer / cooldown_timer
/// - フェーズ / grounded_timer
/// - プレイヤーとの水平距離
/// - 直近 2 技（recent_acts）
/// - stagger_cooldown
pub(crate) fn update_dragon_debug(
    settings: Res<GameSettings>,
    mut text_query: Query<&mut Text, With<DragonDebugText>>,
    dragon_query: Query<
        (
            &Transform,
            Option<&DragonBehavior>,
            Option<&DragonSpawnIntro>,
        ),
        With<Dragon>,
    >,
    player_query: Query<&GlobalTransform, (With<Player>, Without<Dragon>)>,
) {
    if !settings.show_dragon_debug {
        return;
    }

    let player_pos = player_query.single().ok().map(|t| t.translation());

    let text = match dragon_query.iter().next() {
        None => "Dragon: (none)".to_string(),
        Some((dragon_transform, behavior, intro)) => {
            if intro.is_some() {
                "Dragon: SpawnIntro".to_string()
            } else if let Some(behavior) = behavior {
                let state_name = match behavior.state {
                    DragonBehaviorState::Idle => "Idle",
                    DragonBehaviorState::Telegraph(_) => "Telegraph",
                    DragonBehaviorState::Attack(_) => "Attack",
                    DragonBehaviorState::Recover => "Recover",
                    DragonBehaviorState::Stagger => "Stagger",
                };
                let act = act_label(behavior.state)
                    .map(|act| format!(" {:?}", act))
                    .unwrap_or_default();

                // プレイヤーとの水平距離（高さを除いた XZ 平面）。
                let dist_str = player_pos
                    .map(|p| {
                        let d = dragon_transform.translation;
                        let h = Vec2::new(d.x - p.x, d.z - p.z).length();
                        format!("{h:.1}m")
                    })
                    .unwrap_or_else(|| "--".to_string());

                format!(
                    "Dragon: {state_name}{act}\n\
                     State T: {:.2}s  CD: {:.2}s\n\
                     Phase: {}  Gnd T: {:.2}s\n\
                     Dist: {dist_str}  Stgr CD: {:.2}s\n\
                     Recent: {}",
                    behavior.state_timer,
                    behavior.cooldown_timer,
                    behavior.phase,
                    behavior.grounded_timer,
                    behavior.stagger_cooldown,
                    recent_acts_label(behavior.recent_acts),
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
