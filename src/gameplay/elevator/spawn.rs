use avian3d::prelude::*;
use bevy::prelude::*;

use crate::gameplay::{GameplayEntity, MapColliderScene};

use super::state::*;

pub(crate) fn is_under_root(entity: Entity, root: Entity, parents: &Query<&ChildOf>) -> bool {
    let mut current = entity;
    loop {
        if current == root {
            return true;
        }

        let Ok(parent) = parents.get(current) else {
            return false;
        };
        current = parent.parent();
    }
}

pub(crate) fn local_transform_under_platform(
    platform_start: Vec3,
    child_global: &GlobalTransform,
) -> Transform {
    let parent = Transform::from_translation(platform_start);
    let inverse_parent = parent.to_matrix().inverse();
    Transform::from_matrix(inverse_parent * child_global.to_matrix())
}

pub(crate) fn platform_destination_at_goal(goal_global: &GlobalTransform) -> Vec3 {
    let goal_half_height = goal_global.compute_transform().scale.y.abs();
    goal_global.translation() + Vec3::Y * (goal_half_height - PLATFORM_TOP_OFFSET)
}

pub(crate) fn log_missing_nodes_once(state: &mut ElevatorState, message: &str) {
    if !state.missing_nodes_logged {
        warn!("[Elevator] {message}");
        state.missing_nodes_logged = true;
    }
}

pub(crate) fn record_elevator_visual(
    entity: Entity,
    name: &str,
    global_transform: GlobalTransform,
    in_collider_scene: bool,
    start_visual: &mut Option<(Entity, GlobalTransform)>,
    end_visual: &mut Option<GlobalTransform>,
) {
    if in_collider_scene {
        return;
    }

    if name == ELEVATOR_START_VISUAL && start_visual.is_none() {
        *start_visual = Some((entity, global_transform));
    } else if name == ELEVATOR_END_VISUAL && end_visual.is_none() {
        *end_visual = Some(global_transform);
    }
}

/// Finds elevator nodes in the loaded map and builds a single kinematic platform entity
/// that owns both the start visual mesh and the moving collider mesh.
pub fn initialize_elevator(
    mut commands: Commands,
    collider_scene: Res<MapColliderScene>,
    nodes: Query<(Entity, &Name, &GlobalTransform)>,
    parents: Query<&ChildOf>,
    mut state: ResMut<ElevatorState>,
) {
    if state.init_complete {
        return;
    }

    let mut start_visual: Option<(Entity, GlobalTransform)> = None;
    let mut end_visual: Option<GlobalTransform> = None;
    let mut platform_collider: Option<(Entity, GlobalTransform)> = None;

    for (entity, name, global_transform) in &nodes {
        let in_collider_scene = is_under_root(entity, collider_scene.0, &parents);

        record_elevator_visual(
            entity,
            name.as_str(),
            *global_transform,
            in_collider_scene,
            &mut start_visual,
            &mut end_visual,
        );

        if name.as_str() == ELEVATOR_PLATFORM_COLLIDER && in_collider_scene {
            platform_collider = Some((entity, *global_transform));
            info!("[Elevator] Found platform collider: {}", name);
        }
    }

    state.colliders_logged = true;

    let Some((visual_entity, visual_global)) = start_visual else {
        log_missing_nodes_once(&mut state, "Start visual node not found (elevator)");
        return;
    };

    let Some((collider_entity, collider_global)) = platform_collider else {
        log_missing_nodes_once(
            &mut state,
            "Platform collider not found in collider scene (elevator)",
        );
        return;
    };

    if let Some(goal_entity) = nodes.iter().find_map(|(entity, name, _)| {
        if name.as_str() == ELEVATOR_END_VISUAL
            && !is_under_root(entity, collider_scene.0, &parents)
        {
            Some(entity)
        } else {
            None
        }
    }) {
        commands.entity(goal_entity).insert(Visibility::Hidden);
        commands.entity(goal_entity).remove::<Collider>();
    }

    let start = visual_global.translation();
    let destination = end_visual.map_or_else(
        || {
            log_missing_nodes_once(
                &mut state,
                "Destination visual node not found; using vertical elevator route",
            );
            start + Vec3::Y * HEIGHT_OFFSET
        },
        |goal_global| platform_destination_at_goal(&goal_global),
    );

    let platform_entity = commands
        .spawn((
            GameplayEntity,
            Name::new("ElevatorTransport"),
            ElevatorTransport,
            RigidBody::Kinematic,
            LinearVelocity::ZERO,
            Transform::from_translation(start),
            GlobalTransform::default(),
            Visibility::Inherited,
            Collider::cylinder(PLATFORM_RADIUS, PLATFORM_TOP_OFFSET * 2.0),
            Friction::new(1.0),
            Restitution::new(0.0),
        ))
        .id();

    let visual_local = local_transform_under_platform(start, &visual_global);
    commands
        .entity(visual_entity)
        .insert((ChildOf(platform_entity), visual_local));

    let collider_local = local_transform_under_platform(start, &collider_global);
    commands.entity(collider_entity).insert((
        ChildOf(platform_entity),
        collider_local,
        Visibility::Hidden,
        ElevatorPlatformCollider,
    ));
    // The imported convex hull contains the shaft geometry as well as the
    // walkable top. Keep its visual node for hierarchy consistency, but use
    // only the smooth transport cylinder for collision to avoid snagging.
    commands.entity(collider_entity).remove::<Collider>();

    state.start = Some(start);
    state.destination = Some(destination);
    state.platform = Some(platform_entity);
    state.rider = None;
    state.phase = Some(ElevatorPhase::Idle);
    state.init_complete = true;

    // info!(
    //     "[Elevator] Platform {:?} initialized at {:?} (visual {:?}, collider {:?})",
    //     platform_entity, start, visual_entity, collider_entity
    // );
    // info!(
    //     "[Elevator] Route: start={:?}, destination={:?}, high_start={:?}, high_destination={:?}",
    //     start,
    //     destination,
    //     high_start,
    //     high_destination
    // );
}

