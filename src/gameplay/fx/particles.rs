//! GPUパーティクル(bevy_hanabi)によるヒット・スキル・着地のエフェクト。
//!
//! エフェクトアセットは起動時にコードで構築し、発生箇所では
//! [`spawn_effect`] でエンティティを1つ生やすだけにする。
//! 使い捨てエフェクトは [`FxLifetime`] で自動消去される。

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy_hanabi::prelude::*;
use bevy_hanabi::AlphaMode;

/// bevy_ui の Gradient と衝突するため明示的に修飾する。
use bevy_hanabi::Gradient as HanabiGradient;

/// 生成済みエフェクトアセットと共有テクスチャ/メッシュ。
///
/// 外部素材（ローポリ片メッシュ・リング/フリップブックテクスチャ等）が
/// 届いたら、ここのハンドルをパス差し替えするだけで見た目を移行できる
/// ように集約している。現時点のメッシュ・テクスチャはすべてコード生成の
/// 暫定品（`debris_shard_mesh` / `ring_particle_image` 参照）。
#[derive(Resource)]
pub struct FxAssets {
    pub hit_ice: Handle<EffectAsset>,
    pub hit_player: Handle<EffectAsset>,
    pub skill: Handle<EffectAsset>,
    pub breath: Handle<EffectAsset>,
    pub dust: Handle<EffectAsset>,
    /// パリィ成功時の専用リング（半径方向へ広がる同心円）。
    pub parry_ring: Handle<EffectAsset>,
    /// ガード中の淡い粒子と被弾ブロックの火花（シアン系）。
    pub guard: Handle<EffectAsset>,
    /// 着地時のショックウェーブリング（砂煙）。
    pub landing_ring: Handle<EffectAsset>,
    /// メッシュパーティクルの破片バースト（暫定メッシュ使用）。
    pub debris: Handle<EffectAsset>,
    /// ドラゴン出現時の黒い霧（`DRAGON_SPAWN_FOG_ENABLED` で制御）。
    pub fog: Handle<EffectAsset>,
    /// ソフトな円形パーティクルテクスチャ（バースト系エフェクト共通）。
    pub soft_particle: Handle<Image>,
    /// リング状パーティクルテクスチャ（ParryRing/LandingRing 共通）。
    pub ring_particle: Handle<Image>,
    /// メッシュパーティクル用の暫定破片メッシュ。
    /// M作成の氷片・岩片メッシュが届いたらここを差し替える。
    pub debris_shard: Handle<Mesh>,
}

/// 使い捨てエフェクトの生存時間。切れたらエンティティを消す。
#[derive(Component)]
pub struct FxLifetime(pub Timer);

#[derive(Clone, Copy)]
pub enum FxKind {
    /// プレイヤーが敵に当てたときの氷の火花。
    HitIce,
    /// 敵の攻撃がプレイヤーに当たったときの火花。
    HitPlayer,
    /// スキル発動時の衝撃波。
    Skill,
    /// ドラゴンのブレス攻撃の火炎。
    Breath,
    /// 着地・ダッシュ時の砂埃。
    Dust,
    /// パリィ成功時の専用リング（`fx_parry_effect_enabled` で制御）。
    ParryRing,
    /// ガードチャージ中のオーラ粒子／ガードで受け止めた時の火花
    /// （`fx_hit_particles_enabled` で制御）。
    Guard,
    /// 着地時のショックウェーブリング（`fx_landing_enabled` で制御）。
    LandingRing,
    /// メッシュパーティクルの破片（`fx_mesh_particles_enabled` で制御）。
    Debris,
    /// ドラゴン出現時の黒い霧（scene.rs の `DRAGON_SPAWN_FOG_ENABLED` で制御）。
    /// 他のエフェクトより長く残るため `spawn_effect_lifetime` で使う。
    Fog,
}

