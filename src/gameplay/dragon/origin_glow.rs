//! ドラゴン攻撃の「発生パーツ」に追従する起点グロー。
//!
//! 地面マーカー（TelegraphMarker）が「どこを避けるか」を示すのに対し、
//! こちらは「どのパーツから攻撃が出るか」を示す層。
//! テレグラフ開始時に攻撃を出すボーン（頭・尾先端・脚・胸）へ
//! 金色のジャイロリング＋ポイントライト＋発光コアを追従させ、
//! 攻撃発動が近づくほど明るく脈動させる。
//!
//! リグ・アニメーションには依存せず、ボーンの `Name` と
//! `GlobalTransform` だけで追従する（[C1] と同じ原則）。
//!
//! 追従は「子ビジュアル側の Transform をワールド座標で直接書く」
//! 方式を取る。ルートは原点固定にして、リング/コア/ライトの
//! 各子がボーン位置をローカル座標として受け持つ。これにより
//! `&mut Transform` を触るクエリが1系統だけになり、
//! Bevy のクエリ競合（B0001）を構造的に回避できる。

use bevy::math::primitives::{Annulus, Sphere};
use bevy::prelude::*;

use crate::gameplay::player::animation::collect_descendants;
use crate::gameplay::{Dragon, GameplayEntity, PauseMenuState};

use super::{DragonAct, TelegraphKind};

/// グローを追従させるドラゴンのパーツ種別。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OriginPart {
    /// 顎・口元（Bite / Breath）。
    Head,
    /// 尾の先端（TailSweep）。
    TailTip,
    /// 胸・胴体（Swoop など全身技）。
    Chest,
    /// 後肢（Root.001.*/LowerLeg.*）。Charge の踏み込みに対応。
    Hindleg,
}

impl OriginPart {
    /// アクションごとの「攻撃の出どころ」パーツ。
    fn for_act(act: DragonAct) -> Self {
        match act {
            DragonAct::Breath | DragonAct::Bite => Self::Head,
            DragonAct::TailSweep => Self::TailTip,
            DragonAct::Charge => Self::Hindleg,
            _ => Self::Chest,
        }
    }

    /// ボーン名の探索優先順位（完全一致を先に、prefix を後に）。
    /// 末尾が `.` の要素は単純な前方一致、それ以外は
    /// 「名前一致 or `名前.` 始まり」（`header` のような誤爆を防ぐ）。
    fn matchers(self) -> (&'static [&'static str], &'static [&'static str]) {
        match self {
            Self::Head => (
                &["head", "jaw", "mouth"],
                &["head", "jaw", "mouth", "tongue"],
            ),
            Self::Chest => (&["chest", "spine", "hip"], &["chest", "spine"]),
            Self::Hindleg => (&[], &["Root.001.", "LowerLeg."]),
            Self::TailTip => (&[], &[]), // 専用ロジック
        }
    }

    /// ボーンが見つからない時のフォールバック高さオフセット [m]。
    fn fallback_height(self) -> f32 {
        match self {
            Self::Head => 3.2,
            Self::Chest => 2.2,
            Self::Hindleg => 0.9,
            Self::TailTip => 1.2,
        }
    }

    /// リングの基準スケール。パーツの大きさに合わせる。
    fn ring_scale(self) -> f32 {
        match self {
            Self::Head => 0.55,
            Self::TailTip => 0.8,
            Self::Chest => 1.0,
            Self::Hindleg => 0.6,
        }
    }
}

/// テレグラフ中、攻撃発生パーツを追従する起点グローのルート。
/// ルート自体は原点固定で、Transform は一切更新しない。
#[derive(Component)]
pub struct AttackOriginGlow {
    /// 追従対象のドラゴン entity。
    pub dragon: Entity,
    /// ボーン解決に失敗した時のフォールバック位置（ドラゴン原点＋高さ）。
    pub fallback: Vec3,
    pub part: OriginPart,
    /// 全体タイマー（= テレグラフ時間＋発射遅延）。
    pub timer: Timer,
    /// 予兆の色クラス（発光色の分岐用）。
    pub kind: TelegraphKind,
    /// 脈動の位相ずらし用シード。
    pub seed: f32,
    /// ボーン未検出のフォールバック警告を出したか。
    pub warned_fallback: bool,
}

