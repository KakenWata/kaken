use avian3d::prelude::*;
use avian3d::spatial_query::RayHitData;
use bevy::prelude::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::menu::settings::GameSettings;

#[derive(Clone, Copy)]
struct DebugRay {
    origin: Vec3,
    direction: Vec3,
    max_distance: f32,
    hit_point: Option<Vec3>,
    hit_normal: Option<Vec3>,
}

static RAY_DEBUG_ENABLED: AtomicBool = AtomicBool::new(false);
static DEBUG_RAYS: Mutex<Vec<DebugRay>> = Mutex::new(Vec::new());

/// Clears the recorded rays and syncs the enabled flag from settings.
/// Runs in `First` so every cast during the frame is captured.
pub fn prepare_ray_debug(settings: Res<GameSettings>) {
    RAY_DEBUG_ENABLED.store(settings.show_ray_debug, Ordering::Relaxed);
    if let Ok(mut rays) = DEBUG_RAYS.lock() {
        rays.clear();
    }
}

/// Draws every raycast recorded this frame. Runs in `Last` so casts from
/// `Update`, `FixedUpdate`, and `PostUpdate` systems are all included.
pub fn draw_ray_debug(mut gizmos: Gizmos) {
    let Ok(rays) = DEBUG_RAYS.lock() else {
        return;
    };
    if rays.is_empty() {
        return;
    }

    for ray in rays.iter() {
        let hit_color = Color::srgb(0.2, 1.0, 0.45);
        let miss_color = Color::srgba(1.0, 0.55, 0.15, 0.45);
        let end = ray
            .hit_point
            .unwrap_or(ray.origin + ray.direction * ray.max_distance);
        gizmos.line(ray.origin, end, ray.hit_point.map_or(miss_color, |_| hit_color));

        if let (Some(point), Some(normal)) = (ray.hit_point, ray.hit_normal) {
            let normal = normal.normalize_or_zero();
            gizmos.line(point, point + normal * 0.25, Color::srgb(0.4, 0.7, 1.0));

            let dir = ray.direction.normalize_or_zero();
            let up = if dir.abs_diff_eq(Vec3::Y, 1.0) {
                Vec3::X
            } else {
                Vec3::Y
            };
            let side = dir.cross(up).normalize_or_zero() * 0.08;
            let forward = dir.cross(side).normalize_or_zero() * 0.08;
            gizmos.line(point - side - forward, point + side + forward, hit_color);
            gizmos.line(point - side + forward, point + side - forward, hit_color);
        }
    }
}

fn record_ray(origin: Vec3, direction: Dir3, max_distance: f32, hit: Option<&RayHitData>) {
    if !RAY_DEBUG_ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let (hit_point, hit_normal) = hit.map_or((None, None), |hit| {
        (
            Some(origin + direction.as_vec3() * hit.distance),
            Some(hit.normal),
        )
    });
    if let Ok(mut rays) = DEBUG_RAYS.lock() {
        rays.push(DebugRay {
            origin,
            direction: direction.as_vec3(),
            max_distance,
            hit_point,
            hit_normal,
        });
    }
}

pub fn cast_ray(
    spatial_query: &SpatialQuery<'_, '_>,
    origin: Vec3,
    direction: Dir3,
    max_distance: f32,
    solid: bool,
    filter: &SpatialQueryFilter,
) -> Option<RayHitData> {
    let hit = spatial_query.cast_ray(origin, direction, max_distance, solid, filter);
    record_ray(origin, direction, max_distance, hit.as_ref());
    hit
}

pub fn cast_ray_predicate(
    spatial_query: &SpatialQuery<'_, '_>,
    origin: Vec3,
    direction: Dir3,
    max_distance: f32,
    solid: bool,
    filter: &SpatialQueryFilter,
    predicate: &dyn Fn(Entity) -> bool,
) -> Option<RayHitData> {
    let hit = spatial_query.cast_ray_predicate(
        origin,
        direction,
        max_distance,
        solid,
        filter,
        predicate,
    );
    record_ray(origin, direction, max_distance, hit.as_ref());
    hit
}
