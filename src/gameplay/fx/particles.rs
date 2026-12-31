//! GPUパーティクル(bevy_hanabi)によるヒット・スキル・着地のエフェクト。
//!
//! エフェクトアセットは起動時にコードで構築し、発生箇所では
//! [`spawn_effect`] でエンティティを1つ生やすだけにする。
//! 使い捨てエフェクトは [`FxLifetime`] で自動消去される。
//!
//! テクスチャは `assets/fx/*.png` があれば優先して読み込み、
//! 無い／読めない場合は手続き生成へフォールバックする。

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy_hanabi::AlphaMode;
use bevy_hanabi::prelude::*;

use crate::gameplay::{
    FX_CRESCENT_TEXTURE, FX_DIAMOND_TEXTURE, FX_FLAME_TEXTURE, FX_RING_TEXTURE, FX_SMOKE_TEXTURE,
    FX_SOFT_TEXTURE, FX_SPARK_TEXTURE, FX_STAR_TEXTURE,
};

/// bevy_ui の Gradient と衝突するため明示的に修飾する。
use bevy_hanabi::Gradient as HanabiGradient;

/// 生成済みエフェクトアセットと共有テクスチャ/メッシュ。
#[derive(Resource)]
pub struct FxAssets {
    pub hit_ice: Handle<EffectAsset>,
    pub hit_player: Handle<EffectAsset>,
    pub skill: Handle<EffectAsset>,
    pub breath: Handle<EffectAsset>,
    pub dust: Handle<EffectAsset>,
    /// パリィ成功時のリング（半径方向へ広がる同心円、暖色系）。
    pub parry_ring: Handle<EffectAsset>,
    /// パリィの縦フレア（Cross Flare の主柱。背の高い暖色ビーム）。
    pub parry_flare_v: Handle<EffectAsset>,
    /// パリィの横フレア（細く速く減衰する水平ビーム）。
    pub parry_flare_h: Handle<EffectAsset>,
    /// パリィのさざ波状リボン波（Undulating Ribbon Wave）。
    pub parry_ribbon: Handle<EffectAsset>,
    /// パリィの方向性スパーク噴出（速度方向に伸びた火花＋残り火）。
    pub parry_sparks: Handle<EffectAsset>,
    /// パリィの縁取りリング（クールブルーの二次アクセント）。
    pub parry_edge: Handle<EffectAsset>,
    /// ガード中の淡い粒子と被弾ブロックの火花（シアン系）。
    pub guard: Handle<EffectAsset>,
    /// 着地時のショックウェーブリング（砂煙）。
    pub landing_ring: Handle<EffectAsset>,
    /// メッシュパーティクルの破片バースト（暫定メッシュ使用）。
    pub debris: Handle<EffectAsset>,
    /// ドラゴン出現時の黒い霧（`DRAGON_SPAWN_FOG_ENABLED` で制御）。
    pub fog: Handle<EffectAsset>,
    /// ヒット/スキル/パリィ共通の白い閃光コア（一瞬で立ち消える大きな柔らかい球）。
    pub flash: Handle<EffectAsset>,
    /// ヒット/スキルの余韻となる暗い煙ワイスプ（Blend・低彩度）。
    /// 火花の余熱を受けて立ち上る煙で衝撃の「重さ」を出す。
    pub hit_smoke: Handle<EffectAsset>,
    /// ヒット時の小さな衝撃波リング（Add合成の細い輪）。
    pub impact_ring: Handle<EffectAsset>,
    /// スキル発動時の大きな衝撃波リング。
    pub skill_ring: Handle<EffectAsset>,
    /// ヒット/スキルに散る星型の瞬き粒（キラキラ）。
    pub glint: Handle<EffectAsset>,
    /// ドラゴンブレスの外側を包む暗い煙。
    pub breath_smoke: Handle<EffectAsset>,
    /// ドラゴンブレスの火の粉（上昇気味の火花）。
    pub breath_ember: Handle<EffectAsset>,
    /// LayeredShader 炎カードに重ねる連続排出の火の粉。
    /// 炎.blend のパーティクル層に相当し、ブレス継続中ずっと噴出する。
    pub flame_ember_stream: Handle<EffectAsset>,
    /// Parryable telegraph impact glint (small synced sparkle).
    pub telegraph_glint: Handle<EffectAsset>,
    /// パリィ成功の余韻：接触点からゆっくり漂う微細な残光粒。
    /// T+0.2s 頃に遅延スポーンされ、勢いよく消える本体とは
    /// 時間軸をずらして「成功の余韻」を作る。
    pub parry_motes: Handle<EffectAsset>,
    /// ソフトな円形パーティクルテクスチャ（バースト系エフェクト共通）。
    pub soft_particle: Handle<Image>,
    /// 速度方向に伸ばす火花ストリーク。
    pub spark_particle: Handle<Image>,
    /// 煙・砂埃用の柔らかいブロブ。
    pub smoke_particle: Handle<Image>,
    /// 炎用の縦長テクスチャ。
    pub flame_particle: Handle<Image>,
    /// リング状パーティクルテクスチャ（ParryRing/LandingRing 共通）。
    pub ring_particle: Handle<Image>,
    /// ヒット/スキルに散る鋭い菱形シャード。
    pub shard: Handle<EffectAsset>,
    /// スキルに走る弧状の斬撃ストリーク。
    pub slash_streak: Handle<EffectAsset>,
    /// 4点星の瞬きテクスチャ（Glint 用）。
    pub star_particle: Handle<Image>,
    /// 菱形シャードテクスチャ（Shard 用）。
    pub diamond_particle: Handle<Image>,
    /// 弧状斬撃テクスチャ（SlashStreak 用）。
    pub crescent_particle: Handle<Image>,
    /// メッシュパーティクル用の暫定破片メッシュ。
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
    /// ブレス火球（LayeredShader の炎カード）にまとわせる火の粉だけの層。
    /// 炎.blend のパーティクルシステム（1000個の昇る火の粉）に対応する
    /// 装飾層で、カード形状の下を這うように出す。
    FlameEmber,
    /// 着地・ダッシュ時の砂埃。
    Dust,
    /// Parryable telegraph impact glint (small synced sparkle).
    TelegraphGlint,
    /// パリィ成功の余韻の残光粒（`PARRY_AFTERGLOW_MOTES` で制御）。
    /// 単体ではなく `spawn_effect_delayed` で T+遅延発生させる想定。
    ParryMotes,
    /// パリィ成功時の専用リング（`fx_parry_effect_enabled` で制御）。
    ParryRing,
    /// パリィ成功時の複合VFX（Cross Flare＋Ribbon Wave＋Spark Burst
    /// ＋縁取りリング＋閃光。`fx_parry_effect_enabled` で制御）。
    Parry,
    /// ガードチャージ中のオーラ粒子／ガードで受け止めた時の火花
    /// （`fx_hit_particles_enabled` で制御）。
    Guard,
    /// 着地時のショックウェーブリング（`fx_landing_enabled` で制御）。
    LandingRing,
    /// メッシュパーティクルの破片（`fx_mesh_particles_enabled` で制御）。
    Debris,
    /// ドラゴン出現時の黒い霧（scene.rs の `DRAGON_SPAWN_FOG_ENABLED` で制御）。
    Fog,
}

#[derive(Clone, Copy)]
enum ParticleLook {
    Soft,
    Spark,
    Smoke,
    Flame,
}

fn load_rgba_image(path: &str) -> Option<Image> {
    let full = format!("assets/{path}");
    let dyn_img = image::open(&full).ok()?;
    let rgba = dyn_img.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba.into_raw(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ))
}