/// グローの子ビジュアル1枚分の役割と固有パラメータ。
#[derive(Component)]
pub(crate) enum OriginGlowPart {
    /// ジャイロスコープ状に回転する発光リング。
    Ring {
        /// ローカル空間での回転軸（単位ベクトル）。
        axis: Vec3,
        /// 回転速度 [rad/s]。
        spin: f32,
        /// 初期姿勢。`base_rotation * axis_angle(axis, angle)` で回す。
        base_rotation: Quat,
        /// 脈動の位相ずらし。
        phase: f32,
        /// 基準スケール。
        base_scale: f32,
        /// 使用するマテリアル（アルファ脈動の更新用）。
        material: Handle<StandardMaterial>,
    },
    /// 中心の発光コア球。
    Core {
        /// 基準スケール。
        base_scale: f32,
        /// 使用するマテリアル（アルファ脈動の更新用）。
        material: Handle<StandardMaterial>,
    },
    /// 追従するポイントライト。
    Light,
}

/// 予兆クラスごとの発光色。
/// パリィ可能はユーザー要望の「黄金」、他はテレグラフ色に合わせる。
fn glow_color(kind: TelegraphKind) -> Color {
    match kind {
        TelegraphKind::Parryable => Color::srgba(1.0, 0.74, 0.28, 1.0),
        TelegraphKind::Interruptible => Color::srgba(0.45, 0.75, 1.0, 1.0),
        TelegraphKind::Unparryable => Color::srgba(1.0, 0.25, 0.15, 1.0),
    }
}

/// HDR 寄りの発色で Bloom に拾わせるため、リニア色に輝度ブーストを
/// 掛けて StandardMaterial の base_color に書き戻す。
fn boosted_material_color(kind: TelegraphKind, boost: f32, alpha: f32) -> Color {
    let base = glow_color(kind).to_linear();
    Color::LinearRgba(LinearRgba::new(
        base.red * boost,
        base.green * boost,
        base.blue * boost,
        alpha,
    ))
}

