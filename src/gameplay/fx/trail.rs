//! 剣の斬撃残像とダッシュの軌跡を描くリボンメッシュ。
//!
//! 各ソース（HeldSword の刃・プレイヤーのダッシュ）について
//! 直近の「中心・向き・半長」サンプルを記録し、カメラ方向を向いた
//! リボンメッシュを毎フレーム再構築する。Unity の Trail Renderer 相当。

use std::collections::VecDeque;

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::Indices;
use bevy::prelude::*;
use bevy::render::render_resource::PrimitiveTopology;

use crate::gameplay::player::weapon::{HeldSword, SwordSheath};
use crate::gameplay::{PauseMenuState, Player};

/// 記録する最大サンプル数（時間切れと併用する安全上限）。
const MAX_SAMPLES: usize = 64;
/// サンプルがこれ以下しか動いていない場合は記録しない（静止時のゴミ防止）。
const MIN_SAMPLE_DISTANCE: f32 = 0.004;
/// リボンの半幅係数（half_len に掛ける。小さいほど細い）。
const WIDTH_FACTOR: f32 = 0.6; // やや太く

/// ソース側に付ける「トレイル接続済み」マーカー。
#[derive(Component)]
pub(crate) struct TrailLinked;

#[derive(Clone, Copy, PartialEq)]
enum TrailKind {
    /// 手に持った剣の刃。
    Sword,
    /// プレイヤーのダッシュ残像。
    Dash,
}

impl TrailKind {
    /// サンプルが消えるまでの秒数。
    fn lifetime(self) -> f32 {
        match self {
            TrailKind::Sword => 0.25, // 長く表示
            TrailKind::Dash => 0.12,
        }
    }
}

/// 1サンプル分のリボン断面情報。
#[derive(Clone, Copy)]
struct TrailSample {
    /// リボン中心（ワールド座標）。
    center: Vec3,
    /// リボンの長手方向（剣なら刃方向、ダッシュなら垂直）。
    dir: Vec3,
    /// リボンの半幅に使う長さ（刃長の半分など）。
    half_len: f32,
    /// 記録時刻（秒）。寿命切れの判定に使う。
    time: f32,
}

/// リボンメッシュエンティティ側のコンポーネント。
#[derive(Component)]
pub(crate) struct RibbonTrail {
    source: Entity,
    kind: TrailKind,
    mesh: Handle<Mesh>,
    samples: VecDeque<TrailSample>,
    /// `blade_base`/`blade_tip` ソケットの解決状態。
    /// glTF の非同期ロード中は未解決のまま推定値へフォールバックし、
    /// 見つかり次第ソケットの実座標を使う。`sockets_searched` が true
    /// になった後は再検索しない（ソケット非搭載モデル対策）。
    blade_base: Option<Entity>,
    blade_tip: Option<Entity>,
    sockets_searched: bool,
}

fn trail_material(kind: TrailKind) -> StandardMaterial {
    let base_color = match kind {
        TrailKind::Sword => Color::WHITE, // 頂点色で制御
        TrailKind::Dash => Color::srgb(0.5, 0.7, 1.0),
    };
    StandardMaterial {
        base_color: base_color,
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        emissive: LinearRgba::new(0.5, 0.3, 0.1, 1.0), // 全体的に発光
        ..default()
    }
}

/// ソースエンティティにトレイルを接続し、リボンエンティティを生成する。
pub fn ensure_trail_ribbons(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    sword_sources: Query<Entity, (With<HeldSword>, Without<TrailLinked>)>,
    player_sources: Query<Entity, (With<Player>, Without<TrailLinked>, Without<HeldSword>)>,
) {
    for source in sword_sources.iter() {
        commands.entity(source).insert(TrailLinked);
        spawn_ribbon(
            &mut commands,
            &mut meshes,
            &mut materials,
            source,
            TrailKind::Sword,
        );
    }
    for source in player_sources.iter() {
        commands.entity(source).insert(TrailLinked);
        spawn_ribbon(
            &mut commands,
            &mut meshes,
            &mut materials,
            source,
            TrailKind::Dash,
        );
    }
}

fn spawn_ribbon(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    source: Entity,
    kind: TrailKind,
) {
    let mesh = meshes.add(Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    ));
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(materials.add(trail_material(kind))),
        Transform::IDENTITY,
        Visibility::Hidden,
        RibbonTrail {
            source,
            kind,
            mesh,
            samples: VecDeque::with_capacity(MAX_SAMPLES),
            blade_base: None,
            blade_tip: None,
            sockets_searched: false,
        },
    ));
}