/// 32x32 の放射グラデーション（中心が白く外周が透明）。
pub(crate) fn soft_particle_image() -> Image {
    const SIZE: u32 = 64;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let center = (SIZE as f32 - 1.0) * 0.5;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt() / (SIZE as f32 * 0.5);
            // 滑らかなフォールオフ（smoothstep風）。
            let t = (1.0 - dist).clamp(0.0, 1.0);
            let a = t * t * (3.0 - 2.0 * t);
            data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

fn color_gradient(stops: &[(f32, Vec4)]) -> HanabiGradient<Vec4> {
    let mut gradient = HanabiGradient::new();
    for &(ratio, color) in stops {
        gradient.add_key(ratio, color);
    }
    gradient
}

fn size_gradient(stops: &[(f32, Vec3)]) -> HanabiGradient<Vec3> {
    let mut gradient = HanabiGradient::new();
    for &(ratio, size) in stops {
        gradient.add_key(ratio, size);
    }
    gradient
}

/// ワンショットのバースト系エフェクトを構築する。
/// `alpha_mode` は火花・炎系に `AlphaMode::Add`（加算合成で発光感）、
/// 砂埃・煙系に `AlphaMode::Blend`（通常合成）を渡す。
/// `roundness` は板ポリの角を丸める度合い（1.0=完全な楕円、0.0=矩形）。
#[allow(clippy::too_many_arguments)]
fn burst_effect(
    name: &str,
    capacity: u32,
    count: u32,
    speed: (f32, f32),
    lifetime: (f32, f32),
    drag: f32,
    gravity: Vec3,
    color_stops: &[(f32, Vec4)],
    size_stops: &[(f32, Vec3)],
    alpha_mode: AlphaMode,
    roundness: f32,
) -> EffectAsset {
    let writer = ExprWriter::new();

    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0f32).expr());
    let init_lifetime = SetAttributeModifier::new(
        Attribute::LIFETIME,
        writer
            .lit(lifetime.0)
            .uniform(writer.lit(lifetime.1))
            .expr(),
    );
    let init_pos = SetPositionSphereModifier {
        center: writer.lit(Vec3::ZERO).expr(),
        radius: writer.lit(0.15f32).expr(),
        dimension: ShapeDimension::Volume,
    };
    let init_vel = SetVelocitySphereModifier {
        center: writer.lit(Vec3::ZERO).expr(),
        speed: writer.lit(speed.0).uniform(writer.lit(speed.1)).expr(),
    };
    let drag = writer.lit(drag).expr();
    let gravity_expr = writer.lit(gravity).expr();
    let texture_slot = writer.lit(0u32).expr();
    let roundness_expr = writer.lit(roundness).expr();

    let mut module = writer.finish();
    module.add_texture_slot("soft");

    let effect = EffectAsset::new(
        capacity,
        SpawnerSettings::once(CpuValue::Single(count as f32)),
        module,
    )
    .with_name(name)
    .init(init_age)
    .init(init_lifetime)
    .init(init_pos)
    .init(init_vel)
    .update(LinearDragModifier::new(drag))
    .update(AccelModifier::new(gravity_expr))
    .render(ColorOverLifetimeModifier::new(color_gradient(color_stops)))
    .render(SizeOverLifetimeModifier {
        gradient: size_gradient(size_stops),
        screen_space_size: false,
    })
    .render(RoundModifier {
        roundness: roundness_expr,
    })
    .render(OrientModifier {
        mode: OrientMode::FaceCameraPosition,
        rotation: None,
    })
    .render(ParticleTextureModifier {
        texture_slot,
        sample_mapping: ImageSampleMapping::ModulateOpacityFromR,
    })
    .with_alpha_mode(alpha_mode);

    effect
}

