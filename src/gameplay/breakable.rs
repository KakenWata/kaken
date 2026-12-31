//! 破壊可能な木箱（`assets/3d/breakble/Breakable_Barrel.gltf`）の破壊システム。
//!
//! GLTFは「展開済みキット」になっており、シーンルート直下に4つの
//! ビジュアルノードが並ぶ：
//! - `Barrel`        : 木箱の胴体（高さ約0.97m）
//! - `Barrel_Ring`   : フタ/リング（高さ0.09mの薄板）
//! - `Barrel_Broken_1` / `Barrel_Broken_2` : 破片（それぞれ高さ約0.5mの半身）
//! 各ビジュアルノードには `*-CollisionMesh-colonly` という子メッシュが
//! 付いているが、これはコリジョン用途のプレースホルダで描画してはいけない
//! ため、初期化時に常時 `Visibility::Hidden` にする。
//!
//! 組立時の配置（シーンルート原点＝木箱の底面中央）:
//! GLTFは展開済みキット（全ピースがX+2.57・Z方向にばらけた状態）なので、
//! 初期化時に各ノードを以下のローカル座標へ移動させて組み立てる。
//! メッシュのY軸が高さ方向（底面がローカルy=0）。
//! - Barrel        -> (0, 0, 0)      胴体 h=0.965
//! - Barrel_Ring   -> (0, 0.965, 0)  フタ h=0.090（組立状態でも見える）
//! - Broken_1      -> (0, 0, 0)      下半身 h=0.519（初期は非表示）
//! - Broken_2      -> (0, 0.46, 0)   上半身 h=0.505（初期は非表示）
//!
//! 破壊の検出は攻撃システム側を変更せず、このモジュールの
//! `detect_breakable_hits` が `SwordAttack` / `HomingSword` /
//! `IceConeAttack` コンポーネントを読み、攻撃ゾーンと木箱の距離で判定する。
//! 破壊は `BreakableBarrel::broken` フラグで1回限り保証される。

use avian3d::prelude::*;
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use bevy_kira_audio::prelude::Audio;
use rand::Rng;

use crate::gameplay::sound::{SoundAssets, SoundSettings, play_combat_sword_hit};
use crate::gameplay::{GameplayEntity, MIN_GROUND_NORMAL_Y, PauseMenuState};

use super::player::attack::{HomingSword, SwordAttack, sword_attack_zone};
use super::player::skill::IceConeAttack;
use super::player::weapon::HeldSword;
use super::ray_debug;
use crate::gameplay::LocalPlayer;

// ============================================================================
// 定数
// ============================================================================

/// 木箱GLTFシーンのパス（フォルダ名は breakble と綴られている）。
pub const BREAKABLE_BARREL_GLTF: &str = "3d/breakble/Breakable_Barrel.gltf";

/// 木箱の当たり判定半径（中心からの概算距離）。
const BARREL_HIT_RADIUS: f32 = 0.65;
/// 組み立て状態のコライダーサイズ（ほぼ全体を覆う箱）。
const BARREL_COLLIDER_SIZE: Vec3 = Vec3::new(0.95, 1.06, 0.95);
/// コライダー中心の高さ（底面原点から見た中心）。
const BARREL_COLLIDER_CENTER_Y: f32 = 0.53;
/// 破壊後に不可視のルートが残る秒数。破片の残像フェード
/// （`BARREL_DEBRIS_VISIBLE_SEC`）より少し長く取り、
/// フェード完了後にルートごと despawn される。
const BREAKABLE_LIFETIME_SEC: f32 = 1.7;
/// 破壊後に破片メッシュ（半身2つ＋フタ）を残す秒数。
/// 当たり判定は破壊と同時に消えるが、見た目はこの間だけ残して
/// 「壊れた」ことが視認できるようにする。
const BARREL_DEBRIS_VISIBLE_SEC: f32 = 1.4;
/// 破片がヒット方向と反対へ逃げる距離の最大値[m]。
const DEBRIS_SLIDE_MAX: f32 = 0.35;
/// true で従来どおり破片へ物理を与えて弾ませる。
/// false なら破壊と同時に全て消える（パーティクルの破片バーストは残る）。
const BREAKABLE_PHYSICS_DEBRIS: bool = false;
/// 破片に与える水平速度の範囲。
const DEBRIS_SPEED_MIN: f32 = 3.0;
const DEBRIS_SPEED_MAX: f32 = 5.5;
/// 破片に与える上方向速度の範囲。
const DEBRIS_UP_MIN: f32 = 1.8;
const DEBRIS_UP_MAX: f32 = 3.5;
/// 破片のランダム回転速度の範囲。
const DEBRIS_SPIN_MAX: f32 = 9.0;
/// 木箱を破壊する近接攻撃の接触半径。敵用の SWORD_ATTACK_RADIUS(2.5) より
/// 大幅に小さく、剣が実際に木箱へ触れた時だけ反応する。
const BARREL_MELEE_CONTACT_RADIUS: f32 = 1.2;
/// ホーミング剣が木箱に触れたとみなす半径（剣は小さいので更に小さい）。
const BARREL_HOMING_CONTACT_RADIUS: f32 = 0.9;
/// 床スナップ用レイの開始高さ（木箱ルート原点＝底面からの上方向）。
const BARREL_SNAP_RAY_START_HEIGHT: f32 = 2.0;
/// 床スナップ用レイの最大距離。
const BARREL_SNAP_RAY_DISTANCE: f32 = 10.0;