fn fx_texture(path: &str, fallback: fn() -> Image) -> Image {
    load_rgba_image(path).unwrap_or_else(fallback)
}

/// 中心が熱く外周が柔らかいソフト円。
pub(crate) fn soft_particle_image() -> Image {
    const SIZE: u32 = 128;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let center = (SIZE as f32 - 1.0) * 0.5;
    let radius = SIZE as f32 * 0.5;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt() / radius;
            if dist >= 1.0 {
                data.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let soft = {
                let t = (1.0 - dist).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            let core = (-(dist / 0.22f32).powi(2)).exp();
            let a = (soft * 0.65 + core * 0.7).clamp(0.0, 1.0);
            let v = ((0.5 + core * 0.5).clamp(0.0, 1.0) * 255.0) as u8;
            data.extend_from_slice(&[v, v, v, (a * 255.0) as u8]);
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

/// 速度方向に伸ばす細いストリーク火花。
fn spark_particle_image() -> Image {
    const SIZE: u32 = 128;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let center = (SIZE as f32 - 1.0) * 0.5;
    let radius = SIZE as f32 * 0.5;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let nx = (x as f32 - center) / radius;
            let ny = (y as f32 - center) / radius;
            let streak = (-((nx / 0.95).powi(2) + (ny / 0.12).powi(2))).exp();
            let core = (-((nx / 0.35).powi(2) + (ny / 0.06).powi(2))).exp();
            let star = (1.0 - (nx.abs() * 2.2 + ny.abs() * 14.0)).max(0.0);
            let a = (streak * 0.7 + core * 0.95 + star * 0.4).clamp(0.0, 1.0);
            if a < 0.02 {
                data.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let v = ((0.4 + core + star * 0.3).clamp(0.0, 1.0) * 255.0) as u8;
            data.extend_from_slice(&[v, v, v, (a * 255.0) as u8]);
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

/// 不規則な煙ブロブ。
fn smoke_particle_image() -> Image {
    const SIZE: u32 = 128;
    let mut data = vec![0u8; (SIZE * SIZE * 4) as usize];
    let center = (SIZE as f32 - 1.0) * 0.5;
    let radius = SIZE as f32 * 0.5;
    let blobs = [
        (0.0f32, 0.0f32, 1.0f32),
        (0.22, -0.18, 0.7),
        (-0.2, 0.15, 0.65),
        (0.1, 0.25, 0.55),
        (-0.25, -0.1, 0.5),
    ];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let nx = (x as f32 - center) / radius;
            let ny = (y as f32 - center) / radius;
            let mut a = 0.0f32;
            for &(bx, by, s) in &blobs {
                let d = ((nx - bx).hypot(ny - by)) / s;
                if d < 1.0 {
                    let t = 1.0 - d;
                    a += t * t * (3.0 - 2.0 * t) * 0.55;
                }
            }
            a = (a * 0.85).clamp(0.0, 1.0);
            if a <= 0.01 {
                continue;
            }
            let i = ((y * SIZE + x) * 4) as usize;
            data[i] = 220;
            data[i + 1] = 220;
            data[i + 2] = 220;
            data[i + 3] = (a * 255.0) as u8;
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

/// 縦長の炎シルエット。
fn flame_particle_image() -> Image {
    const SIZE: u32 = 128;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let cx = (SIZE as f32 - 1.0) * 0.5;
    let radius = SIZE as f32 * 0.5;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let nx = (x as f32 - cx) / radius;
            let t = y as f32 / (SIZE - 1) as f32;
            let width = 0.15 + 0.75 * (1.0 - t).powf(0.7);
            let ay = 1.0 - t;
            let d = nx.abs() / width.max(0.05);
            if d >= 1.0 {
                data.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let edge = {
                let e = 1.0 - d;
                e * e * (3.0 - 2.0 * e)
            };
            let tip = (1.0 - (t - 0.15).abs() / 0.35).max(0.0);
            let a = (edge * (0.35 + 0.65 * ay) * (0.55 + 0.45 * tip)).clamp(0.0, 1.0);
            let v = ((0.45 + 0.55 * tip) * 255.0) as u8;
            data.extend_from_slice(&[v, v, v, (a * 255.0) as u8]);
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

/// HDR 発色のグローバル輝度ブースト。
/// `Bloom::NATURAL` が光彩として拾う閾値を確実に超えるよう、
/// パーティクルのピーク発色（rgb）を底上げする。alpha はそのまま。
const FX_HDR_BOOST: f32 = 1.45;

/// HDR 発色補助。rgb に 1.0 を超える値を入れると Bloom::NATURAL
/// （`menu/settings/handlers/apply.rs` で `Hdr`+`Bloom` を付与済み）
/// が光彩として拾い、「白熱→固有色→暗転」のグラデーションが
/// 商用アクション級の発光感になる。alpha は 0..=1 の不透明度。
fn hdr(r: f32, g: f32, b: f32, a: f32) -> Vec4 {
    Vec4::new(r * FX_HDR_BOOST, g * FX_HDR_BOOST, b * FX_HDR_BOOST, a)
}

fn size_gradient(stops: &[(f32, Vec3)]) -> HanabiGradient<Vec3> {
    let mut gradient = HanabiGradient::new();
    for &(ratio, size) in stops {
        gradient.add_key(ratio, size);
    }
    gradient
}

/// ワンショットのバースト系エフェクトを構築する。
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
    look: ParticleLook,
    orient: OrientMode,
    spawn_radius: f32,
) -> EffectAsset {
    particle_effect(
        name,
        capacity,
        SpawnerSettings::once(CpuValue::Single(count as f32)),
        speed,
        lifetime,
        drag,
        gravity,
        color_stops,
        size_stops,
        alpha_mode,
        roundness,
        look,
        orient,
        spawn_radius,
    )
}

#[allow(clippy::too_many_arguments)]
fn particle_effect(
    name: &str,
    capacity: u32,
    spawner: SpawnerSettings,
    speed: (f32, f32),
    lifetime: (f32, f32),
    drag: f32,
    gravity: Vec3,
    color_stops: &[(f32, Vec4)],
    size_stops: &[(f32, Vec3)],
    alpha_mode: AlphaMode,
    roundness: f32,
    look: ParticleLook,
    orient: OrientMode,
    spawn_radius: f32,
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
        radius: writer.lit(spawn_radius).expr(),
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
    let slot_name = match look {
        ParticleLook::Soft => "soft",
        ParticleLook::Spark => "spark",
        ParticleLook::Smoke => "smoke",
        ParticleLook::Flame => "flame",
    };
    module.add_texture_slot(slot_name);

    EffectAsset::new(capacity, spawner, module)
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
            mode: orient,
            rotation: None,
        })
        .render(ParticleTextureModifier {
            texture_slot,
            sample_mapping: ImageSampleMapping::ModulateOpacityFromR,
        })
        .with_alpha_mode(alpha_mode)
}

/// 64x64 のリングテクスチャ（細い明るい帯＋外側グロー）。
fn ring_particle_image() -> Image {
    const SIZE: u32 = 128;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let center = (SIZE as f32 - 1.0) * 0.5;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt() / (SIZE as f32 * 0.5);
            let band = {
                let t = (1.0 - (dist - 0.42).abs() / 0.10).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            let glow = {
                let t = (1.0 - (dist - 0.42).abs() / 0.22).clamp(0.0, 1.0);
                t * 0.35
            };
            let a = (band * 0.95 + glow).clamp(0.0, 1.0);
            if a <= 0.01 {
                data.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let v = ((0.55 + 0.45 * band) * 255.0) as u8;
            data.extend_from_slice(&[v, v, v, (a * 255.0) as u8]);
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

/// 4点星の瞬きテクスチャ（斜めに伸びる光条＋中心の輝き）。
fn star_particle_image() -> Image {
    const SIZE: u32 = 128;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let center = (SIZE as f32 - 1.0) * 0.5;
    let radius = SIZE as f32 * 0.5;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let nx = (x as f32 - center) / radius;
            let ny = (y as f32 - center) / radius;
            // 45度回転した座標で縦横の光条を作る（星の4本のトゲ）。
            let u = (nx + ny) * std::f32::consts::FRAC_1_SQRT_2;
            let v = (nx - ny) * std::f32::consts::FRAC_1_SQRT_2;
            let ray_u = (-((u / 0.9).powi(2) + (v / 0.10).powi(2))).exp();
            let ray_v = (-((v / 0.9).powi(2) + (u / 0.10).powi(2))).exp();
            let core = (-(nx * nx + ny * ny) / (2.0 * 0.16f32.powi(2))).exp();
            let glow = (-(nx * nx + ny * ny) / (2.0 * 0.42f32.powi(2))).exp() * 0.4;
            let a = (ray_u.max(ray_v) * 0.85 + core * 0.95 + glow).clamp(0.0, 1.0);
            if a <= 0.01 {
                data.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let val = ((0.55 + core * 0.45).clamp(0.0, 1.0) * 255.0) as u8;
            data.extend_from_slice(&[val, val, val, (a * 255.0) as u8]);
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

/// 鋭い菱形シャード：細い十字光条＋小さな菱形コア。星より硬質な印象。
fn diamond_particle_image() -> Image {
    const SIZE: u32 = 128;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let center = (SIZE as f32 - 1.0) * 0.5;
    let radius = SIZE as f32 * 0.5;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let nx = (x as f32 - center) / radius;
            let ny = (y as f32 - center) / radius;
            // 45度回転座標で細い十字の光条を作る。
            let u = (nx + ny) * std::f32::consts::FRAC_1_SQRT_2;
            let v = (nx - ny) * std::f32::consts::FRAC_1_SQRT_2;
            let ray_u = (-((u / 0.95).powi(2) + (v / 0.045).powi(2))).exp();
            let ray_v = (-((v / 0.95).powi(2) + (u / 0.045).powi(2))).exp();
            // |x|+|y| が小さい領域＝菱形コア。
            let diamond = (1.0 - (nx.abs() + ny.abs()) / 0.30).clamp(0.0, 1.0);
            let diamond = diamond * diamond * (3.0 - 2.0 * diamond);
            let core = (-(nx * nx + ny * ny) / (2.0 * 0.06f32.powi(2))).exp();
            let a = (ray_u.max(ray_v) * 0.9 + diamond * 0.85 + core * 0.9).clamp(0.0, 1.0);
            if a <= 0.02 {
                data.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let val = ((0.6 + core * 0.4).clamp(0.0, 1.0) * 255.0) as u8;
            data.extend_from_slice(&[val, val, val, (a * 255.0) as u8]);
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

/// 弧状の斬撃ストリーク：非対称な三日月形の帯。
fn crescent_particle_image() -> Image {
    const SIZE: u32 = 128;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let center = (SIZE as f32 - 1.0) * 0.5;
    let radius = SIZE as f32 * 0.5;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let nx = (x as f32 - center) / radius;
            let ny = (y as f32 - center) / radius;
            let r = (nx * nx + ny * ny).sqrt();
            let theta = ny.atan2(nx);
            // 弧の帯：角度窓（非対称）× 半径帯。内側ほど明るい。
            let ang_t = ((theta + 0.9) / 1.7).clamp(0.0, 1.0);
            let ang = ang_t * ang_t * (3.0 - 2.0 * ang_t);
            let ang_win = (ang * (1.0 - ang)).max(0.0) * 4.0;
            let band_t = ((r - 0.42) / 0.5).clamp(0.0, 1.0);
            let band = band_t * (1.0 - band_t) * 4.0;
            let a = (ang_win * band * (1.15 - r * 0.5)).clamp(0.0, 1.0);
            if a <= 0.02 {
                data.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let val = ((0.55 + band_t * 0.45).clamp(0.0, 1.0) * 255.0) as u8;
            data.extend_from_slice(&[val, val, val, (a * 255.0) as u8]);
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

/// FxAssets が無い環境でもゲーム中と同じ四点星の誘導モートを表示する。
pub(crate) fn guide_streak_image() -> Image {
    star_particle_image()
}

/// 不規則な四面体の破片メッシュ（メッシュパーティクル用の暫定品）。
pub(crate) fn debris_shard_mesh() -> Mesh {
    let positions: [[f32; 3]; 4] = [
        [-0.05, -0.10, 0.02],
        [0.11, 0.04, 0.06],
        [-0.09, 0.09, -0.07],
        [0.02, -0.06, 0.12],
    ];
    let indices = [0u32, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3];
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions.to_vec());
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
    );
    mesh.insert_indices(Indices::U32(indices.to_vec()));
    mesh.compute_smooth_normals();
    mesh
}

/// 衝撃波リング：少数の大きなリング板が拡がりながら消える。
#[allow(clippy::too_many_arguments)]
fn expanding_ring_effect(
    name: &str,
    capacity: u32,
    count: u32,
    lifetime: (f32, f32),
    color_stops: &[(f32, Vec4)],
    size_stops: &[(f32, Vec3)],
    alpha_mode: AlphaMode,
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
    // わずかに上へずらして地面埋めを防ぐ。速度はほぼゼロでサイズ変化で拡げる。
    let init_pos = SetPositionSphereModifier {
        center: writer.lit(Vec3::new(0.0, 0.08, 0.0)).expr(),
        radius: writer.lit(0.02f32).expr(),
        dimension: ShapeDimension::Volume,
    };
    let init_vel = SetVelocitySphereModifier {
        center: writer.lit(Vec3::ZERO).expr(),
        speed: writer.lit(0.01f32).uniform(writer.lit(0.05f32)).expr(),
    };
    let texture_slot = writer.lit(0u32).expr();
    let roundness_expr = writer.lit(0.0f32).expr();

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
    .render(ColorOverLifetimeModifier::new(color_gradient(color_stops)))
    .render(SizeOverLifetimeModifier {
        gradient: size_gradient(size_stops),
        screen_space_size: false,
    })
    .render(RoundModifier {
        roundness: roundness_expr,
    })
    .render(OrientModifier {
        // 床に貼るショックウェーブ：カメラ平面平行で水平リング感を出す。
        mode: OrientMode::ParallelCameraDepthPlane,
        rotation: None,
    })
    .render(ParticleTextureModifier {
        texture_slot,
        sample_mapping: ImageSampleMapping::ModulateOpacityFromR,
    })
    .with_alpha_mode(alpha_mode)
}

/// 水平リング状に放射される板ポリエフェクト（パリィの細かい破片リング）。
#[allow(clippy::too_many_arguments)]
fn ring_burst_effect(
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
    let ring_center = writer.lit(Vec3::new(0.0, 0.08, 0.0)).expr();
    let init_pos = SetPositionCircleModifier {
        center: ring_center,
        axis: writer.lit(Vec3::Y).expr(),
        radius: writer.lit(ring_radius).expr(),
        dimension: ShapeDimension::Surface,
    };
    let init_vel = SetVelocityCircleModifier {
        center: ring_center,
        axis: writer.lit(Vec3::Y).expr(),
        speed: writer.lit(speed.0).uniform(writer.lit(speed.1)).expr(),
    };
    let drag = writer.lit(drag).expr();
    let gravity_expr = writer.lit(gravity).expr();
    let texture_slot = writer.lit(0u32).expr();
    let roundness_expr = writer.lit(0.2f32).expr();

    let mut module = writer.finish();
    module.add_texture_slot("spark");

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
        mode: OrientMode::AlongVelocity,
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
    let init_vel = SetVelocitySphereModifier {
        center: writer.lit(Vec3::new(0.0, -0.9, 0.0)).expr(),
        speed: writer.lit(speed.0).uniform(writer.lit(speed.1)).expr(),
    };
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
    let soft_particle = images.add(fx_texture(FX_SOFT_TEXTURE, soft_particle_image));
    let spark_particle = images.add(fx_texture(FX_SPARK_TEXTURE, spark_particle_image));
    let smoke_particle = images.add(fx_texture(FX_SMOKE_TEXTURE, smoke_particle_image));
    let flame_particle = images.add(fx_texture(FX_FLAME_TEXTURE, flame_particle_image));
    let ring_particle = images.add(fx_texture(FX_RING_TEXTURE, ring_particle_image));
    let star_particle = images.add(fx_texture(FX_STAR_TEXTURE, star_particle_image));
    let diamond_particle = images.add(fx_texture(FX_DIAMOND_TEXTURE, diamond_particle_image));
    let crescent_particle = images.add(fx_texture(FX_CRESCENT_TEXTURE, crescent_particle_image));
    let debris_shard = meshes.add(debris_shard_mesh());

    // 敵ヒット: 速度方向に伸びる氷の火花ストリーク。
    // HDR: 白熱コア(〜14)→シアン(〜6)→深い青へ。drag 5.5 で
    // 「弾けて即減速」、重力で尾を引く。
    let hit_ice = effect_assets.add(burst_effect(
        "hit_ice",
        640,
        72,
        (6.5, 15.0),
        (0.2, 0.45),
        5.5,
        Vec3::new(0.0, -3.5, 0.0),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.1, hdr(13.0, 14.0, 16.0, 1.0)),
            (0.32, hdr(5.0, 8.5, 12.0, 0.95)),
            (0.65, hdr(1.4, 3.2, 6.0, 0.7)),
            (1.0, hdr(0.15, 0.5, 1.4, 0.0)),
        ],
        &[
            (0.0, Vec3::new(0.55, 0.07, 1.0)),
            (0.3, Vec3::new(0.4, 0.05, 1.0)),
            (1.0, Vec3::new(0.04, 0.015, 1.0)),
        ],
        AlphaMode::Add,
        0.15,
        ParticleLook::Spark,
        OrientMode::AlongVelocity,
        0.14,
    ));

    // プレイヤーヒット: 熱い火花ストリーク。
    // HDR: 白熱(〜15)→橙(〜6)→残り火の赤へ急減速。
    let hit_player = effect_assets.add(burst_effect(
        "hit_player",
        640,
        76,
        (7.5, 16.0),
        (0.18, 0.4),
        5.2,
        Vec3::new(0.0, -6.5, 0.0),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.1, hdr(15.0, 13.0, 9.0, 1.0)),
            (0.3, hdr(7.0, 3.2, 0.6, 0.95)),
            (0.62, hdr(2.6, 0.7, 0.1, 0.7)),
            (1.0, hdr(0.35, 0.06, 0.01, 0.0)),
        ],
        &[
            (0.0, Vec3::new(0.6, 0.08, 1.0)),
            (0.35, Vec3::new(0.38, 0.05, 1.0)),
            (1.0, Vec3::new(0.04, 0.015, 1.0)),
        ],
        AlphaMode::Add,
        0.15,
        ParticleLook::Spark,
        OrientMode::AlongVelocity,
        0.16,
    ));

    // スキル: コアの閃光＋広がるシアンオーラ。
    // 発生直後に大きく膨らみ、尻尾で 0 に収束するサイズ曲線。
    let skill = effect_assets.add(burst_effect(
        "skill",
        1280,
        120,
        (3.0, 9.5),
        (0.4, 0.9),
        2.4,
        Vec3::new(0.0, 1.4, 0.0),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.08, hdr(14.0, 16.0, 18.0, 1.0)),
            (0.3, hdr(4.0, 8.0, 10.0, 0.9)),
            (0.65, hdr(1.0, 2.6, 4.2, 0.55)),
            (1.0, hdr(0.15, 0.5, 1.1, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.15)),
            (0.18, Vec3::splat(0.55)),
            (0.55, Vec3::splat(0.85)),
            (1.0, Vec3::splat(1.15)),
        ],
        AlphaMode::Add,
        1.0,
        ParticleLook::Soft,
        OrientMode::FaceCameraPosition,
        0.4,
    ));

    // ブレス: 縦長の炎＋明るいコア。
    // 白熱→橙→赤→燻り黒の5段グラデーションで熱量を出す。
    let breath = effect_assets.add(burst_effect(
        "breath",
        1280,
        96,
        (6.5, 14.0),
        (0.24, 0.6),
        1.8,
        Vec3::new(0.0, 1.6, 0.0),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.1, hdr(16.0, 12.0, 6.0, 1.0)),
            (0.32, hdr(8.0, 3.4, 0.5, 0.95)),
            (0.62, hdr(3.2, 0.7, 0.08, 0.7)),
            (0.85, hdr(1.0, 0.18, 0.02, 0.35)),
            (1.0, hdr(0.2, 0.03, 0.005, 0.0)),
        ],
        &[
            (0.0, Vec3::new(0.3, 0.6, 1.0)),
            (0.35, Vec3::new(0.5, 1.0, 1.0)),
            (1.0, Vec3::new(0.18, 0.3, 1.0)),
        ],
        AlphaMode::Add,
        0.35,
        ParticleLook::Flame,
        OrientMode::AlongVelocity,
        0.24,
    ));

    // 砂埃: 柔らかい煙ブロブがゆっくり拡がる。
    // Blend 合成なので HDR は控えめ（2.0 まで）に留める。
    let dust = effect_assets.add(burst_effect(
        "dust",
        640,
        34,
        (0.6, 2.0),
        (0.5, 1.0),
        2.4,
        Vec3::new(0.0, 0.7, 0.0),
        &[
            (0.0, Vec4::new(0.9, 0.78, 0.58, 0.0)),
            (0.15, Vec4::new(1.1, 0.95, 0.7, 0.5)),
            (0.5, Vec4::new(0.85, 0.72, 0.52, 0.4)),
            (1.0, Vec4::new(0.5, 0.44, 0.34, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.24)),
            (0.4, Vec3::splat(0.7)),
            (1.0, Vec3::splat(1.15)),
        ],
        AlphaMode::Blend,
        1.0,
        ParticleLook::Smoke,
        OrientMode::FaceCameraPosition,
        0.24,
    ));

    // パリィ: 外へ弾ける火花リング＋瞬間の閃光感（暖色系に統一）。
    // HDR 金色: 白熱(〜15)→金(〜6)→残り火へ。
    let parry_ring = effect_assets.add(ring_burst_effect(
        "parry_ring",
        640,
        96,
        0.2,
        (9.0, 17.0),
        (0.24, 0.45),
        5.0,
        Vec3::new(0.0, 0.9, 0.0),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.12, hdr(15.0, 14.0, 9.0, 1.0)),
            (0.4, hdr(6.0, 4.0, 1.2, 0.9)),
            (1.0, hdr(1.0, 0.4, 0.05, 0.0)),
        ],
        &[
            (0.0, Vec3::new(0.45, 0.06, 1.0)),
            (0.4, Vec3::new(0.26, 0.04, 1.0)),
            (1.0, Vec3::new(0.04, 0.015, 1.0)),
        ],
        AlphaMode::Add,
    ));

    // パリィ Cross Flare（縦）: 接触点で立つ背の高い暖色ビーム。
    // ビルボードの非一様スケールで「縦長の光の柱」を表現する。
    let parry_flare_v = effect_assets.add(burst_effect(
        "parry_flare_v",
        64,
        3,
        (0.02, 0.18),
        (0.16, 0.3),
        0.0,
        Vec3::ZERO,
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.12, hdr(16.0, 15.0, 11.0, 1.0)),
            (0.5, hdr(6.0, 4.5, 1.8, 0.9)),
            (1.0, hdr(1.2, 0.5, 0.1, 0.0)),
        ],
        &[
            (0.0, Vec3::new(0.1, 0.4, 1.0)),
            (0.28, Vec3::new(0.18, 2.6, 1.0)),
            (1.0, Vec3::new(0.05, 3.8, 1.0)),
        ],
        AlphaMode::Add,
        0.5,
        ParticleLook::Soft,
        OrientMode::FaceCameraPosition,
        0.05,
    ));

    // パリィ Cross Flare（横）: 細く短命の水平ビーム。
    // 縦より薄く・速く消えて主柱を引き立てる。
    let parry_flare_h = effect_assets.add(burst_effect(
        "parry_flare_h",
        64,
        3,
        (0.02, 0.14),
        (0.12, 0.22),
        0.0,
        Vec3::ZERO,
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.15, hdr(15.0, 13.0, 9.0, 0.95)),
            (1.0, hdr(1.4, 0.6, 0.12, 0.0)),
        ],
        &[
            (0.0, Vec3::new(0.4, 0.09, 1.0)),
            (0.4, Vec3::new(2.8, 0.14, 1.0)),
            (1.0, Vec3::new(3.8, 0.04, 1.0)),
        ],
        AlphaMode::Add,
        0.5,
        ParticleLook::Soft,
        OrientMode::FaceCameraPosition,
        0.05,
    ));

    // パリィ Ribbon Wave: 接触点から水平へ走る暖色のさざ波状リボン。
    // 完全な波状変位は表現できないため、速度方向ストリーク＋強い抗力で
    // 「うねりながら伸びる帯」を近似する。
    let parry_ribbon = effect_assets.add(ring_burst_effect(
        "parry_ribbon",
        320,
        38,
        0.14,
        (5.5, 12.0),
        (0.26, 0.5),
        4.0,
        Vec3::new(0.0, 1.0, 0.0),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.15, hdr(14.0, 11.0, 4.0, 1.0)),
            (0.55, hdr(5.0, 2.4, 0.4, 0.75)),
            (1.0, hdr(0.8, 0.3, 0.05, 0.0)),
        ],
        &[
            (0.0, Vec3::new(0.7, 0.07, 1.0)),
            (0.5, Vec3::new(0.4, 0.045, 1.0)),
            (1.0, Vec3::new(0.08, 0.02, 1.0)),
        ],
        AlphaMode::Add,
    ));

    // パリィ Spark Burst: 反射法線方向へ高速に伸びる火花＋細かい残り火。
    let parry_sparks = effect_assets.add(burst_effect(
        "parry_sparks",
        640,
        52,
        (11.0, 21.0),
        (0.15, 0.38),
        5.5,
        Vec3::new(0.0, -6.5, 0.0),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.12, hdr(16.0, 15.0, 11.0, 1.0)),
            (0.4, hdr(7.0, 4.5, 1.4, 0.9)),
            (1.0, hdr(1.2, 0.35, 0.03, 0.0)),
        ],
        &[
            (0.0, Vec3::new(0.55, 0.05, 1.0)),
            (0.5, Vec3::new(0.3, 0.035, 1.0)),
            (1.0, Vec3::new(0.05, 0.015, 1.0)),
        ],
        AlphaMode::Add,
        0.1,
        ParticleLook::Spark,
        OrientMode::AlongVelocity,
        0.12,
    ));

    // パリィ Edge: 接触点を囲むクールブルーの二次縁取りリング。
    // 暖色の主役を引き立てる寒色アクセント。
    let parry_edge = effect_assets.add(expanding_ring_effect(
        "parry_edge",
        64,
        1,
        (0.26, 0.42),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.15, hdr(4.0, 6.0, 9.0, 0.85)),
            (1.0, hdr(0.6, 1.2, 2.4, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.6)),
            (0.6, Vec3::splat(2.2)),
            (1.0, Vec3::splat(3.4)),
        ],
        AlphaMode::Add,
    ));

    // ガード: 淡いシアンの粒子が立ち上る。
    let guard = effect_assets.add(burst_effect(
        "guard",
        480,
        36,
        (0.4, 1.7),
        (0.45, 0.95),
        2.0,
        Vec3::new(0.0, 2.0, 0.0),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.2, hdr(5.0, 8.0, 10.0, 0.9)),
            (0.6, hdr(1.6, 3.4, 5.0, 0.6)),
            (1.0, hdr(0.3, 0.8, 1.6, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.1)),
            (0.5, Vec3::splat(0.16)),
            (1.0, Vec3::splat(0.04)),
        ],
        AlphaMode::Add,
        1.0,
        ParticleLook::Soft,
        OrientMode::FaceCameraPosition,
        0.25,
    ));

    // 着地リング: 大きなリング板が拡がって消える。
    let landing_ring = effect_assets.add(expanding_ring_effect(
        "landing_ring",
        64,
        3,
        (0.4, 0.6),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.12, hdr(3.0, 2.4, 1.6, 0.85)),
            (0.6, hdr(1.2, 0.9, 0.55, 0.5)),
            (1.0, hdr(0.4, 0.3, 0.2, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.6)),
            (0.55, Vec3::splat(2.4)),
            (1.0, Vec3::splat(3.6)),
        ],
        AlphaMode::Blend,
    ));

    // 闇霧: ドラゴン出現時に闘技場へ立ち込める黒い煙。
    let fog = effect_assets.add(burst_effect(
        "fog",
        768,
        40,
        (0.25, 0.9),
        (2.0, 3.2),
        1.1,
        Vec3::new(0.0, 0.45, 0.0),
        &[
            (0.0, Vec4::new(0.02, 0.02, 0.03, 0.0)),
            (0.25, Vec4::new(0.04, 0.04, 0.06, 0.55)),
            (1.0, Vec4::new(0.02, 0.02, 0.03, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.7)),
            (0.55, Vec3::splat(1.8)),
            (1.0, Vec3::splat(2.8)),
        ],
        AlphaMode::Blend,
        1.0,
        ParticleLook::Smoke,
        OrientMode::FaceCameraPosition,
        0.8,
    ));

    // メッシュ破片。
    let debris = effect_assets.add(debris_effect(
        "debris",
        256,
        22,
        (2.0, 6.0),
        (0.55, 1.05),
        &[
            (0.0, Vec4::new(0.7, 0.65, 0.55, 1.0)),
            (0.55, Vec4::new(0.5, 0.45, 0.4, 0.9)),
            (1.0, Vec4::new(0.3, 0.28, 0.25, 0.0)),
        ],
        &[(0.0, Vec3::splat(0.6)), (1.0, Vec3::splat(0.18))],
    ));

    // 白い閃光コア：ヒット/スキル/パリィの「瞬間の輝き」。
    // ほぼ静止の大きな柔らかい球が一瞬だけ膨らんで消える。
    let flash = effect_assets.add(burst_effect(
        "flash",
        64,
        1,
        (0.05, 0.2),
        (0.13, 0.22),
        0.0,
        Vec3::ZERO,
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.15, hdr(20.0, 20.0, 22.0, 1.0)),
            (0.45, hdr(6.0, 6.5, 7.5, 0.9)),
            (1.0, hdr(1.0, 1.2, 1.6, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.3)),
            (0.25, Vec3::splat(1.6)),
            (1.0, Vec3::splat(2.4)),
        ],
        AlphaMode::Add,
        1.0,
        ParticleLook::Soft,
        OrientMode::FaceCameraPosition,
        0.05,
    ));

    // ヒットの小さな衝撃波リング。
    let impact_ring = effect_assets.add(expanding_ring_effect(
        "impact_ring",
        32,
        1,
        (0.35, 0.6),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.12, hdr(12.0, 13.0, 15.0, 1.0)),
            (0.5, hdr(3.0, 4.5, 7.0, 0.75)),
            (1.0, hdr(0.4, 0.8, 1.6, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.45)),
            (0.45, Vec3::splat(2.1)),
            (1.0, Vec3::splat(3.2)),
        ],
        AlphaMode::Add,
    ));

    // スキルの大きな衝撃波リング（より長く太く拡がる）。
    let skill_ring = effect_assets.add(expanding_ring_effect(
        "skill_ring",
        48,
        1,
        (0.5, 0.75),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.1, hdr(12.0, 14.0, 16.0, 1.0)),
            (0.45, hdr(3.5, 6.5, 10.0, 0.8)),
            (1.0, hdr(0.5, 1.2, 2.4, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.8)),
            (0.4, Vec3::splat(3.6)),
            (1.0, Vec3::splat(5.8)),
        ],
        AlphaMode::Add,
    ));

    // ヒット/スキルに散る星型の瞬き粒。少数・大きめ・速く消える。
    let glint = effect_assets.add(burst_effect(
        "glint",
        96,
        8,
        (3.0, 8.0),
        (0.25, 0.55),
        4.0,
        Vec3::new(0.0, 1.0, 0.0),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.15, hdr(12.0, 13.0, 15.0, 1.0)),
            (0.55, hdr(3.5, 5.0, 8.0, 0.8)),
            (1.0, hdr(0.6, 1.0, 2.0, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.55)),
            (0.5, Vec3::splat(0.3)),
            (1.0, Vec3::splat(0.04)),
        ],
        AlphaMode::Add,
        0.2,
        ParticleLook::Soft,
        OrientMode::FaceCameraPosition,
        0.1,
    ));

    // ブレスを包む暗い煙の外層（炎より一回り大きく立ち上る）。
    let breath_smoke = effect_assets.add(burst_effect(
        "breath_smoke",
        320,
        30,
        (0.8, 2.8),
        (0.7, 1.4),
        1.4,
        Vec3::new(0.0, 1.2, 0.0),
        &[
            (0.0, Vec4::new(0.5, 0.2, 0.06, 0.0)),
            (0.2, Vec4::new(0.6, 0.24, 0.07, 0.6)),
            (0.6, Vec4::new(0.42, 0.16, 0.05, 0.4)),
            (1.0, Vec4::new(0.15, 0.06, 0.02, 0.0)),
        ],
        &[(0.0, Vec3::splat(0.45)), (0.5, Vec3::splat(1.3)), (1.0, Vec3::splat(2.1))],
        AlphaMode::Blend,
        1.0,
        ParticleLook::Smoke,
        OrientMode::FaceCameraPosition,
        0.25,
    ));

    // ブレスの火の粉。放射状に散る小さな火花ストリーク。
    let breath_ember = effect_assets.add(burst_effect(
        "breath_ember",
        160,
        26,
        (2.0, 6.0),
        (0.3, 0.7),
        2.2,
        Vec3::new(0.0, -1.0, 0.0),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.12, hdr(14.0, 9.0, 3.0, 1.0)),
            (0.45, hdr(6.0, 2.4, 0.4, 0.85)),
            (1.0, hdr(1.0, 0.25, 0.03, 0.0)),
        ],
        &[
            (0.0, Vec3::new(0.32, 0.06, 1.0)),
            (0.5, Vec3::new(0.18, 0.04, 1.0)),
            (1.0, Vec3::new(0.04, 0.015, 1.0)),
        ],
        AlphaMode::Add,
        0.2,
        ParticleLook::Spark,
        OrientMode::AlongVelocity,
        0.15,
    ));

    // LayeredShader の炎カードに重ねる連続排出の火の粉。
    // breath_ember は一発バーストなので、ブレス全体（約2秒）を
    // 覆うにはレート排出が必要。炎.blend のパーティクル100個に
    // 対して見劣りしない密度を目指す。
    let flame_ember_stream = effect_assets.add(particle_effect(
        "flame_ember_stream",
        256,
        SpawnerSettings::rate(CpuValue::Single(90.0)),
        (0.35, 1.3),
        (0.8, 1.6),
        0.7,
        Vec3::new(0.0, 1.0, 0.0),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.15, hdr(12.0, 8.0, 2.5, 1.0)),
            (0.5, hdr(5.0, 2.0, 0.3, 0.9)),
            (1.0, hdr(0.9, 0.2, 0.03, 0.0)),
        ],
        &[
            (0.0, Vec3::new(0.35, 0.12, 1.0)),
            (1.0, Vec3::new(0.1, 0.03, 1.0)),
        ],
        AlphaMode::Add,
        0.25,
        ParticleLook::Spark,
        OrientMode::AlongVelocity,
        0.35,
    ));

    // Telegraph glint: tiny warm-gold sparkle fired when a parryable
    // telegraph enters its impact window. Small and short-lived so it
    // never obscures the marker itself.
    let telegraph_glint = effect_assets.add(burst_effect(
        "telegraph_glint",
        64,
        8,
        (0.5, 2.0),
        (0.2, 0.38),
        3.0,
        Vec3::new(0.0, 1.0, 0.0),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.15, hdr(14.0, 12.0, 5.0, 1.0)),
            (0.55, hdr(6.0, 4.0, 1.2, 0.8)),
            (1.0, hdr(1.2, 0.5, 0.1, 0.0)),
        ],
        &[
            (0.0, Vec3::new(0.5, 0.08, 1.0)),
            (0.5, Vec3::new(0.28, 0.05, 1.0)),
            (1.0, Vec3::new(0.06, 0.02, 1.0)),
        ],
        AlphaMode::Add,
        0.15,
        ParticleLook::Spark,
        OrientMode::AlongVelocity,
        0.08,
    ));

    // パリィ余韻の残光粒：少数・小さく・ゆっくり漂って長めに残る。
    // 白熱の本体とは対照的に、クールな青白さと低輝度で「静けさ」を出す。
    let parry_motes = effect_assets.add(burst_effect(
        "parry_motes",
        96,
        14,
        (0.35, 1.1),
        (0.7, 1.3),
        1.6,
        Vec3::new(0.0, 0.5, 0.0),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.2, hdr(6.0, 8.0, 10.0, 0.8)),
            (0.6, hdr(2.0, 3.4, 5.0, 0.5)),
            (1.0, hdr(0.4, 0.8, 1.6, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.16)),
            (0.4, Vec3::splat(0.12)),
            (1.0, Vec3::splat(0.03)),
        ],
        AlphaMode::Add,
        1.0,
        ParticleLook::Soft,
        OrientMode::FaceCameraPosition,
        0.18,
    ));

    // ヒットの鋭い菱形シャード。丸い粒とは別質感の破片が弾ける。
    // 色は白〜淡シアンの無彩色寄りにして氷/火どちらのヒットにも使い回す。
    let shard = effect_assets.add(burst_effect(
        "shard",
        320,
        30,
        (6.0, 15.0),
        (0.22, 0.48),
        5.0,
        Vec3::new(0.0, -4.0, 0.0),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.12, hdr(14.0, 15.0, 17.0, 1.0)),
            (0.4, hdr(4.5, 6.5, 10.0, 0.9)),
            (1.0, hdr(0.7, 1.2, 2.4, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.55)),
            (0.35, Vec3::splat(0.4)),
            (1.0, Vec3::splat(0.06)),
        ],
        AlphaMode::Add,
        0.1,
        ParticleLook::Spark,
        OrientMode::FaceCameraPosition,
        0.18,
    ));

    // スキルに走る弧状の斬撃ストリーク。速度方向へ伸びる三日月の帯。
    let slash_streak = effect_assets.add(burst_effect(
        "slash_streak",
        320,
        18,
        (9.0, 19.0),
        (0.12, 0.28),
        6.5,
        Vec3::new(0.0, 0.6, 0.0),
        &[
            (0.0, hdr(0.0, 0.0, 0.0, 0.0)),
            (0.12, hdr(15.0, 15.0, 17.0, 1.0)),
            (0.5, hdr(5.0, 6.5, 10.0, 0.85)),
            (1.0, hdr(0.9, 1.4, 2.6, 0.0)),
        ],
        &[
            (0.0, Vec3::new(1.2, 0.16, 1.0)),
            (0.5, Vec3::new(0.7, 0.09, 1.0)),
            (1.0, Vec3::new(0.2, 0.04, 1.0)),
        ],
        AlphaMode::Add,
        0.1,
        ParticleLook::Spark,
        OrientMode::AlongVelocity,
        0.1,
    ));

    // ヒット/スキルの余韻煙。火花が消えた後に立ち上る暗い煙で
    // 「衝撃の重さ・空気のゆらぎ」を足す（Blend 合成・低彩度）。
    let hit_smoke = effect_assets.add(burst_effect(
        "hit_smoke",
        192,
        7,
        (0.7, 2.4),
        (0.6, 1.1),
        1.8,
        Vec3::new(0.0, 1.2, 0.0),
        &[
            (0.0, Vec4::new(0.16, 0.14, 0.13, 0.0)),
            (0.22, Vec4::new(0.24, 0.2, 0.18, 0.5)),
            (0.65, Vec4::new(0.18, 0.15, 0.14, 0.35)),
            (1.0, Vec4::new(0.09, 0.08, 0.07, 0.0)),
        ],
        &[
            (0.0, Vec3::splat(0.28)),
            (0.45, Vec3::splat(0.75)),
            (1.0, Vec3::splat(1.3)),
        ],
        AlphaMode::Blend,
        1.0,
        ParticleLook::Smoke,
        OrientMode::FaceCameraPosition,
        0.18,
    ));

    commands.insert_resource(FxAssets {
        hit_ice,
        hit_player,
        skill,
        breath,
        dust,
        parry_ring,
        parry_flare_v,
        parry_flare_h,
        parry_ribbon,
        parry_sparks,
        parry_edge,
        guard,
        landing_ring,
        debris,
        fog,
        flash,
        hit_smoke,
        impact_ring,
        skill_ring,
        glint,
        breath_smoke,
        breath_ember,
        flame_ember_stream,
        telegraph_glint,
        parry_motes,
        shard,
        slash_streak,
        soft_particle,
        spark_particle,
        smoke_particle,
        flame_particle,
        ring_particle,
        star_particle,
        diamond_particle,
        crescent_particle,
        debris_shard,
    });
}