/// 64x64 のリングテクスチャ（中心から一定半径に明るい帯、両端は滑らかに減衰）。
/// ParryRing / LandingRing の板ポリゴンに貼る暫定テクスチャ。
/// 外部のリング/フリップブック素材が届いたら `FxAssets::ring_particle`
/// の差し替えだけで移行できる。
fn ring_particle_image() -> Image {
    const SIZE: u32 = 64;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let center = (SIZE as f32 - 1.0) * 0.5;
    // 半径はテクスチャ半分を1.0とした正規化値。帯の内外エッジ。
    const INNER: f32 = 0.30;
    const PEAK_IN: f32 = 0.37;
    const PEAK_OUT: f32 = 0.45;
    const OUTER: f32 = 0.54;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt() / (SIZE as f32 * 0.5);
            // 帯の内側は滑らかに立ち上がり、外側は滑らかに減衰する。
            let inner = smooth01((dist - INNER) / (PEAK_IN - INNER));
            let outer = 1.0 - smooth01((dist - PEAK_OUT) / (OUTER - PEAK_OUT));
            let a = (inner * outer).clamp(0.0, 1.0);
            data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

fn smooth01(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 不規則な四面体の破片メッシュ（メッシュパーティクル用の暫定品）。
/// M作成の氷片・岩片メッシュが届いたら `FxAssets::debris_shard` を
/// アセットパスのハンドルへ差し替えるだけで移行できる。
pub(crate) fn debris_shard_mesh() -> Mesh {
    // 頂点は底面1点＋側面3点の細長い破片。スケールはパーティクルの
    // SizeOverLifetime（約0.5→0.15）で調整するためここでは単位程度に作る。
    let positions: [[f32; 3]; 4] = [
        [-0.05, -0.10, 0.02],
        [0.11, 0.04, 0.06],
        [-0.09, 0.09, -0.07],
        [0.02, -0.06, 0.12],
    ];
    // 外向き巻き順（底面→側面→底面裏）。
    let indices = [0u32, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3];
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions.to_vec());
    // bevy_hanabi のメッシュパーティクルは POSITION/UV_0/NORMAL の
    // 3属性が揃ったメッシュしか受け付けず、欠けると
    // 「Vertex buffer layout not present」でパニックする。
    // 破片はテクスチャを使わないのでUVは適当な値でよい。
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
    );
    mesh.insert_indices(Indices::U32(indices.to_vec()));
    mesh.compute_smooth_normals();
    mesh
}

/// 水平リング状に放射される板ポリエフェクトを構築する。
/// パーティクルをリング周上に等間隔で配置し、中心から外向きの等速
/// 初速を与えることで「半径方向へ広がる同心円」を表現する。
#[allow(clippy::too_many_arguments)]
fn ring_effect(
    name: &str,
    capacity: u32,
    count: u32,
    ring_radius: f32,
    speed: (f32, f32),
    lifetime: (f32, f32),
    drag: f32,
    gravity: Vec3,
    color_stops: &[(f32, Vec4)],
    size_stops: &[(f32, Vec3)],
    alpha_mode: AlphaMode,
    roundness: f32,
) -> EffectAsset {
    let writer = ExprWriter::new();

    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0f32).expr());
    let init_lifetime = SetAttributeModifier::new(
        Attribute::LIFETIME,
        writer
            .lit(lifetime.0)
            .uniform(writer.lit(lifetime.1))
            .expr(),
    );
    // リングは発生源の少し上（足元埋め防止）に描く。
    let ring_center = writer.lit(Vec3::new(0.0, 0.08, 0.0)).expr();
    // ShapeDimension::Surface で半径ちょうどの円周上へ散らす。
    let init_pos = SetPositionCircleModifier {
        center: ring_center,
        axis: writer.lit(Vec3::Y).expr(),
        radius: writer.lit(ring_radius).expr(),
        dimension: ShapeDimension::Surface,
    };
    // 中心から円盤内へ射影した放射方向へ初速を与える。
    let init_vel = SetVelocityCircleModifier {
        center: ring_center,
        axis: writer.lit(Vec3::Y).expr(),
        speed: writer.lit(speed.0).uniform(writer.lit(speed.1)).expr(),
    };
    let drag = writer.lit(drag).expr();
    let gravity_expr = writer.lit(gravity).expr();
    let texture_slot = writer.lit(0u32).expr();
    let roundness_expr = writer.lit(roundness).expr();

    let mut module = writer.finish();
    module.add_texture_slot("ring");

    EffectAsset::new(
        capacity,
        SpawnerSettings::once(CpuValue::Single(count as f32)),
        module,
    )
    .with_name(name)
    .init(init_age)
    .init(init_lifetime)
    .init(init_pos)
    .init(init_vel)
    .update(LinearDragModifier::new(drag))
    .update(AccelModifier::new(gravity_expr))
    .render(ColorOverLifetimeModifier::new(color_gradient(color_stops)))
    .render(SizeOverLifetimeModifier {
        gradient: size_gradient(size_stops),
        screen_space_size: false,
    })
    .render(RoundModifier {
        roundness: roundness_expr,
    })
    .render(OrientModifier {
        mode: OrientMode::FaceCameraPosition,
        rotation: None,
    })
    .render(ParticleTextureModifier {
        texture_slot,
        sample_mapping: ImageSampleMapping::ModulateOpacityFromR,
    })
    .with_alpha_mode(alpha_mode)
}