/// 攻撃発生パーツへ追従する起点グローを生成する。
/// `duration_secs` にはテレグラフ時間（＋Breath の発射遅延）を渡す。
pub(crate) fn spawn_attack_origin_glow(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    dragon: Entity,
    act: DragonAct,
    origin: Vec3,
    duration_secs: f32,
) {
    if !crate::gameplay::constants::DRAGON_ATTACK_ORIGIN_GLOW {
        return;
    }
    let part = OriginPart::for_act(act);
    let kind = act.telegraph_kind();
    let tint = glow_color(kind);
    let radius = part.ring_scale();
    let fallback = origin + Vec3::Y * part.fallback_height();
    let seed = (act as u8 as f32) * 1.73 + 0.4;
    info!(
        "[OriginGlow] spawn act={:?} part={:?} kind={:?} dur={:.2}s",
        act, part, kind, duration_secs
    );

    // Add 合成＋HDR 寄りの発色で Bloom に拾わせる。
    // リングは1枚ごとに別マテリアルにして、位相の違う明滅を
    // 個別に出せるようにする（共有だと全リングが同時に脈動して
    // 「板が3枚」感が出てしまう）。
    let ring_mats: Vec<Handle<StandardMaterial>> = (0..3)
        .map(|_| {
            materials.add(StandardMaterial {
                base_color: tint.with_alpha(0.0),
                unlit: true,
                alpha_mode: AlphaMode::Add,
                cull_mode: None,
                ..default()
            })
        })
        .collect();
    let core_mat = materials.add(StandardMaterial {
        base_color: tint.with_alpha(0.0),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        ..default()
    });

    let annulus = meshes.add(Annulus::new(0.78, 1.0));
    let sphere = meshes.add(Sphere::new(0.14));

    // ルートは原点固定。子の Transform はワールド座標を直接受け持つ
    // ため、ドラゴンの移動・アニメーションに追従できる。
    let glow = commands
        .spawn((
            GameplayEntity,
            AttackOriginGlow {
                dragon,
                fallback,
                part,
                timer: Timer::from_seconds(duration_secs.max(0.1), TimerMode::Once),
                kind,
                seed,
                warned_fallback: false,
            },
            Transform::default(),
            Visibility::Inherited,
        ))
        .id();

    // ジャイロリング3枚: 互いに直交する面を異なる軸で回し、
    // どの角度から見ても「立体的な光の輪」に見えるようにする。
    let ring_specs: [(Quat, Vec3, f32, f32); 3] = [
        // XY 平面（既定）を X 軸で前転。
        (Quat::IDENTITY, Vec3::X, 2.4, 0.0),
        // YZ 平面（Y軸90°回転）を Z 軸で回転。
        (
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            Vec3::Z,
            -1.9,
            2.1,
        ),
        // XZ 平面（X軸90°回転）を Y 軸で回転。
        (
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            Vec3::Y,
            1.5,
            4.2,
        ),
    ];
    for (i, (base_rotation, axis, spin, phase)) in ring_specs.iter().enumerate() {
        let scale = radius * if i == 1 { 0.82 } else { 1.0 };
        let mat = ring_mats[i].clone();
        commands.entity(glow).with_child((
            OriginGlowPart::Ring {
                axis: *axis,
                spin: *spin,
                base_rotation: *base_rotation,
                phase: *phase,
                base_scale: scale,
                material: mat.clone(),
            },
            Mesh3d(annulus.clone()),
            MeshMaterial3d(mat),
            Transform::default(),
            Visibility::Inherited,
        ));
    }

    // 中心の発光コア：小さな球が呼吸するように明滅する。
    commands.entity(glow).with_child((
        OriginGlowPart::Core {
            base_scale: radius * 0.55,
            material: core_mat.clone(),
        },
        Mesh3d(sphere),
        MeshMaterial3d(core_mat),
        Transform::default(),
        Visibility::Inherited,
    ));

    // 追従ポイントライト：ボーンを実際に照らして「光っている」
    // 立体感を出す。テレグラフ終盤に向けて強くなる。
    commands.entity(glow).with_child((
        OriginGlowPart::Light,
        PointLight {
            color: tint,
            intensity: 0.0,
            range: 7.0,
            ..default()
        },
        Transform::default(),
        Visibility::Inherited,
    ));
}

/// ボーン名が `wanted` に一致するか。
/// 末尾 `.` の prefix は前方一致、それ以外は「名前一致 or `名前.` 始まり」。
fn bone_name_matches(name: &str, wanted: &str) -> bool {
    if wanted.ends_with('.') {
        return name.starts_with(wanted);
    }
    name == wanted
        || name
            .strip_prefix(wanted)
            .is_some_and(|rest| rest.starts_with('.'))
}

