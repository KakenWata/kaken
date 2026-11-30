use avian3d::prelude::*;
use bevy::prelude::*;
use std::sync::Mutex;

use crate::gameplay::Player;
use crate::gameplay::debug_flags;

/// move_and_slide の on_hit コールバックから記録される接触点。
#[derive(Clone, Copy)]
struct ContactHit {
    point: Vec3,
    normal: Vec3,
}

static CONTACT_HITS: Mutex<Vec<ContactHit>> = Mutex::new(Vec::new());

const MAX_CONTACT_HITS: usize = 512;

/// フレーム先頭で呼ばれ、前フレームの記録を破棄する。
pub fn clear_contact_hits() {
    if let Ok(mut hits) = CONTACT_HITS.lock() {
        hits.clear();
    }
}

/// move_and_slide の on_hit コールバック内から呼ぶ。
/// 反復ごとに同じ接触が複数回来るため上限で打ち切る。
pub fn record_move_and_slide_hit(point: avian3d::math::Vector, normal: avian3d::math::Dir) {
    if !debug_flags::contact_debug_enabled() {
        return;
    }
    let Ok(mut hits) = CONTACT_HITS.lock() else {
        return;
    };
    if hits.len() >= MAX_CONTACT_HITS {
        return;
    }
    hits.push(ContactHit {
        point,
        normal: normal.as_vec3(),
    });
}

/// 接触点を球、法線を線で描画する。`Last` で実行する。
pub fn draw_contact_debug(mut gizmos: Gizmos) {
    if !debug_flags::contact_debug_enabled() {
        return;
    }
    let Ok(hits) = CONTACT_HITS.lock() else {
        return;
    };
    for hit in hits.iter() {
        let normal = hit.normal.normalize_or_zero();
        // 上向きの法線は床、それ以外は壁・段差として色分けする。
        let color = if normal.y > 0.7 {
            Color::srgb(0.2, 1.0, 0.45)
        } else {
            Color::srgb(1.0, 0.45, 0.15)
        };
        gizmos.sphere(hit.point, 0.03, color);
        gizmos.line(hit.point, hit.point + normal * 0.3, color);
    }
}

/// プレイヤーの実速度ベクトルを矢印で描画する。`Last` で実行する。
pub fn draw_velocity_debug(
    mut gizmos: Gizmos,
    players: Query<(&Transform, &LinearVelocity), With<Player>>,
) {
    if !debug_flags::velocity_debug_enabled() {
        return;
    }
    for (transform, velocity) in &players {
        let origin = transform.translation;
        let velocity = velocity.0;
        let speed = velocity.length();
        if speed < 0.01 {
            continue;
        }
        // 0.15秒先の位置を矢印の先端にする。長すぎないよう2mで丸める。
        let end = origin + velocity * 0.15;
        let end = if end.distance(origin) > 2.0 {
            origin + velocity.normalize() * 2.0
        } else {
            end
        };
        let color = if velocity.y.abs() > speed * 0.5 {
            Color::srgb(0.4, 0.7, 1.0)
        } else {
            Color::srgb(0.2, 1.0, 0.6)
        };
        gizmos.line(origin, end, color);
        // 矢じり
        let dir = (end - origin).normalize_or_zero();
        let side = dir
            .cross(if dir.abs_diff_eq(Vec3::Y, 1.0) {
                Vec3::X
            } else {
                Vec3::Y
            })
            .normalize_or_zero()
            * 0.08;
        let forward = dir.cross(side).normalize_or_zero() * 0.08;
        gizmos.line(end, end - dir * 0.15 - side - forward, color);
        gizmos.line(end, end - dir * 0.15 + side - forward, color);
        gizmos.line(end, end - dir * 0.15 - side + forward, color);
        gizmos.line(end, end - dir * 0.15 + side + forward, color);
    }
}