/// ソースの速度がこれ以上のときだけダッシュサンプルを記録する。
const DASH_MIN_SPEED: f32 = 5.0;
/// 剣の刃の全長（メートル）。weapon.rs の SWORD_MODEL_SCALE=0.15 と
/// グリップ位置 z=1.2・刃先まで約7ユニットからの実測推定値。
const SWORD_BLADE_LENGTH: f32 = 0.95;

pub fn update_trails(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut meshes: ResMut<Assets<Mesh>>,
    transforms: Query<&GlobalTransform>,
    velocities: Query<&LinearVelocity>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    children: Query<&Children>,
    names: Query<&Name>,
    // 剣が背中に収納されているか（収納中はトレイルを出さない）。
    sheathed_swords: Query<&SwordSheath>,
    mut trails: Query<(Entity, &mut RibbonTrail, &mut Visibility)>,
) {
    if pause_menu.open {
        return;
    }
    let Some(camera) = cameras.iter().next() else {
        return;
    };
    let cam_pos = camera.translation();
    let now = time.elapsed_secs();

    for (entity, mut trail, mut visibility) in &mut trails {
        // 寿命切れのサンプルを捨てる（ダッシュ後に残像が残り続けないように）。
        let lifetime = trail.kind.lifetime();
        trail.samples.retain(|s| now - s.time <= lifetime);

        let Ok(source_transform) = transforms.get(trail.source) else {
            commands.entity(entity).despawn();
            continue;
        };

        // 剣が背中に収納されている間はサンプルを記録しない
        // （背中に刺さった剣からトレイルが伸びるのを防ぐ）。
        // 既存サンプルも消してリボンを即座に消す。
        let sword_sheathed = trail.kind == TrailKind::Sword
            && sheathed_swords
                .get(trail.source)
                .is_ok_and(|sheath| sheath.state.is_on_back());
        if sword_sheathed {
            trail.samples.clear();
        }

        let sample = match trail.kind {
            TrailKind::Sword if sword_sheathed => None,
            TrailKind::Sword => {
                // blade_base/blade_tip ソケットがあれば実座標を使う。
                // glTF ロード完了までは推定値（刃先 -Z 推定）で代用する。
                if !trail.sockets_searched {
                    trail.blade_base = crate::blender_pipeline::sockets::find_socket_recursive(
                        trail.source,
                        crate::blender_pipeline::sockets::SOCKET_BLADE_BASE,
                        &children,
                        &names,
                    );
                    trail.blade_tip = crate::blender_pipeline::sockets::find_socket_recursive(
                        trail.source,
                        crate::blender_pipeline::sockets::SOCKET_BLADE_TIP,
                        &children,
                        &names,
                    );
                    // 両方見つかった時点で確定。片方だけでも採用する。
                    if trail.blade_base.is_some() || trail.blade_tip.is_some() {
                        trail.sockets_searched = true;
                    }
                }
                let socket_span = match (trail.blade_base, trail.blade_tip) {
                    (Some(base), Some(tip)) => transforms
                        .get(base)
                        .ok()
                        .zip(transforms.get(tip).ok())
                        .map(|(b, t)| (b.translation(), t.translation())),
                    _ => None,
                };
                match socket_span {
                    Some((base_pos, tip_pos)) => {
                        let delta = tip_pos - base_pos;
                        let len = delta.length();
                        if len < 0.05 {
                            None
                        } else {
                            Some(TrailSample {
                                center: (base_pos + tip_pos) * 0.5,
                                dir: delta / len,
                                half_len: len * 0.5,
                                time: now,
                            })
                        }
                    }
                    None => {
                        let pos = source_transform.translation();
                        // 刃はソードモデルの -Z 方向（weapon.rs のキャリブレーションと同じ）。
                        let dir = (source_transform.rotation() * Vec3::NEG_Z).normalize_or_zero();
                        if dir.length_squared() < 0.5 {
                            None
                        } else {
                            let center = pos + dir * (SWORD_BLADE_LENGTH * 0.5);
                            Some(TrailSample {
                                center,
                                dir,
                                half_len: SWORD_BLADE_LENGTH * 0.5,
                                time: now,
                            })
                        }
                    }
                }
            }
            TrailKind::Dash => {
                let horizontal = velocities
                    .get(trail.source)
                    .map(|v| Vec3::new(v.x, 0.0, v.z).length())
                    .unwrap_or(0.0);
                if horizontal < DASH_MIN_SPEED {
                    None
                } else {
                    let pos = source_transform.translation();
                    Some(TrailSample {
                        center: pos + Vec3::Y * 0.85,
                        dir: Vec3::Y,
                        half_len: 0.35,
                        time: now,
                    })
                }
            }
        };

        if let Some(sample) = sample {
            let moved = trail
                .samples
                .back()
                .is_none_or(|last| (last.center - sample.center).length() > MIN_SAMPLE_DISTANCE);
            if moved {
                trail.samples.push_back(sample);
                if trail.samples.len() > MAX_SAMPLES {
                    trail.samples.pop_front();
                }
            }
        }

        if trail.samples.len() < 2 {
            *visibility = Visibility::Hidden;
            continue;
        }
        *visibility = Visibility::Inherited;

        if let Some(mut mesh) = meshes.get_mut(&trail.mesh) {
            *mesh = build_ribbon_mesh(&trail.samples, cam_pos);
        }
    }
}