/// 複合エフェクトの1レイヤーが使うテクスチャ/メッシュの種類。
#[derive(Clone, Copy)]
enum FxLayerMaterial {
    Soft,
    Spark,
    Smoke,
    Flame,
    Ring,
    Star,
    Diamond,
    Crescent,
    Mesh,
}

/// 重ね塗りエフェクトの1レイヤー分。root エンティティの子として
/// ローカルオフセット付きでスポーンする（GlobalTransform 経由で
/// 発生位置は root の位置に追従する）。
struct FxLayer<'a> {
    handle: &'a Handle<EffectAsset>,
    material: FxLayerMaterial,
    offset: Vec3,
}

fn layer(handle: &Handle<EffectAsset>, material: FxLayerMaterial) -> FxLayer<'_> {
    FxLayer {
        handle,
        material,
        offset: Vec3::ZERO,
    }
}

fn layer_at(handle: &Handle<EffectAsset>, material: FxLayerMaterial, offset: Vec3) -> FxLayer<'_> {
    FxLayer {
        handle,
        material,
        offset,
    }
}

fn layer_image(fx: &FxAssets, material: FxLayerMaterial) -> &Handle<Image> {
    match material {
        FxLayerMaterial::Soft => &fx.soft_particle,
        FxLayerMaterial::Spark => &fx.spark_particle,
        FxLayerMaterial::Smoke => &fx.smoke_particle,
        FxLayerMaterial::Flame => &fx.flame_particle,
        FxLayerMaterial::Ring => &fx.ring_particle,
        FxLayerMaterial::Star => &fx.star_particle,
        FxLayerMaterial::Diamond => &fx.diamond_particle,
        FxLayerMaterial::Crescent => &fx.crescent_particle,
        FxLayerMaterial::Mesh => &fx.soft_particle, // 呼ばれない（Meshは別処理）
    }
}