/// [-1,1] のランダム方向ベクトルを返す式（成分ごとに独立した乱数）。
fn rand_dir3(writer: &ExprWriter) -> WriterExpr {
    writer
        .rand(VectorType::VEC3F)
        .mul(writer.lit(2.0f32))
        .sub(writer.lit(1.0f32))
}

/// メッシュパーティクルの破片バーストを構築する。
/// 各パーティクルにランダムな直交基底（AXIS_X/Y/Z）を持たせて
/// 破片メッシュをばらばらの向きで描画する。メッシュ本体は
/// スポーン側が `EffectMesh` コンポーネントで差し替える。
fn debris_effect(
    name: &str,
    capacity: u32,
    count: u32,
    speed: (f32, f32),
    lifetime: (f32, f32),
    color_stops: &[(f32, Vec4)],
    size_stops: &[(f32, Vec3)],
) -> EffectAsset {
    let writer = ExprWriter::new();

    let init_age = SetAttributeModifier::new(Attribute::AGE, writer.lit(0.0f32).expr());
    let init_lifetime = SetAttributeModifier::new(
        Attribute::LIFETIME,
        writer
            .lit(lifetime.0)
            .uniform(writer.lit(lifetime.1))
            .expr(),
    );
    let init_pos = SetPositionSphereModifier {
        center: writer.lit(Vec3::ZERO).expr(),
        radius: writer.lit(0.25f32).expr(),
        dimension: ShapeDimension::Volume,
    };
    // 重心を下にずらして初速を上向きにバイアスする。
    let init_vel = SetVelocitySphereModifier {
        center: writer.lit(Vec3::new(0.0, -0.9, 0.0)).expr(),
        speed: writer.lit(speed.0).uniform(writer.lit(speed.1)).expr(),
    };
    // 直交基底の乱数生成：z を正規化 → x を Gram-Schmidt で直交化 →
    // y = z × x で右手系を完成させる。
    let axis_z = rand_dir3(&writer).normalized();
    let axis_x_raw = rand_dir3(&writer);
    let axis_x = axis_x_raw
        .clone()
        .sub(axis_z.clone().mul(axis_x_raw.dot(axis_z.clone())))
        .normalized();
    let axis_y = axis_z.clone().cross(axis_x.clone());
    let init_axis_x = SetAttributeModifier::new(Attribute::AXIS_X, axis_x.expr());
    let init_axis_y = SetAttributeModifier::new(Attribute::AXIS_Y, axis_y.expr());
    let init_axis_z = SetAttributeModifier::new(Attribute::AXIS_Z, axis_z.expr());

    let drag = writer.lit(1.2f32).expr();
    let gravity_expr = writer.lit(Vec3::new(0.0, -7.0, 0.0)).expr();

    let module = writer.finish();

    EffectAsset::new(
        capacity,
        SpawnerSettings::once(CpuValue::Single(count as f32)),
        module,
    )
    .with_name(name)
    .init(init_age)
    .init(init_lifetime)
    .init(init_pos)
    .init(init_vel)
    .init(init_axis_x)
    .init(init_axis_y)
    .init(init_axis_z)
    .update(LinearDragModifier::new(drag))
    .update(AccelModifier::new(gravity_expr))
    .render(ColorOverLifetimeModifier::new(color_gradient(color_stops)))
    .render(SizeOverLifetimeModifier {
        gradient: size_gradient(size_stops),
        screen_space_size: false,
    })
}

