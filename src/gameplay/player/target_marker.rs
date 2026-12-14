//! スキルA（ホーミング剣）のターゲティングマーカー。
//!
//! 照準の正面コーン内にドラゴンがいる間、ドラゴンの胴体中央に
//! 「赤いリング＋放射状のスポーク」のリテicleを表示する。
//! ホーミング剣が実際に狙う条件（`skill::homing_sword_target`）と
//! 同じ判定を使うので、マーカーが出ている＝剣がその敵へ飛ぶ。

use avian3d::prelude::Position;
use bevy::prelude::*;

use crate::gameplay::dragon::attack::dragon_feet_offset;
use crate::gameplay::character::damage::hit_half_size;
use crate::gameplay::character::Character;
use crate::gameplay::{Dragon, GameplayEntity, PauseMenuState, Player};

use super::skill::homing_sword_target;

// ---------------------------------------------------------------------------
// 調整用定数
// ---------------------------------------------------------------------------

/// リングの内外半径。
const MARKER_INNER_RADIUS: f32 = 2.4;
const MARKER_OUTER_RADIUS: f32 = 3.4;
/// 放射状のスポークの本数・長さ・太さ。
const MARKER_RAY_COUNT: usize = 8;
const MARKER_RAY_LENGTH: f32 = 1.6;
const MARKER_RAY_THICKNESS: f32 = 0.1;
/// マーカーを中心から浮かせる高さ（z-fighting 防止）。
const MARKER_HEIGHT: f32 = 0.15;
/// 脈動の振幅と速度。
const MARKER_PULSE_AMPLITUDE: f32 = 0.07;
const MARKER_PULSE_SPEED: f32 = 6.0;

// ---------------------------------------------------------------------------
// コンポーネント
// ---------------------------------------------------------------------------

/// ターゲティングマーカーのルート。子にリングとスポークを持つ。
#[derive(Component)]
pub struct TargetMarker;

// ---------------------------------------------------------------------------
// 更新
// ---------------------------------------------------------------------------

/// 毎フレーム、ホーミング剣と同じ条件で「今狙われている敵」を判定し、
/// いればドラゴン胴体中央へマーカーを出す。いなければ隠す。
pub fn update_target_marker(
    mut commands: Commands,
    time: Res<Time>,
    app_state: Option<Res<State<crate::AppState>>>,
    pause_menu: Res<PauseMenuState>,
    // TargetMarker ルートも Transform を持つので、
    // marker_query の &mut Transform と競合しないよう Without で分離する。
    player_query: Query<
        (Entity, &Position, &Transform),
        (With<Player>, Without<Dragon>, Without<TargetMarker>),
    >,
    camera_query: Query<&GlobalTransform, (With<Camera3d>, Without<Player>)>,
    dragon_query: Query<(Entity, &GlobalTransform, &Character), (With<Dragon>, Without<Player>)>,
    mut marker_query: Query<
        (Entity, &mut Transform, &mut Visibility),
        With<TargetMarker>,
    >,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // ゲーム中以外・ポーズ中は出さない。
    let in_game = app_state
        .map(|state| *state.get() == crate::AppState::InGame)
        .unwrap_or(false);
    let paused = pause_menu.open;

    // ホーミング剣と同じ照準判定でロック対象を求める。
    let locked_center = if in_game && !paused {
        locked_marker_center(&player_query, &camera_query, &dragon_query)
    } else {
        None
    };

    // マーカーの表示/非表示と追従。
    let pulse = 1.0 + MARKER_PULSE_AMPLITUDE * (time.elapsed_secs() * MARKER_PULSE_SPEED).sin();
    match (locked_center, marker_query.single_mut()) {
        (Some(center), Ok((_, mut marker_transform, mut visibility))) => {
            marker_transform.translation = center;
            marker_transform.scale = Vec3::splat(pulse);
            *visibility = Visibility::Inherited;
        }
        (Some(center), Err(_)) => {
            spawn_target_marker(&mut commands, &mut meshes, &mut materials, center);
        }
        (None, Ok((_, _, mut visibility))) => {
            *visibility = Visibility::Hidden;
        }
        (None, Err(_)) => {}
    }
}

/// ホーミング剣が実際に狙う敵（照準コーン内のドラゴン）の
/// 胴体中央のワールド座標を返す。狙いが無ければ None。
fn locked_marker_center(
    player_query: &Query<
        (Entity, &Position, &Transform),
        (With<Player>, Without<Dragon>, Without<TargetMarker>),
    >,
    camera_query: &Query<&GlobalTransform, (With<Camera3d>, Without<Player>)>,
    dragon_query: &Query<(Entity, &GlobalTransform, &Character), (With<Dragon>, Without<Player>)>,
) -> Option<Vec3> {
    let (player_entity, position, transform) = player_query.single().ok()?;
    let (dragon_entity, dragon_global, dragon_character) = dragon_query.single().ok()?;
    let dragon_pos = dragon_global.translation();

    let aim_forward = camera_query
        .single()
        .ok()
        .map(|camera| {
            let forward = camera.forward();
            Vec3::new(forward.x, 0.0, forward.z)
        })
        .filter(|forward| forward.length_squared() > 1e-4)
        .unwrap_or_else(|| transform.rotation * Vec3::NEG_Z);

    let target = homing_sword_target(
        Some((dragon_entity, dragon_pos)),
        &[],
        aim_forward,
        position.0,
        player_entity,
    );
    (target == dragon_entity).then(|| {
        // ドラゴン原点は足元すれすれなので、ヒットボックスの
        // 垂直半分を足して胴体中央へ置く。
        Vec3::new(
            dragon_pos.x,
            dragon_pos.y - dragon_feet_offset() + hit_half_size(dragon_character).y + MARKER_HEIGHT,
            dragon_pos.z,
        )
    })
}