/// グローの対象パーツのボーン位置を解決する。
/// TailTip は「ドラゴン原点から最も遠い tail.* ボーン」＝尾先端。
/// それ以外は `matchers` の優先順位で最初に見つかったボーンを使う。
fn resolve_part_position(
    glow: &AttackOriginGlow,
    children_query: &Query<&Children>,
    named_transform_query: &Query<(&Name, &GlobalTransform)>,
    dragon_transform_query: &Query<&GlobalTransform, With<Dragon>>,
) -> Option<Vec3> {
    let children = children_query.get(glow.dragon).ok()?;
    let mut descendants = Vec::new();
    collect_descendants(children, children_query, &mut descendants);

    if glow.part == OriginPart::TailTip {
        let origin = dragon_transform_query
            .get(glow.dragon)
            .map(|gt| gt.translation())
            .unwrap_or(glow.fallback);
        let mut best: Option<(f32, Vec3)> = None;
        for entity in descendants.iter().copied() {
            let Ok((name, gt)) = named_transform_query.get(entity) else {
                continue;
            };
            if !name.as_str().starts_with("tail") {
                continue;
            }
            let pos = gt.translation();
            let dist_sq = pos.distance_squared(origin);
            if best.is_none_or(|(best_d, _)| dist_sq > best_d) {
                best = Some((dist_sq, pos));
            }
        }
        return best.map(|(_, pos)| pos);
    }

    let (exact, prefixes) = glow.part.matchers();
    // 完全一致を全 prefix より優先する。
    for wanted in exact.iter().chain(prefixes.iter()) {
        let mut fallback = None;
        for entity in descendants.iter().copied() {
            let Ok((name, gt)) = named_transform_query.get(entity) else {
                continue;
            };
            if !bone_name_matches(name.as_str(), wanted) {
                continue;
            }
            let pos = gt.translation();
            if name.as_str() == *wanted {
                return Some(pos);
            }
            if fallback.is_none() {
                fallback = Some(pos);
            }
        }
        if let Some(pos) = fallback {
            return Some(pos);
        }
    }
    None
}