/// スポーンさせる木箱の位置。
/// ボウリングのピンのように 3-2-1 の三角形に6個をひとまとめに配置する
/// （クエスト「木箱を6個壊す」の対象）。列はZ方向、列間隔1.4m、
/// 同列内の間隔も1.4mでコライダー(0.95m)が重ならない。
const BARREL_SPAWN_POSITIONS: [Vec3; 6] = [
    // 後列3個
    Vec3::new(19.6, -9.0, -71.4),
    Vec3::new(21.0, -9.0, -71.4),
    Vec3::new(22.4, -9.0, -71.4),
    // 中列2個
    Vec3::new(20.3, -9.0, -70.0),
    Vec3::new(21.7, -9.0, -70.0),
    // 先頭1個
    Vec3::new(21.0, -9.0, -68.6),
];

// ============================================================================
// コンポーネント
// ============================================================================

/// 木箱ルートのコンポーネント。破壊済みフラグと当たり判定半径を持つ。
#[derive(Component)]
pub struct BreakableBarrel {
    /// true になったら以後の攻撃判定を無視する（多重破壊防止）。
    pub broken: bool,
    /// 中心からの当たり判定半径。
    pub radius: f32,
}

/// 破壊後の寿命タイマー。ルートに挿入され、終了時にルートごと消える。
#[derive(Component)]
pub struct BreakableLifetime {
    pub timer: Timer,
}

/// 破壊後に残る破片メッシュのフェードアウト状態。
/// 破片エンティティ（半身2つ＋フタ）に挿入され、
/// `tick_barrel_debris_fade` がスライド＋透明度フェードを進める。
#[derive(Component)]
pub struct BarrelDebrisFade {
    pub timer: Timer,
    /// フェード開始時のローカル座標（スライドの基準点）。
    pub base_position: Vec3,
    /// ヒット方向と反対へ滑る総距離 [m]。
    pub slide: Vec3,
    /// 初回ティックで複製した専用マテリアル群（他の木箱と共有しない）。
    pub materials: Vec<Handle<StandardMaterial>>,
    /// 複製前の各マテリアルの元のアルファ値。
    pub base_alphas: Vec<f32>,
    /// マテリアル複製が済んだか（初回ティックで一度だけ行う）。
    pub resolved: bool,
}

/// GLTF子ノードの分類結果。初期化システムが埋める。
#[derive(Component, Default)]
pub(crate) struct BarrelPieces {
    /// 子ノードの走査が完了したか。
    ready: bool,
    /// 破壊時に隠すビジュアル（胴体メッシュ）。
    hide_on_break: Vec<Entity>,
    /// 破壊時に物理デブリ化するノード（半身2つ＋フタ）。
    debris: Vec<DebrisPiece>,
    /// 組み立て状態のコライダーを持つ子エンティティ。破壊時に消す。
    intact_collider: Option<Entity>,
    /// 床スナップ済みか。マップコライダー生成を待って一度だけ行う。
    grounded: bool,
}

struct DebrisPiece {
    entity: Entity,
    /// ルート原点基準の組み立てローカル座標。
    local_offset: Vec3,
    /// コライダーの全幅サイズ。
    collider_size: Vec3,
    /// コライダー中心のローカルY（メッシュ底面原点から）。
    collider_center_y: f32,
    /// 物理質量。
    mass: f32,
}

// ============================================================================
// スポーン
// ============================================================================