/// リング＋スポークのマーカーを一度だけ生成する。
fn spawn_target_marker(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    feet: Vec3,
) {
    let material = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.15, 0.1, 0.85),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });

    let root = commands
        .spawn((
            TargetMarker,
            GameplayEntity,
            Transform::from_translation(feet),
            GlobalTransform::from_translation(feet),
            Visibility::Inherited,
        ))
        .id();

    commands.entity(root).with_children(|parent| {
        // 赤いリング（Annulus は XY 平面なので X 軸 -90° で地面に寝かせる）。
        parent.spawn((
            Mesh3d(meshes.add(Annulus::new(MARKER_INNER_RADIUS, MARKER_OUTER_RADIUS))),
            MeshMaterial3d(material.clone()),
            Transform::from_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
        ));

        // 放射状のスポーク：リングの外側へ一定角度ごとに伸びる棒。
        for i in 0..MARKER_RAY_COUNT {
            let angle = i as f32 * std::f32::consts::TAU / MARKER_RAY_COUNT as f32;
            let dir = Vec2::new(angle.cos(), angle.sin());
            let distance = MARKER_OUTER_RADIUS + MARKER_RAY_LENGTH * 0.5;
            // 箱の長辺（ローカルZ）を dir へ向ける yaw。
            let yaw = std::f32::consts::FRAC_PI_2 - angle;
            parent.spawn((
                Mesh3d(meshes.add(Cuboid::new(
                    MARKER_RAY_THICKNESS,
                    0.02,
                    MARKER_RAY_LENGTH,
                ))),
                MeshMaterial3d(material.clone()),
                Transform::from_xyz(dir.x * distance, 0.0, dir.y * distance)
                    .with_rotation(Quat::from_rotation_y(yaw)),
            ));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// マーカーは「ホーミング剣がドラゴンを狙う時だけ」出る。
    /// プレイヤー正面（-Z）にドラゴンがいる → 表示、
    /// 背後にいる → 非表示、ドラゴン無し → 非表示を確認する。
    #[test]
    fn target_marker_shows_only_when_the_dragon_is_aimed_at() {
        let build = |dragon_pos: Option<Vec3>| {
            let mut app = App::new();
            app.init_resource::<Assets<Mesh>>()
                .init_resource::<Assets<StandardMaterial>>()
                .init_resource::<PauseMenuState>()
                .insert_resource(Time::<()>::default())
                .insert_resource(State::new(crate::AppState::InGame))
                .add_systems(Update, update_target_marker);

            let player = app
                .world_mut()
                .spawn((
                    Player,
                    Position(Vec3::ZERO),
                    Transform::default(),
                    GlobalTransform::default(),
                ))
                .id();
            let _ = player;
            // カメラ：プレイヤー後方に置き、正面が -Z を向くようにする。
            app.world_mut().spawn((
                Camera3d::default(),
                Transform::from_xyz(0.0, 2.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
                GlobalTransform::from_xyz(0.0, 2.0, 5.0),
            ));
            if let Some(pos) = dragon_pos {
                app.world_mut().spawn((
                    Dragon,
                    GlobalTransform::from_translation(pos),
                    Character::new(
                        1000,
                        1000,
                        0,
                        0,
                        2,
                        Vec3::new(6.0, 20.0, 6.0),
                        crate::gameplay::character::damage::Team::Enemy,
                    ),
                ));
            }
            app.update();
            app
        };

        fn marker_visible(app: &mut App) -> bool {
            let world = app.world_mut();
            let mut query = world.query_filtered::<&Visibility, With<TargetMarker>>();
            query
                .iter(world)
                .next()
                .map(|v| matches!(v, Visibility::Inherited | Visibility::Visible))
                .unwrap_or(false)
        }

        // 正面（-Z方向）にドラゴン → マーカー表示。
        let mut front = build(Some(Vec3::new(0.0, 0.3, -15.0)));
        assert!(marker_visible(&mut front), "正面のドラゴンにマーカーが出ない");

        // 背後（+Z方向）にドラゴン → マーカー非表示。
        let mut behind = build(Some(Vec3::new(0.0, 0.3, 15.0)));
        assert!(!marker_visible(&mut behind), "背後のドラゴンにマーカーが出ている");

        // ドラゴン無し → マーカー非表示。
        let mut none = build(None);
        assert!(!marker_visible(&mut none), "ドラゴン無しでマーカーが出ている");
    }
}