/// 各 FxKind のレイヤー構成。原神などのアクションゲームを参考に、
/// 「閃光コア＋本体粒子＋衝撃波リング＋瞬き粒」の重ね塗りで
/// ヒットのキレと情報量を出す。
fn fx_layers<'a>(fx: &'a FxAssets, kind: FxKind) -> Vec<FxLayer<'a>> {
    use FxLayerMaterial::*;
    match kind {
        FxKind::HitIce => vec![
            layer(&fx.flash, Soft),
            layer(&fx.hit_ice, Spark),
            layer(&fx.impact_ring, Ring),
            layer(&fx.shard, Diamond),
            layer(&fx.glint, Star),
            layer(&fx.hit_smoke, Smoke),
        ],
        FxKind::HitPlayer => vec![
            layer(&fx.flash, Soft),
            layer(&fx.hit_player, Spark),
            layer(&fx.impact_ring, Ring),
            layer(&fx.shard, Diamond),
            layer(&fx.glint, Star),
            layer(&fx.hit_smoke, Smoke),
        ],
        FxKind::Skill => vec![
            layer(&fx.flash, Soft),
            layer(&fx.skill, Soft),
            layer(&fx.skill_ring, Ring),
            layer(&fx.slash_streak, Crescent),
            layer(&fx.shard, Diamond),
            layer(&fx.glint, Star),
            layer(&fx.hit_smoke, Smoke),
        ],
        FxKind::Breath => vec![
            layer_at(&fx.breath_smoke, Smoke, Vec3::new(0.0, -0.2, 0.0)),
            layer(&fx.breath, Flame),
            layer(&fx.breath_ember, Spark),
        ],
        // LayeredShader の炎カードに重ねる火の粉のみの層。
        // .blend のパーティクルに相当する動的なきらめきを足す。
        FxKind::FlameEmber => vec![layer(&fx.flame_ember_stream, Spark)],
        FxKind::Dust => vec![layer(&fx.dust, Smoke)],
        FxKind::TelegraphGlint => vec![layer(&fx.telegraph_glint, Spark), layer(&fx.glint, Star)],
        FxKind::ParryMotes => vec![layer(&fx.parry_motes, Soft)],
        FxKind::ParryRing => vec![
            layer(&fx.flash, Soft),
            layer(&fx.parry_ring, Spark),
            layer(&fx.impact_ring, Ring),
            layer(&fx.shard, Diamond),
            layer(&fx.glint, Star),
        ],
        // Parry composite (reference-screenshot spec):
        // cross flare beams + undulating ribbon + directional sparks
        // + warm ring + cool edge accent + flash core + glint.
        // The ground dust puff is spawned separately at floor height.
        FxKind::Parry => vec![
            layer(&fx.parry_flare_v, Soft),
            layer(&fx.parry_flare_h, Soft),
            layer(&fx.parry_ribbon, Spark),
            layer(&fx.parry_sparks, Spark),
            layer(&fx.flash, Soft),
            layer(&fx.parry_ring, Spark),
            layer(&fx.parry_edge, Ring),
            layer(&fx.glint, Star),
        ],
        FxKind::Guard => vec![layer(&fx.guard, Soft), layer(&fx.glint, Star)],
        FxKind::LandingRing => vec![layer(&fx.landing_ring, Ring)],
        FxKind::Debris => vec![layer(&fx.debris, Mesh)],
        FxKind::Fog => vec![layer(&fx.fog, Smoke)],
    }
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