/// 木箱を1つスポーンする。`position` は底面中央のワールド座標。
pub fn spawn_barrel(
    commands: &mut Commands,
    asset_server: &Res<AssetServer>,
    position: Vec3,
) -> Entity {
    let root = commands
        .spawn((
            GameplayEntity,
            BreakableBarrel {
                broken: false,
                radius: BARREL_HIT_RADIUS,
            },
            BarrelPieces::default(),
            Visibility::Inherited,
            Transform::from_translation(position),
            GlobalTransform::default(),
        ))
        .id();

    // 見た目用の GLTF シーン。組立状態は静的（物理なし）で、
    // 破壊時にだけ破片へ物理を与える。剛体ボディを持たせると
    // コライダー不備で地面をすり抜けて落下する問題があったため廃止。
    let body = commands
        .spawn((
            WorldAssetRoot(
                asset_server.load(GltfAssetLabel::Scene(0).from_asset(BREAKABLE_BARREL_GLTF)),
            ),
            Visibility::Inherited,
            Transform::IDENTITY,
            GlobalTransform::default(),
            ChildOf(root),
        ))
        .id();

    // 組み立て状態のコリジョン（子エンティティのColliderは親剛体に属する）。
    let collider = commands
        .spawn((
            Collider::cuboid(
                BARREL_COLLIDER_SIZE.x,
                BARREL_COLLIDER_SIZE.y,
                BARREL_COLLIDER_SIZE.z,
            ),
            Visibility::Inherited,
            Transform::from_xyz(0.0, BARREL_COLLIDER_CENTER_Y, 0.0),
            GlobalTransform::default(),
            ChildOf(body),
        ))
        .id();

    commands.entity(root).insert(BarrelPieces {
        ready: false,
        hide_on_break: Vec::new(),
        debris: Vec::new(),
        intact_collider: Some(collider),
        grounded: false,
    });

    body
}

/// `BARREL_SPAWN_POSITIONS` に木箱を配置する。`setup_game` から呼ぶ。
pub fn spawn_breakable_barrels(commands: &mut Commands, asset_server: &Res<AssetServer>) {
    for &position in &BARREL_SPAWN_POSITIONS {
        spawn_barrel(commands, asset_server, position);
    }
}

// ============================================================================
// 初期化：GLTF子ノードの分類・組み立て・非表示化
// ============================================================================