pub fn build_fx_assets(
    mut commands: Commands,
    mut effect_assets: ResMut<Assets<EffectAsset>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let soft_particle = images.add(soft_particle_image());
    let ring_particle = images.add(ring_particle_image());
    // 暫定破片メッシュ。外部素材が届いたらここをアセットロードに置き換える。
    let debris_shard = meshes.add(debris_shard_mesh());

    // 敵ヒット: 細かい氷の火花。明るいシアン→透明。
    // 加算合成で光らせ、粒子を増やして「当たった」瞬発力を出す。
    let hit_ice = effect_assets.add(burst_effect(
        "hit_ice",
        384,
        34,
        (2.5, 6.5),
        (0.25, 0.55),
        3.0,
        Vec3::new(0.0, -4.0, 0.0),
        &[
            (0.0, Vec4::new(0.9, 1.0, 1.0, 1.0)),
            (0.5, Vec4::new(0.4, 0.8, 1.0, 0.8)),
            (1.0, Vec4::new(0.2, 0.5, 0.9, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.12)),
            (0.6, Vec3::splat(0.08)),
            (1.0, Vec3::splat(0.02)),
        ],
        AlphaMode::Add,
        0.85,
    ));

    // プレイヤーヒット: オレンジの火花。やや大きめ・重め。
    let hit_player = effect_assets.add(burst_effect(
        "hit_player",
        384,
        38,
        (3.0, 8.0),
        (0.3, 0.65),
        2.5,
        Vec3::new(0.0, -7.0, 0.0),
        &[
            (0.0, Vec4::new(1.0, 0.9, 0.5, 1.0)),
            (0.4, Vec4::new(1.0, 0.5, 0.15, 0.9)),
            (1.0, Vec4::new(0.8, 0.1, 0.05, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.14)),
            (0.6, Vec3::splat(0.09)),
            (1.0, Vec3::splat(0.03)),
        ],
        AlphaMode::Add,
        0.85,
    ));

    // スキル: 広がるシアンの衝撃波。ゆっくり減衰。
    // 加算合成＋粒子増量でスキル発動の華やかさを上げる。
    let skill = effect_assets.add(burst_effect(
        "skill",
        768,
        72,
        (1.5, 5.0),
        (0.5, 1.1),
        2.0,
        Vec3::new(0.0, 1.5, 0.0),
        &[
            (0.0, Vec4::new(0.7, 1.0, 1.0, 0.0)),
            (0.15, Vec4::new(0.6, 0.95, 1.0, 0.9)),
            (1.0, Vec4::new(0.3, 0.6, 1.0, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.26)),
            (0.7, Vec3::splat(0.34)),
            (1.0, Vec3::splat(0.42)),
        ],
        AlphaMode::Add,
        0.9,
    ));

    // ブレス: 炎色の大きな火球。速く拡散してすぐ消える。
    // 加算合成で炎らしく発光させる。
    let breath = effect_assets.add(burst_effect(
        "breath",
        768,
        60,
        (4.0, 9.0),
        (0.3, 0.65),
        1.5,
        Vec3::new(0.0, 0.5, 0.0),
        &[
            (0.0, Vec4::new(1.0, 0.85, 0.4, 0.0)),
            (0.15, Vec4::new(1.0, 0.55, 0.1, 0.95)),
            (0.6, Vec4::new(0.9, 0.2, 0.05, 0.7)),
            (1.0, Vec4::new(0.4, 0.05, 0.02, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.36)),
            (0.5, Vec3::splat(0.55)),
            (1.0, Vec3::splat(0.18)),
        ],
        AlphaMode::Add,
        0.9,
    ));

    // 砂埃: 低速で広がる土色のもや。煙なので通常合成＋丸い形状。
    let dust = effect_assets.add(burst_effect(
        "dust",
        384,
        20,
        (0.6, 1.8),
        (0.4, 0.85),
        3.5,
        Vec3::new(0.0, 0.8, 0.0),
        &[
            (0.0, Vec4::new(0.75, 0.65, 0.5, 0.0)),
            (0.25, Vec4::new(0.72, 0.62, 0.48, 0.55)),
            (1.0, Vec4::new(0.6, 0.52, 0.4, 0.0)),
        ],
        &[(0.0, Vec3::splat(0.22)), (1.0, Vec3::splat(0.62))],
        AlphaMode::Blend,
        1.0,
    ));

    // パリィリング: 白→水色の同心円が一瞬だけ外へ弾ける。
    // ごく短い寿命で「受け止めた」瞬発力を出す。
    let parry_ring = effect_assets.add(ring_effect(
        "parry_ring",
        384,
        64,
        0.25,
        (6.0, 10.0),
        (0.22, 0.4),
        4.0,
        Vec3::new(0.0, 0.5, 0.0),
        &[
            (0.0, Vec4::new(1.0, 1.0, 1.0, 0.95)),
            (0.25, Vec4::new(0.75, 0.95, 1.0, 0.75)),
            (1.0, Vec4::new(0.4, 0.7, 1.0, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.16)),
            (0.6, Vec3::splat(0.11)),
            (1.0, Vec3::splat(0.03)),
        ],
        AlphaMode::Add,
        0.9,
    ));

    // ガード: 淡いシアンの粒子がゆるやかに立ち上る。
    // 加算合成で「纏っている」感じを出し、粒子数は控えめにする。
    let guard = effect_assets.add(burst_effect(
        "guard",
        256,
        20,
        (0.4, 1.6),
        (0.4, 0.8),
        2.5,
        Vec3::new(0.0, 1.4, 0.0),
        &[
            (0.0, Vec4::new(0.95, 1.0, 1.0, 0.9)),
            (0.4, Vec4::new(0.55, 0.85, 1.0, 0.7)),
            (1.0, Vec4::new(0.3, 0.55, 0.95, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.12)),
            (0.6, Vec3::splat(0.08)),
            (1.0, Vec3::splat(0.03)),
        ],
        AlphaMode::Add,
        0.9,
    ));

    // 着地リング: 土色のリングがゆっくり広がりながら消える砂煙。
    let landing_ring = effect_assets.add(ring_effect(
        "landing_ring",
        384,
        48,
        0.3,
        (2.0, 4.5),
        (0.45, 0.8),
        3.0,
        Vec3::new(0.0, 0.6, 0.0),
        &[
            (0.0, Vec4::new(0.8, 0.72, 0.58, 0.0)),
            (0.2, Vec4::new(0.78, 0.68, 0.52, 0.5)),
            (1.0, Vec4::new(0.6, 0.52, 0.4, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.26)),
            (0.5, Vec3::splat(0.42)),
            (1.0, Vec3::splat(0.58)),
        ],
        AlphaMode::Blend,
        1.0,
    ));

    // 闇霧: ドラゴン出現時に闘技場へ立ち込める黒い煙。
    // 通常合成で、ゆっくり這って広がりながら消える。
    let fog = effect_assets.add(burst_effect(
        "fog",
        512,
        32,
        (0.3, 1.0),
        (1.8, 2.8),
        1.4,
        Vec3::new(0.0, 0.5, 0.0),
        &[
            (0.0, Vec4::new(0.02, 0.02, 0.03, 0.0)),
            (0.3, Vec4::new(0.03, 0.03, 0.045, 0.6)),
            (1.0, Vec4::new(0.02, 0.02, 0.03, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.5)),
            (0.6, Vec3::splat(1.4)),
            (1.0, Vec3::splat(2.2)),
        ],
        AlphaMode::Blend,
        1.0,
    ));

    // メッシュ破片: 暫定の四面体メッシュが重力でばら撒かれる。
    // 色は汎用の土色寄りグレー。氷片・岩片素材が来たら見た目を合わせる。
    let debris = effect_assets.add(debris_effect(
        "debris",
        256,
        18,
        (1.5, 5.0),
        (0.6, 1.1),
        &[
            (0.0, Vec4::new(0.55, 0.5, 0.45, 1.0)),
            (0.6, Vec4::new(0.45, 0.42, 0.38, 0.9)),
            (1.0, Vec4::new(0.35, 0.33, 0.3, 0.0)),
        ],
        &[(0.0, Vec3::splat(0.55)), (1.0, Vec3::splat(0.2))],
    ));

    commands.insert_resource(FxAssets {
        hit_ice,
        hit_player,
        skill,
        breath,
        dust,
        parry_ring,
        guard,
        landing_ring,
        debris,
        fog,
        soft_particle,
        ring_particle,
        debris_shard,
    });
}

