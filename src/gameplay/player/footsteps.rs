use super::super::*;
use bevy_kira_audio::prelude::*;

use crate::gameplay::PauseMenuState;
use crate::gameplay::sound::{
    SoundAssets, SoundSettings, play_footstep_ground, play_footstep_stone,
};

use super::ground_stick::player_ground_ray_origin_with_height;

pub(crate) struct PlayerFootstepTimer(Timer);

impl Default for PlayerFootstepTimer {
    fn default() -> Self {
        Self(Timer::from_seconds(0.4, TimerMode::Repeating))
    }
}

fn is_stone_surface(name: &str) -> bool {
    let name_lower = name.to_ascii_lowercase();
    // stone_rock produces stone footstep sounds
    name_lower.contains("stone") || name_lower.contains("stone_rock")
}

fn is_ground_surface(name: &str) -> bool {
    let name_lower = name.to_ascii_lowercase();
    // ground_grass produces ground footstep sounds
    // grass_card is also treated as ground
    name_lower.contains("ground")
        || name_lower.contains("ground_grass")
        || name_lower.contains("grass")
}

pub(in crate::gameplay) fn player_footsteps(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    spatial_query: SpatialQuery,
    ground_probe: Res<super::super::ground_probe::PlayerGroundProbe>,
    sound_assets: Res<SoundAssets>,
    sound_settings: Res<SoundSettings>,
    audio: Res<Audio>,
    mut footstep_timer: Local<PlayerFootstepTimer>,
    player_query: Query<
        (
            Entity,
            &Transform,
            &LinearVelocity,
            Option<&crate::gameplay::scene::PlayerColliderInitialized>,
        ),
        With<LocalPlayer>,
    >,
    name_query: Query<&Name>,
) {
    if pause_menu.open {
        footstep_timer.0.reset();
        return;
    }

    let Ok((player_entity, transform, velocity, collider_info)) = player_query.single() else {
        footstep_timer.0.reset();
        return;
    };

    let horizontal_speed_squared = velocity.x * velocity.x + velocity.z * velocity.z;

    if horizontal_speed_squared < 0.25 {
        footstep_timer.0.reset();
        return;
    }

    let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);

    let half_height = collider_info
        .map(|info| info.half_height)
        .unwrap_or(PLAYER_COLLIDER_HALF_HEIGHT);

    let ray_origin = player_ground_ray_origin_with_height(transform.translation, half_height);

    let hit = if SHARED_GROUND_PROBE {
        ground_probe.hit_for(player_entity)
    } else {
        ray_debug::cast_ray(
            &spatial_query,
            ray_origin,
            Dir3::NEG_Y,
            PLAYER_GROUND_PROBE_DISTANCE,
            true,
            &filter,
        )
    };

    let Some(hit) = hit else {
        footstep_timer.0.reset();
        return;
    };

    if hit.normal.y < MIN_GROUND_NORMAL_Y {
        footstep_timer.0.reset();
        return;
    }

    footstep_timer.0.tick(time.delta());

    if !footstep_timer.0.just_finished() {
        return;
    }

    let surface_name = name_query
        .get(hit.entity)
        .ok()
        .map(|n| n.as_str().to_string());
    let is_stone = surface_name
        .as_ref()
        .is_some_and(|name| is_stone_surface(name));

    let is_ground = surface_name
        .as_ref()
        .is_some_and(|name| is_ground_surface(name.as_str()));

    info!(
        "[Footstep] Surface: {:?}, is_stone: {}, is_ground: {}",
        surface_name, is_stone, is_ground
    );

    if is_stone {
        play_footstep_stone(&sound_assets, &sound_settings, &audio);
    } else if is_ground {
        play_footstep_ground(&sound_assets, &sound_settings, &audio);
    } else {
        // Default is ground footstep sound
        play_footstep_ground(&sound_assets, &sound_settings, &audio);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_name_selects_stone_steps_only_when_it_contains_stone() {
        assert!(is_stone_surface("stone_floor"));
        assert!(is_stone_surface("StoneBridge"));
        assert!(!is_stone_surface("glass_floor"));
        assert!(!is_stone_surface("geometry_520"));
        assert!(!is_stone_surface("geometry_521"));
    }
}