/// 起点グローの子ビジュアルをボーン位置へ追従させ、
/// 時間とともに明るく脈動させる。
/// ポーズ中はタイマー・アニメーションともに停止する。
pub(crate) fn update_attack_origin_glows(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    children_query: Query<&Children>,
    named_transform_query: Query<(&Name, &GlobalTransform)>,
    dragon_transform_query: Query<&GlobalTransform, With<Dragon>>,
    mut glows: Query<(Entity, &mut AttackOriginGlow, &Children), Without<OriginGlowPart>>,
    mut parts: Query<
        (&mut Transform, &mut OriginGlowPart, Option<&mut PointLight>),
        Without<AttackOriginGlow>,
    >,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if pause_menu.open {
        return;
    }

    for (entity, mut glow, children) in &mut glows {
        glow.timer.tick(time.delta());
        if glow.timer.is_finished() {
            // 子は despawn() で一緒に消える（Bevy 0.19 は子孫も畳む）。
            commands.entity(entity).despawn();
            continue;
        }

        // ボーン追従：見つからなければスポーン時のフォールバック位置。
        let resolved = resolve_part_position(
            &glow,
            &children_query,
            &named_transform_query,
            &dragon_transform_query,
        );
        let pos = resolved.unwrap_or(glow.fallback);
        if resolved.is_none() && !glow.warned_fallback {
            glow.warned_fallback = true;
            warn!(
                "[OriginGlow] bone not found for {:?}, using fallback {:?}",
                glow.part, glow.fallback
            );
        }

        // テレグラフ進行度 0→1。終盤ほど明るく速く脈動する。
        let total = glow.timer.duration().as_secs_f32().max(0.01);
        let progress = (glow.timer.elapsed_secs() / total).clamp(0.0, 1.0);
        let charge = progress * progress * (3.0 - 2.0 * progress); // smoothstep
        let elapsed = glow.timer.elapsed_secs();
        let shimmer = 0.82 + 0.18 * (elapsed * 31.0 + glow.seed * 7.0).sin();

        for child in children.iter() {
            let Ok((mut transform, mut part, light)) = parts.get_mut(child) else {
                continue;
            };
            // 子の Transform はワールド座標を直接受け持つ
            // （ルートは原点固定なのでローカル=ワールド）。
            transform.translation = pos;
            match &mut *part {
                OriginGlowPart::Ring {
                    axis,
                    spin,
                    base_rotation,
                    phase,
                    base_scale,
                    material,
                } => {
                    let angle = *spin * elapsed + *phase;
                    transform.rotation = *base_rotation * Quat::from_axis_angle(*axis, angle);
                    let pulse = 1.0 + 0.08 * (elapsed * 5.5 + *phase).sin();
                    transform.scale = Vec3::splat(*base_scale * pulse);
                    if let Some(mut material) = materials.get_mut(material) {
                        let boost = 0.9 + 1.1 * charge;
                        // 位相を明滅にも混ぜて、3枚のリングが
                        // ばらけて瞬くようにする。
                        let ring_shimmer =
                            0.82 + 0.18 * (elapsed * 31.0 + glow.seed * 7.0 + *phase * 13.0).sin();
                        material.base_color = boosted_material_color(
                            glow.kind,
                            boost,
                            (0.30 + 0.60 * charge) * ring_shimmer,
                        );
                    }
                }
                OriginGlowPart::Core {
                    base_scale,
                    material,
                } => {
                    let pulse = 1.0 + 0.18 * (elapsed * 4.0 + glow.seed).sin();
                    transform.scale = Vec3::splat(*base_scale * pulse);
                    if let Some(mut material) = materials.get_mut(material) {
                        material.base_color = boosted_material_color(
                            glow.kind,
                            0.8 + 0.9 * charge,
                            (0.35 + 0.60 * charge) * shimmer,
                        );
                    }
                }
                OriginGlowPart::Light => {
                    if let Some(mut light) = light {
                        light.intensity = (120.0 + 1500.0 * charge) * shimmer;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// パーツ選択が攻撃ごとに期待どおり割り当てられること。
    #[test]
    fn origin_part_per_act() {
        assert_eq!(OriginPart::for_act(DragonAct::Bite), OriginPart::Head);
        assert_eq!(OriginPart::for_act(DragonAct::Breath), OriginPart::Head);
        assert_eq!(OriginPart::for_act(DragonAct::TailSweep), OriginPart::TailTip);
        assert_eq!(OriginPart::for_act(DragonAct::Charge), OriginPart::Hindleg);
        assert_eq!(OriginPart::for_act(DragonAct::Swoop), OriginPart::Chest);
    }

    /// ボーン名マッチが `header` のような誤爆をしないこと。
    #[test]
    fn bone_name_match_respects_boundary() {
        assert!(bone_name_matches("head", "head"));
        assert!(bone_name_matches("head.002", "head"));
        assert!(!bone_name_matches("header", "head"));
        assert!(bone_name_matches("shoulder.L", "shoulder."));
        assert!(!bone_name_matches("shoulderX", "shoulder."));
    }

    /// グローがスポーンされ、寿命後に子ごと消えること。
    #[test]
    fn glow_spawns_and_despawns_with_children() {
        fn spawn_for_test(
            mut commands: Commands,
            mut meshes: ResMut<Assets<Mesh>>,
            mut materials: ResMut<Assets<StandardMaterial>>,
        ) {
            let dragon = commands
                .spawn((Transform::default(), GlobalTransform::default()))
                .id();
            spawn_attack_origin_glow(
                &mut commands,
                &mut meshes,
                &mut materials,
                dragon,
                DragonAct::Bite,
                Vec3::new(0.0, 1.0, 0.0),
                0.2,
            );
        }

        let mut app = App::new();
        app.add_plugins((
            bevy::asset::AssetPlugin::default(),
            bevy::time::TimePlugin,
        ))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<PauseMenuState>()
        .add_systems(Update, update_attack_origin_glows);

        let _ = app.world_mut().run_system_once(spawn_for_test);
        app.update();

        let glow_count = |app: &mut App| {
            app.world_mut()
                .query_filtered::<Entity, With<AttackOriginGlow>>()
                .iter(app.world())
                .count()
        };
        assert_eq!(glow_count(&mut app), 1);
        // 子（リング3枚）も存在する。
        let ring_count = app
            .world_mut()
            .query_filtered::<Entity, With<OriginGlowPart>>()
            .iter(app.world())
            .count();
        assert_eq!(ring_count, 5);

        for _ in 0..120 {
            app.update();
            if glow_count(&mut app) == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(glow_count(&mut app), 0);
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<OriginGlowPart>>()
                .iter(app.world())
                .count(),
            0
        );
    }
}