/// `spawn_effect` の寿命指定版。
/// FxKind ごとのレイヤー構成を root エンティティの子としてまとめて出し、
/// root の FxLifetime で一括消去する。返り値は root エンティティ。
pub fn spawn_effect_lifetime(
    commands: &mut Commands,
    fx: &FxAssets,
    kind: FxKind,
    position: Vec3,
    lifetime_secs: f32,
) -> Entity {
    spawn_effect_lifetime_oriented(
        commands,
        fx,
        kind,
        position,
        Quat::IDENTITY,
        lifetime_secs,
    )
}

/// `spawn_effect_lifetime` に root 回転を加えた版。
/// 接触面の法線などでエフェクトの基準軸を傾けたい場合に使う。
/// Hanabi の重力・速度はエフェクトのローカル空間で評価されるため、
/// 回転は発生位置と放射形状にのみ影響し、重力方向はローカルYに
/// 追従する点に注意（ワールド重力を維持したい場合は IDENTIFY を渡す）。
pub fn spawn_effect_lifetime_oriented(
    commands: &mut Commands,
    fx: &FxAssets,
    kind: FxKind,
    position: Vec3,
    rotation: Quat,
    lifetime_secs: f32,
) -> Entity {
    // root は Visibility/GlobalTransform を明示する。
    // 子の ParticleEffect は Visibility を必須コンポーネントとして持ち、
    // 可視性・Transform は親から伝播されるため、root 側が欠けていると
    // B0004 警告が出て子が正しく描画/カリングされない。
    let root = commands
        .spawn((
            Transform::from_translation(position).with_rotation(rotation),
            GlobalTransform::default(),
            Visibility::Inherited,
            FxLifetime(Timer::from_seconds(lifetime_secs, TimerMode::Once)),
        ))
        .id();

    for spec in fx_layers(fx, kind) {
        let mut layer_commands = commands.spawn((
            ParticleEffect::new(spec.handle.clone()),
            Transform::from_translation(spec.offset),
            ChildOf(root),
        ));
        match spec.material {
            FxLayerMaterial::Mesh => {
                layer_commands.insert(EffectMesh(fx.debris_shard.clone()));
            }
            material => {
                layer_commands.insert(EffectMaterial {
                    images: vec![layer_image(fx, material).clone()],
                });
            }
        }
    }

    root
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

/// 遅延スポーン予約。T=0 のインパクトとは時間軸をずらして
/// リング・余韻粒子などを後追いで出すためのマーカー。
#[derive(Component)]
pub struct DelayedEffect {
    pub timer: Timer,
    pub kind: FxKind,
    pub position: Vec3,
    pub rotation: Quat,
    pub lifetime_secs: f32,
}

/// `delay_secs` 後に `spawn_effect_lifetime_oriented` を実行する予約を作る。
/// パリィの「T+直後リング / T+後半余韻」の時間設計に使う。
pub fn spawn_effect_delayed(
    commands: &mut Commands,
    kind: FxKind,
    position: Vec3,
    rotation: Quat,
    delay_secs: f32,
    lifetime_secs: f32,
) -> Entity {
    commands
        .spawn(DelayedEffect {
            timer: Timer::from_seconds(delay_secs.max(0.0), TimerMode::Once),
            kind,
            position,
            rotation,
            lifetime_secs,
        })
        .id()
}

/// 期限が来た [`DelayedEffect`] を実際のパーティクルとして発生させる。
pub fn tick_delayed_effects(
    mut commands: Commands,
    time: Res<Time>,
    fx: Option<Res<FxAssets>>,
    pause: Option<Res<crate::gameplay::PauseMenuState>>,
    mut delayed: Query<(Entity, &mut DelayedEffect)>,
) {
    if pause.is_some_and(|p| p.open) {
        return;
    }
    let Some(fx) = fx else { return };
    for (entity, mut effect) in &mut delayed {
        effect.timer.tick(time.delta());
        if effect.timer.is_finished() {
            spawn_effect_lifetime_oriented(
                &mut commands,
                &fx,
                effect.kind,
                effect.position,
                effect.rotation,
                effect.lifetime_secs,
            );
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
        assert_eq!(image.width(), 128);
        assert_eq!(image.height(), 128);
        let alpha_at = |x: u32, y: u32| data[((y * 128 + x) * 4 + 3) as usize];
        // 中心は透明。
        assert_eq!(alpha_at(64, 64), 0);
        // 帯（半径0.42前後）で明るい。
        assert!(alpha_at(90, 64) > 120 || alpha_at(64, 90) > 120);
        // 外周は透明。
        assert_eq!(alpha_at(0, 0), 0);
    }

    /// 暫定破片メッシュが位置・UV・法線・インデックスを持つこと。
    #[test]
    fn debris_shard_mesh_is_valid() {
        let mesh = debris_shard_mesh();
        assert!(mesh.contains_attribute(Mesh::ATTRIBUTE_POSITION));
        assert!(mesh.contains_attribute(Mesh::ATTRIBUTE_UV_0));
        assert!(mesh.contains_attribute(Mesh::ATTRIBUTE_NORMAL));
        assert!(mesh.indices().is_some());
    }

    /// 新規エフェクトを含む FxAssets が構築できることのスモークテスト。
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
            &fx.parry_flare_v,
            &fx.parry_flare_h,
            &fx.parry_ribbon,
            &fx.parry_sparks,
            &fx.parry_edge,
            &fx.guard,
            &fx.landing_ring,
            &fx.debris,
            &fx.fog,
            &fx.flash,
            &fx.hit_smoke,
            &fx.impact_ring,
            &fx.skill_ring,
            &fx.glint,
            &fx.breath_smoke,
            &fx.breath_ember,
            &fx.flame_ember_stream,
            &fx.telegraph_glint,
            &fx.parry_motes,
            &fx.shard,
            &fx.slash_streak,
        ] {
            assert!(
                app.world()
                    .resource::<Assets<EffectAsset>>()
                    .contains(handle.id())
            );
        }
        assert!(
            app.world()
                .resource::<Assets<Image>>()
                .contains(fx.soft_particle.id())
        );
        assert!(
            app.world()
                .resource::<Assets<Image>>()
                .contains(fx.spark_particle.id())
        );
        assert!(
            app.world()
                .resource::<Assets<Image>>()
                .contains(fx.ring_particle.id())
        );
        assert!(
            app.world()
                .resource::<Assets<Image>>()
                .contains(fx.star_particle.id())
        );
        assert!(
            app.world()
                .resource::<Assets<Image>>()
                .contains(fx.diamond_particle.id())
        );
        assert!(
            app.world()
                .resource::<Assets<Image>>()
                .contains(fx.crescent_particle.id())
        );
        assert!(
            app.world()
                .resource::<Assets<Mesh>>()
                .contains(fx.debris_shard.id())
        );
    }
}
