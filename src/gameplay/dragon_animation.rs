use bevy::prelude::*;

use super::*;

// ドラゴン用の AnimationPlayer にグラフを注入して再生を開始する
pub(super) fn start_dragon_animation(
    mut commands: Commands,
    animations: Option<Res<DragonAnimations>>,
    mut query: Query<(Entity, &mut AnimationPlayer), Added<AnimationPlayer>>,
) {
    if let Some(animations) = animations {
        for (entity, mut player) in &mut query {
            // Insert the graph into the entity with AnimationPlayer and play
            commands.entity(entity).insert(animations.graph.clone());
            player.play(animations.node).repeat();
        }
    }
}