/// 指定位置にワンショットエフェクトを1つ発生させる。
pub fn spawn_effect(
    commands: &mut Commands,
    fx: &FxAssets,
    kind: FxKind,
    position: Vec3,
) -> Entity {
    spawn_effect_lifetime(commands, fx, kind, position, 1.5)
}

/// `spawn_effect` の寿命指定版。パーティクル自体の寿命より長い
/// エンティティ寿命が必要なエフェクト（黒霧など）で使う。
pub fn spawn_effect_lifetime(
    commands: &mut Commands,
    fx: &FxAssets,
    kind: FxKind,
    position: Vec3,
    lifetime_secs: f32,
) -> Entity {
    let handle = match kind {
        FxKind::HitIce => &fx.hit_ice,
        FxKind::HitPlayer => &fx.hit_player,
        FxKind::Skill => &fx.skill,
        FxKind::Breath => &fx.breath,
        FxKind::Dust => &fx.dust,
        FxKind::ParryRing => &fx.parry_ring,
        FxKind::Guard => &fx.guard,
        FxKind::LandingRing => &fx.landing_ring,
        FxKind::Debris => &fx.debris,
        FxKind::Fog => &fx.fog,
    };

    let entity = commands
        .spawn((
            ParticleEffect::new(handle.clone()),
            Transform::from_translation(position),
            FxLifetime(Timer::from_seconds(lifetime_secs, TimerMode::Once)),
        ))
        .id();

    match kind {
        // メッシュパーティクルは板ポリの代わりに暫定破片メッシュを使う。
        // M作成メッシュへの差し替えは FxAssets::debris_shard のみで済む。
        FxKind::Debris => {
            commands
                .entity(entity)
                .insert(EffectMesh(fx.debris_shard.clone()));
        }
        // リング系はリングテクスチャのみ（テクスチャスロット "ring"=0）。
        FxKind::ParryRing | FxKind::LandingRing => {
            commands.entity(entity).insert(EffectMaterial {
                images: vec![fx.ring_particle.clone()],
            });
        }
        _ => {
            commands.entity(entity).insert(EffectMaterial {
                images: vec![fx.soft_particle.clone()],
            });
        }
    }

    entity
}