/// サンプル列からカメラ向きリボンメッシュを構築する。
fn build_ribbon_mesh(samples: &VecDeque<TrailSample>, cam_pos: Vec3) -> Mesh {
    let n = samples.len();
    let mut positions = Vec::with_capacity(n * 2);
    let mut normals = Vec::with_capacity(n * 2);
    let mut uvs = Vec::with_capacity(n * 2);
    let mut colors = Vec::with_capacity(n * 2);
    let mut indices = Vec::with_capacity((n - 1) * 6);

    for (i, sample) in samples.iter().enumerate() {
        // 新しいサンプルほど不透明・太い。先頭（最古）は幅0で消える。
        let envelope = ((i + 1) as f32 / n as f32).powf(1.2); // よりゆっくり薄く
        let half_width = sample.half_len * WIDTH_FACTOR * envelope;

        let to_cam = (cam_pos - sample.center).normalize_or_zero();
        // 刃方向をカメラ平面に射影した幅方向。
        let mut width_dir = sample.dir - to_cam * sample.dir.dot(to_cam);
        if width_dir.length_squared() < 0.01 {
            // 刃がカメラを正面に向いている場合は任意の垂直な方向を使う。
            width_dir = sample.dir.cross(Vec3::Y);
            width_dir = width_dir - to_cam * width_dir.dot(to_cam);
        }
        let width_dir = width_dir.normalize_or(Vec3::X);

        let offset = width_dir * half_width;
        positions.push(sample.center - offset);
        positions.push(sample.center + offset);
        normals.push(-to_cam);
        normals.push(-to_cam);
        uvs.push([0.0, 0.0]);
        uvs.push([1.0, 0.0]);

        // グラデーション色: 刃先（UV=0）は白/黄色、柄側（UV=1）はオレンジ/赤
        // 新しいサンプルほど明るく、古いサンプルほど暗く
        let age_t = (i + 1) as f32 / n as f32; // 0=最古, 1=最新
        let color0 = trail_color(age_t, 0.0); // 刃先側
        let color1 = trail_color(age_t, 1.0); // 柄側
        colors.push(color0);
        colors.push(color1);

        if i > 0 {
            let a = (i - 1) * 2;
            let b = a + 1;
            let c = i * 2;
            let d = c + 1;
            indices
                .extend_from_slice(&[a as u32, b as u32, d as u32, a as u32, d as u32, c as u32]);
        }
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

/// トレイルの色を計算: age_tは年齢（0=最古, 1=最新）、width_tは幅方向（0=刃先, 1=柄）
fn trail_color(age_t: f32, width_t: f32) -> [f32; 4] {
    // age_t: 新しいほど明るく（白〜黄色）、古いほど暗く（オレンジ〜赤）
    // width_t: 刃先は白/黄色、柄はオレンジ/赤

    let base = if width_t < 0.5 {
        // 刃先側: 白〜黄色
        Vec3::new(1.0, 0.9 + age_t * 0.1, 0.5 + age_t * 0.5)
    } else {
        // 柄側: オレンジ〜赤
        Vec3::new(1.0, 0.3 + age_t * 0.2, 0.1)
    };

    // 年齢による明度調整
    let brightness = 0.5 + age_t * 0.5;
    let color = base * brightness;

    // アルファ: 新しいほど不透明
    let alpha = 0.2 + age_t * 0.35;

    [color.x, color.y, color.z, alpha]
}