/// GLTFシーンが読み込まれたら子ノードを分類し、木箱の形に組み立てる。
/// 読み込みは非同期なので、見つかるまで毎フレーム再試行する。
pub fn initialize_barrel_pieces(
    mut commands: Commands,
    children_query: Query<&Children>,
    name_query: Query<&Name>,
    mut roots: Query<(Entity, &Children, &mut BarrelPieces), With<BreakableBarrel>>,
) {
    for (root_entity, root_children, mut pieces) in &mut roots {
        if pieces.ready {
            continue;
        }

        // ルートの唯一の子は GLTF ボディ（WorldAssetRoot を持つ Transform=IDENTITY
        // のエンティティ）。GLTFシーンには中間ノード経由で大きな変換が乗る
        // ことがあるため、ビジュアルノードはこのボディ直下へ付け替える。
        let Some(body_entity) = root_children.iter().next() else {
            continue;
        };

        // ルート以下の全子孫を走査する。
        let mut stack: Vec<Entity> = root_children.iter().collect();
        let mut hide_on_break = Vec::new();
        let mut debris = Vec::new();
        let mut found_visuals = 0usize;

        while let Some(entity) = stack.pop() {
            if let Ok(children) = children_query.get(entity) {
                stack.extend(children.iter());
            }

            // GLTF子孫のどこかに Visibility を持たない中間ノードがあると
            // InheritedVisibility の伝播が切れてメッシュが描画されない。
            // 全子孫に Visibility::Inherited を保証してチェーンを繋ぐ。
            commands.entity(entity).insert(Visibility::Inherited);

            let Ok(name) = name_query.get(entity) else {
                continue;
            };
            let lower = name.as_str().to_ascii_lowercase();

            // コリジョン用プレースホルダは常に非表示（箱として描画されてしまう）。
            if lower.contains("colonly") {
                commands.entity(entity).insert(Visibility::Hidden);
                continue;
            }

            // 対象のビジュアルノード以外はそのまま。
            let Some(visual) = VisualNode::from_name(name.as_str()) else {
                continue;
            };

            // 各ビジュアルノードをボディ直下へ付け替え、組み立て位置に置く。
            // GLTF本来の親（中間ノード）には壊れた変換が乗っている場合がある
            // ため、Transform ごと置き換えて親も body に変更する。
            // body は Transform=IDENTITY なので local_offset がそのまま
            // ルート原点基準のオフセットになる。body の子のままなので
            // 物理ボディの動きにも追従する。
            commands.entity(entity).insert((
                ChildOf(body_entity),
                Transform::from_translation(visual.local_offset),
            ));
            found_visuals += 1;

            // 組立状態で見えるべきノードには Visible を直接付ける。
            // Inherited だと祖先のどこかに Visibility を持たないノードが
            // あると伝播が切れて非表示になるため（実際に発生した）。
            let assembled_visibility = if visual.visible_when_assembled {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            commands.entity(entity).insert(assembled_visibility);

            match visual.kind {
                VisualKind::Intact => hide_on_break.push(entity),
                VisualKind::Debris => {
                    debris.push(DebrisPiece {
                        entity,
                        local_offset: visual.local_offset,
                        collider_size: visual.collider_size,
                        collider_center_y: visual.collider_center_y,
                        mass: visual.mass,
                    });
                }
            }
        }

        // 4つのビジュアルノード全てが見つかるまで待つ。
        if found_visuals < 4 {
            continue;
        }

        pieces.hide_on_break = hide_on_break;
        pieces.debris = debris;
        pieces.ready = true;
        info!("[Breakable] barrel pieces initialized: root={root_entity:?}");
    }
}

#[derive(Clone, Copy, PartialEq)]
enum VisualKind {
    /// 組み立て状態の一部。破壊時に隠す。
    Intact,
    /// 破片。破壊時に物理デブリ化して表示する。
    Debris,
}

struct VisualNode {
    kind: VisualKind,
    local_offset: Vec3,
    collider_size: Vec3,
    collider_center_y: f32,
    mass: f32,
    /// 組み立て状態でも表示するか（Ring=フタは表示、Broken半身は非表示）。
    visible_when_assembled: bool,
}

impl VisualNode {
    fn from_name(name: &str) -> Option<Self> {
        let (kind, local_offset, collider_size, collider_center_y, mass, visible) = match name {
            // 胴体: r=0.451, h=0.965
            "Barrel" => (
                VisualKind::Intact,
                Vec3::ZERO,
                Vec3::new(0.88, 0.97, 0.88),
                0.485,
                0.0,
                true,
            ),
            // フタ/リング: r=0.451, h=0.090（胴体天面に載る）
            "Barrel_Ring" => (
                VisualKind::Debris,
                Vec3::new(0.0, 0.965, 0.0),
                Vec3::new(0.90, 0.09, 0.90),
                0.045,
                0.3,
                true,
            ),
            // 下半身: r=0.421, h=0.519
            "Barrel_Broken_1" => (
                VisualKind::Debris,
                Vec3::ZERO,
                Vec3::new(0.84, 0.52, 0.84),
                0.26,
                0.7,
                false,
            ),
            // 上半身: r=0.420, h=0.505（下半身にわずかに重ねる）
            "Barrel_Broken_2" => (
                VisualKind::Debris,
                Vec3::new(0.0, 0.46, 0.0),
                Vec3::new(0.84, 0.51, 0.84),
                0.255,
                0.7,
                false,
            ),
            _ => return None,
        };
        Some(Self {
            kind,
            local_offset,
            collider_size,
            collider_center_y,
            mass,
            visible_when_assembled: visible,
        })
    }
}

// ============================================================================
// 攻撃ゾーンとの距離判定 → 破壊
// ============================================================================

/// このフレームに存在する攻撃ヒットゾーンを
/// `(中心, 半径, 1ゾーンが破壊できる対象の最大数)` で返す。
/// 木箱（breakable.rs）と闘技場クリスタル（dragon/crystal.rs）で共用する。
/// 近接/追尾剣は1個だけ——武器が触れていない近くの対象まで
/// 巻き込んで壊さないため。氷の範囲攻撃はAoEなので無制限。
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn collect_attack_zones(
    sword_attacks: &Query<(&SwordAttack, &HeldSword, &GlobalTransform), Without<HomingSword>>,
    homing_swords: &Query<(Entity, &HomingSword)>,
    homing_positions: &Query<&GlobalTransform, With<HomingSword>>,
    ice_cones: &Query<(&IceConeAttack, &GlobalTransform)>,
    player_transforms: &Query<&Transform, With<LocalPlayer>>,
) -> Vec<(Vec3, f32, usize)> {
    let mut hits: Vec<(Vec3, f32, usize)> = Vec::with_capacity(8);

    // 近接攻撃：ヒットウィンドウ中のゾーン中心を攻撃側と同じ式で再計算する
    // （アニメーション攻撃は剣の実位置、従来はプレイヤー前方オフセット）。
    for (attack, held, sword_global) in sword_attacks.iter() {
        let Ok(player_transform) = player_transforms.get(held.player) else {
            continue;
        };
        let Some((center, _)) =
            sword_attack_zone(attack, sword_global.translation(), player_transform)
        else {
            continue;
        };
        hits.push((center, BARREL_MELEE_CONTACT_RADIUS, 1));
    }

    // 追尾する氷の剣：剣の現在位置がヒットゾーン。
    for (entity, _homing) in homing_swords.iter() {
        if let Ok(transform) = homing_positions.get(entity) {
            hits.push((transform.translation(), BARREL_HOMING_CONTACT_RADIUS, 1));
        }
    }

    // 氷の波：各氷のゾーンが効果時間中ずっと存在する。
    for (ice, transform) in ice_cones.iter() {
        hits.push((transform.translation(), ice.radius, usize::MAX));
    }

    hits
}

/// 攻撃ゾーン（剣・追尾剣・氷範囲）の中心と半径が木箱に届いたら破壊する。
///
/// 攻撃側のシステムは変更せず、ここで同じ攻撃コンポーネントを読み、
/// ゾーン中心を再計算して距離判定する。攻撃の当たり判定と同じ半径を
/// 使うため、「敵には当たるが木箱には当たらない」不整合は起きない。
pub fn detect_breakable_hits(
    mut commands: Commands,
    pause_menu: Res<PauseMenuState>,
    mut barrels: Query<
        (
            Entity,
            &GlobalTransform,
            &mut BreakableBarrel,
            &mut BarrelPieces,
        ),
        Without<BreakableLifetime>,
    >,
    sword_attacks: Query<(&SwordAttack, &HeldSword, &GlobalTransform), Without<HomingSword>>,
    homing_swords: Query<(Entity, &HomingSword)>,
    homing_positions: Query<&GlobalTransform, With<HomingSword>>,
    ice_cones: Query<(&IceConeAttack, &GlobalTransform)>,
    player_transforms: Query<&Transform, With<LocalPlayer>>,
    sound_assets: Res<SoundAssets>,
    sound_settings: Res<SoundSettings>,
    audio: Res<Audio>,
    fx_assets: Res<crate::gameplay::fx::particles::FxAssets>,
    settings: Res<crate::menu::settings::GameSettings>,
) {
    if pause_menu.open {
        return;
    }

    let hits = collect_attack_zones(
        &sword_attacks,
        &homing_swords,
        &homing_positions,
        &ice_cones,
        &player_transforms,
    );
    if hits.is_empty() {
        return;
    }

    // 各ゾーンについて、範囲内の木箱を近い順に最大 limit 個だけ選ぶ。
    // ゾーンをまたいだ重複は broken フラグと entity dedup で防ぐ。
    let mut to_break: Vec<(Entity, Vec3, Vec3)> = Vec::new(); // (entity, barrel_pos, hit_center)
    for (center, radius, limit) in &hits {
        let mut candidates: Vec<(Entity, Vec3, f32)> = Vec::new();
        for (barrel_entity, barrel_transform, barrel, pieces) in &barrels {
            if barrel.broken || !pieces.ready {
                continue;
            }
            let barrel_pos = barrel_transform.translation();
            let distance = center.distance(barrel_pos);
            if distance <= radius + barrel.radius {
                candidates.push((barrel_entity, barrel_pos, distance));
            }
        }
        candidates.sort_by(|a, b| a.2.total_cmp(&b.2));
        for (entity, pos, _) in candidates.into_iter().take(*limit) {
            to_break.push((entity, pos, *center));
        }
    }
    to_break.sort_by_key(|(entity, _, _)| *entity);
    to_break.dedup_by_key(|(entity, _, _)| *entity);

    let mut broke_any = false;
    for (barrel_entity, barrel_pos, hit_center) in to_break {
        let Ok((_, _, mut barrel, mut pieces)) = barrels.get_mut(barrel_entity) else {
            continue;
        };
        if barrel.broken {
            continue;
        }
        break_barrel(
            &mut commands,
            barrel_entity,
            barrel_pos,
            hit_center,
            &mut pieces,
            &fx_assets,
            settings.fx_mesh_particles_enabled,
        );
        barrel.broken = true;
        broke_any = true;
    }

    if broke_any {
        play_combat_sword_hit(&sound_assets, &sound_settings, &audio);
    }
}

/// 木箱を破壊する：胴体を隠し、破片に物理を与えてデブリ化する。
fn break_barrel(
    commands: &mut Commands,
    root_entity: Entity,
    barrel_pos: Vec3,
    hit_center: Vec3,
    pieces: &mut BarrelPieces,
    fx_assets: &crate::gameplay::fx::particles::FxAssets,
    mesh_particles_enabled: bool,
) {
    // メッシュパーティクルの破片バースト（暫定メッシュ）。
    // 物理デブリに加えて小さな破片をばら撒き、破壊の手応えを出す。
    if mesh_particles_enabled {
        crate::gameplay::fx::particles::spawn_effect(
            commands,
            fx_assets,
            crate::gameplay::fx::particles::FxKind::Debris,
            barrel_pos + Vec3::Y * 0.5,
        );
    }

    // 組み立て状態のコライダーを除去（破片が床を貫通しないよう）。
    if let Some(collider) = pieces.intact_collider.take() {
        commands.entity(collider).despawn();
    }

    // 胴体メッシュを隠す。
    for &entity in &pieces.hide_on_break {
        commands.entity(entity).insert(Visibility::Hidden);
    }

    if BREAKABLE_PHYSICS_DEBRIS {
        // 物理デブリ経路：破片を弾ませる（フェード残像は使わない）。
        for debris in &pieces.debris {
            commands.entity(debris.entity).insert(Visibility::Hidden);
        }
    } else {
        // 物理なし経路：破片メッシュを残してフェードアウトさせる。
        // 当たり判定（組立コライダー）は上で除去済みなので、
        // 見た目だけがしばらく残る。
        let mut rng = rand::thread_rng();
        for debris in &pieces.debris {
            let piece_pos = barrel_pos + debris.local_offset;
            let away = Vec3::new(piece_pos.x - hit_center.x, 0.0, piece_pos.z - hit_center.z);
            let dir = if away.length_squared() > 1e-4 {
                away.normalize()
            } else {
                Vec3::X
            };
            // 真上のフタは少し浮いて落ちる見た目にする。
            let lift = if debris.local_offset.y > 0.8 { 0.12 } else { 0.0 };
            let slide = dir * (DEBRIS_SLIDE_MAX * rng.gen_range(0.6..1.0))
                + Vec3::Y * lift
                + Vec3::new(rng.gen_range(-0.05..0.05), 0.0, rng.gen_range(-0.05..0.05));
            commands.entity(debris.entity).insert((
                Visibility::Visible,
                BarrelDebrisFade {
                    timer: Timer::from_seconds(BARREL_DEBRIS_VISIBLE_SEC, TimerMode::Once),
                    base_position: debris.local_offset,
                    slide,
                    materials: Vec::new(),
                    base_alphas: Vec::new(),
                    resolved: false,
                },
            ));
        }
    }

    if BREAKABLE_PHYSICS_DEBRIS {
        let mut rng = rand::thread_rng();

        // 各破片を物理デブリ化する。
        // ヒット地点から遠い破片ほど強く・外側へ飛ばす。
        for debris in &pieces.debris {
            let piece_pos = barrel_pos + debris.local_offset;

            // ヒット地点→破片への水平方向＋上向きの初速。
            let away = Vec3::new(piece_pos.x - hit_center.x, 0.0, piece_pos.z - hit_center.z);
            let away_dir = if away.length_squared() > 1e-4 {
                away.normalize()
            } else {
                Vec3::X
            };
            let speed = rng.gen_range(DEBRIS_SPEED_MIN..DEBRIS_SPEED_MAX);
            let up = rng.gen_range(DEBRIS_UP_MIN..DEBRIS_UP_MAX);
            let velocity = away_dir * speed
                + Vec3::Y * up
                + Vec3::new(rng.gen_range(-0.8..0.8), 0.0, rng.gen_range(-0.8..0.8));
            let spin = Vec3::new(
                rng.gen_range(-DEBRIS_SPIN_MAX..DEBRIS_SPIN_MAX),
                rng.gen_range(-DEBRIS_SPIN_MAX..DEBRIS_SPIN_MAX),
                rng.gen_range(-DEBRIS_SPIN_MAX..DEBRIS_SPIN_MAX),
            );

            // 破片は剛体ボディ(body)の子孫なので、そのまま RigidBody を足すと
            // 剛体の入れ子になり無効。ルート(root)直下へ付け替えてから物理化する。
            // Transform はルート原点基準のローカル座標に戻す。
            commands.entity(debris.entity).insert((
                ChildOf(root_entity),
                Transform::from_translation(debris.local_offset),
                Visibility::Visible,
                RigidBody::Dynamic,
                Mass(debris.mass),
                LinearVelocity(velocity),
                AngularVelocity(spin),
            ));

            // メッシュ底面原点に合わせるため、コライダーは中心Y分だけ上げた子に付ける。
            commands.spawn((
                Collider::cuboid(
                    debris.collider_size.x,
                    debris.collider_size.y,
                    debris.collider_size.z,
                ),
                Visibility::Inherited,
                Transform::from_xyz(0.0, debris.collider_center_y, 0.0),
                GlobalTransform::default(),
                ChildOf(debris.entity),
            ));
        }
    }

    // 寿命タイマーをルートに付ける。終了時にルートごと despawn され、
    // 隠した胴体・破片・コライダー全てが一括削除される。
    commands.entity(root_entity).insert(BreakableLifetime {
        timer: Timer::from_seconds(BREAKABLE_LIFETIME_SEC, TimerMode::Once),
    });

    info!("[Breakable] barrel broken: root={root_entity:?} hit={hit_center:?}");
}

// ============================================================================
// 寿命管理
// ============================================================================

/// スポーン直後の木箱を床へ一度だけスナップする。
///
/// マップコライダーは非同期生成なので、床へのレイが最初に成功するまで
/// 毎フレーム再試行する。木箱ルート原点は底面中央なので、ヒットした床の
/// 高さをそのまま Y 座標にする。破壊済み・スナップ済みは対象外
/// （破片はルートの子なので、破壊後にルートを動かしてはいけない）。
pub fn snap_barrels_to_ground(
    mut barrels: Query<
        (Entity, &mut Transform, &mut BarrelPieces),
        (With<BreakableBarrel>, Without<BreakableLifetime>),
    >,
    spatial_query: SpatialQuery,
) {
    for (entity, mut transform, mut pieces) in &mut barrels {
        if pieces.grounded {
            continue;
        }

        let origin = transform.translation + Vec3::Y * BARREL_SNAP_RAY_START_HEIGHT;
        // 木箱自身の組立コライダーだけを除外する。破片コライダーは
        // 破壊後にしか存在せず、ここでは未破壊なので考慮不要。
        let filter = pieces
            .intact_collider
            .map(|collider| SpatialQueryFilter::from_excluded_entities([collider]))
            .unwrap_or_default();

        let Some(hit) = ray_debug::cast_ray(
            &spatial_query,
            origin,
            Dir3::NEG_Y,
            BARREL_SNAP_RAY_DISTANCE,
            true,
            &filter,
        ) else {
            continue;
        };
        // 壁や天井ではなく歩行可能な床だけに接地させる。
        if hit.normal.y < MIN_GROUND_NORMAL_Y {
            continue;
        }

        transform.translation.y = origin.y - hit.distance;
        pieces.grounded = true;
        info!(
            "[Breakable] barrel grounded: {entity:?} y={:.3}",
            transform.translation.y
        );
    }
}

/// 破壊後の木箱ルートを寿命で削除する。
pub fn tick_breakable_lifetime(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut lifetimes: Query<(Entity, &mut BreakableLifetime)>,
) {
    if pause_menu.open {
        return;
    }
    for (entity, mut lifetime) in &mut lifetimes {
        lifetime.timer.tick(time.delta());
        if lifetime.timer.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

/// 破壊後の破片メッシュをスライド＋透明度フェードさせる。
/// 当たり判定（組立コライダー）は破壊時に除去済みなので、
/// ここでは見た目だけを処理する。ルートの `BreakableLifetime`
/// が寿命を管理し、最後にルートごと消える。
pub fn tick_barrel_debris_fade(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    children_query: Query<&Children>,
    mesh_material_query: Query<&MeshMaterial3d<StandardMaterial>>,
    mut debris_query: Query<(
        Entity,
        &mut Transform,
        &mut Visibility,
        &mut BarrelDebrisFade,
    )>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if pause_menu.open {
        return;
    }
    for (entity, mut transform, mut visibility, mut fade) in &mut debris_query {
        fade.timer.tick(time.delta());
        let t = fade.timer.fraction().clamp(0.0, 1.0);

        // スライドは序盤に集中する ease-out。
        let e = 1.0 - (1.0 - t).powi(2);
        transform.translation = fade.base_position + fade.slide * e;

        if !fade.resolved {
            fade.resolved = true;
            // 自身＋子孫のマテリアルを複製して専有化する
            // （共有マテリアルを書き換えると他の木箱まで透ける）。
            let mut stack: Vec<Entity> = Vec::new();
            if let Ok(children) = children_query.get(entity) {
                stack.extend(children.iter());
            }
            let mut targets: Vec<Entity> = vec![entity];
            while let Some(e) = stack.pop() {
                targets.push(e);
                if let Ok(children) = children_query.get(e) {
                    stack.extend(children.iter());
                }
            }
            for target in targets {
                let Ok(mesh_material) = mesh_material_query.get(target) else {
                    continue;
                };
                let Some(source) = materials.get(&mesh_material.0) else {
                    continue;
                };
                let mut clone = source.clone();
                clone.alpha_mode = AlphaMode::Blend;
                let base_alpha = clone.base_color.alpha();
                let handle = materials.add(clone);
                fade.base_alphas.push(base_alpha);
                fade.materials.push(handle.clone());
                commands.entity(target).insert(MeshMaterial3d(handle));
            }
        }

        // 序盤 45% は不透明のまま滑り、残りでフェードアウト。
        let fade_t = ((t - 0.45) / 0.55).clamp(0.0, 1.0);
        for (i, handle) in fade.materials.iter().enumerate() {
            let base = fade.base_alphas.get(i).copied().unwrap_or(1.0);
            if let Some(mut material) = materials.get_mut(handle) {
                material
                    .base_color
                    .set_alpha(base * (1.0 - fade_t));
            }
        }

        if fade.timer.is_finished() {
            *visibility = Visibility::Hidden;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 破片フェード：スライド・マテリアル複製・アルファ減衰・
    /// 寿命終了時の非表示化までを ECS ごと検証する。
    /// （実機での木箱破壊は GLTF 依存のため、ここではフェード系だけを
    ///  再現してパニックや透明度破綻がないことを保証する。）
    #[test]
    fn debris_fade_slides_fades_and_hides() {
        let mut app = App::new();
        app.add_plugins((
            bevy::asset::AssetPlugin::default(),
            bevy::time::TimePlugin,
        ))
        .init_asset::<StandardMaterial>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<PauseMenuState>()
        .add_systems(Update, tick_barrel_debris_fade);

        // 不透明な共有マテリアルを1つ用意し、破片エンティティに載せる。
        let material_handle = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color: Color::srgba(0.6, 0.4, 0.2, 1.0),
                ..default()
            });

        let debris = app
            .world_mut()
            .spawn((
                Transform::from_xyz(0.0, 0.5, 0.0),
                Visibility::Visible,
                MeshMaterial3d(material_handle.clone()),
                BarrelDebrisFade {
                    timer: Timer::from_seconds(0.4, TimerMode::Once),
                    base_position: Vec3::new(0.0, 0.5, 0.0),
                    slide: Vec3::new(0.3, 0.0, -0.2),
                    materials: Vec::new(),
                    base_alphas: Vec::new(),
                    resolved: false,
                },
            ))
            .id();

        // フェード完了（0.4s）＋余裕を持って実時間で回す。
        for _ in 0..120 {
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        // スライドが適用されている。
        let transform = app
            .world()
            .get::<Transform>(debris)
            .expect("debris transform");
        assert!(
            transform.translation.x > 0.2,
            "slide x not applied: {:?}",
            transform.translation
        );

        // 寿命終了で非表示化されている。
        let visibility = app.world().get::<Visibility>(debris).expect("visibility");
        assert!(
            matches!(visibility, Visibility::Hidden),
            "debris should be hidden after fade"
        );

        // マテリアルが複製され、アルファが 0 まで落ちている
        // （共有マテリアル本体は不透明のまま残ることも確認する）。
        let fade = app.world().get::<BarrelDebrisFade>(debris).expect("fade");
        assert!(!fade.materials.is_empty(), "materials should be cloned");
        let faded = fade
            .materials
            .first()
            .and_then(|h| app.world().resource::<Assets<StandardMaterial>>().get(h))
            .expect("faded material");
        assert!(
            faded.base_color.alpha() < 0.05,
            "faded alpha should reach ~0, got {}",
            faded.base_color.alpha()
        );
        let shared = app
            .world()
            .resource::<Assets<StandardMaterial>>()
            .get(&material_handle)
            .expect("shared material");
        assert!(
            (shared.base_color.alpha() - 1.0).abs() < 0.01,
            "shared material must stay opaque"
        );
    }
}