/// 期限切れの使い捨てエフェクトを消去する。
pub fn despawn_expired_effects(
    mut commands: Commands,
    time: Res<Time>,
    mut effects: Query<(Entity, &mut FxLifetime)>,
) {
    for (entity, mut lifetime) in &mut effects {
        lifetime.0.tick(time.delta());
        if lifetime.0.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// リングテクスチャは中央が抜け、帯の部分だけアルファが立つこと。
    #[test]
    fn ring_particle_image_has_bright_band() {
        let image = ring_particle_image();
        let data = image.data.as_ref().expect("image data");
        assert_eq!(image.width(), 64);
        assert_eq!(image.height(), 64);
        let alpha_at = |x: u32, y: u32| data[((y * 64 + x) * 4 + 3) as usize];
        // 中心は透明。
        assert_eq!(alpha_at(32, 32), 0);
        // 帯（半径0.40前後 ≒ 12.8px）で明るい。
        assert!(alpha_at(45, 32) > 200 || alpha_at(32, 45) > 200);
        // 外周は透明。
        assert_eq!(alpha_at(0, 0), 0);
    }

    /// 暫定破片メッシュが位置・UV・法線・インデックスを持つこと。
    /// UV_0 が無いと bevy_hanabi のメッシュパーティクルが
    /// 「Vertex buffer layout not present」でパニックする。
    #[test]
    fn debris_shard_mesh_is_valid() {
        let mesh = debris_shard_mesh();
        assert!(mesh.contains_attribute(Mesh::ATTRIBUTE_POSITION));
        assert!(mesh.contains_attribute(Mesh::ATTRIBUTE_UV_0));
        assert!(mesh.contains_attribute(Mesh::ATTRIBUTE_NORMAL));
        assert!(mesh.indices().is_some());
    }

    /// 新規エフェクト（リング2種・メッシュ破片）を含む
    /// FxAssets が構築できることのスモークテスト。
    #[test]
    fn build_fx_assets_registers_all_effects() {
        let mut app = App::new();
        app.add_plugins(bevy::asset::AssetPlugin::default())
            .init_asset::<EffectAsset>()
            .init_asset::<Image>()
            .init_asset::<Mesh>();
        app.world_mut()
            .run_system_once(build_fx_assets)
            .expect("build_fx_assets");

        let fx = app.world().resource::<FxAssets>();
        for handle in [
            &fx.hit_ice,
            &fx.hit_player,
            &fx.skill,
            &fx.breath,
            &fx.dust,
            &fx.parry_ring,
            &fx.guard,
            &fx.landing_ring,
            &fx.debris,
            &fx.fog,
        ] {
            assert!(app
                .world()
                .resource::<Assets<EffectAsset>>()
                .contains(handle.id()));
        }
        assert!(app
            .world()
            .resource::<Assets<Image>>()
            .contains(fx.soft_particle.id()));
        assert!(app
            .world()
            .resource::<Assets<Image>>()
            .contains(fx.ring_particle.id()));
        assert!(app
            .world()
            .resource::<Assets<Mesh>>()
            .contains(fx.debris_shard.id()));
    }
}
