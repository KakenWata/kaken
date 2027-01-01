use super::ik::IkState;
use super::map::MapColliderRoot;
use super::map::MapColliderScene;
use super::*;
use bevy::gltf::GltfAssetLabel;
use bevy::render::render_resource::Face;
use rand::Rng;

const DRAGON_SPAWN_OFFSET_FROM_ELEVATOR: Vec3 = Vec3::new(-3.0, 10.0, 5.0);
const SELFTEST_DRAGON_POSITION: Vec3 = Vec3::new(-3.0, 10.0, 5.0);

/// ドラゴン戦テスト（`KAKEN_DRAGON_TEST`）専用アリーナの中心。
/// マップとは無関係の場所に、当たり判定付きの平らな床と外周の壁を
/// 生成し、ドラゴンとプレイヤーはその中で戦う。
const DRAGON_TEST_ARENA_CENTER: Vec3 = Vec3::new(0.0, 0.0, -2000.0);
/// アリーナ床の半幅（床は一辺 2*HALF の正方形）。
const DRAGON_TEST_ARENA_HALF: f32 = 40.0;
/// 床の厚さ（上面が `DRAGON_TEST_ARENA_CENTER.y` に来る）。
const DRAGON_TEST_FLOOR_THICKNESS: f32 = 2.0;
/// 外周の壁の高さと厚さ。
const DRAGON_TEST_WALL_HEIGHT: f32 = 8.0;
const DRAGON_TEST_WALL_THICKNESS: f32 = 2.0;

/// ドラゴン戦テスト用アリーナでのドラゴン出現位置。
/// 原点は足元より `DRAGON_FEET_OFFSET` 上にある（attack.rs 参照）。
/// 中央より少し -Z 側に置き、プレイヤーは +Z 側へ配置される。
fn dragon_test_dragon_position() -> Vec3 {
    DRAGON_TEST_ARENA_CENTER + Vec3::new(0.0, super::dragon::attack::dragon_feet_offset(), -8.0)
}

/// ドラゴン出現シーケンス：着地位置からの出現オフセット。
/// 闘技場の外れから中心へ向かって滑空してくるよう、
/// 水平方向へも十分な距離を取る。
const DRAGON_SPAWN_INTRO_OFFSET: Vec3 = Vec3::new(0.0, 34.0, -28.0);
/// 出現シーケンスの所要時間[秒]。
/// 距離を伸ばした分だけ時間も伸ばし、登場の速度を落とす。
const DRAGON_SPAWN_INTRO_DURATION: f32 = 4.5;
/// 出現時の黒い霧エフェクトのON/OFF（`DOUBLE_SIDED_MAP_MATERIALS` と同じ
/// const bool トグル文化）。
const DRAGON_SPAWN_FOG_ENABLED: bool = true;
/// 黒い霧を撒く発生源の数と、各エフェクトの表示寿命[秒]。
const DRAGON_SPAWN_FOG_PUFFS: usize = 8;
const DRAGON_SPAWN_FOG_LIFETIME: f32 = 4.0;

/// ドラゴンのスポーン先となる闘技場メッシュの名前（部分一致）。
const ARENA_SPAWN_NAME: &str = "stone_arena31";

/// アリーナbounds最下面を落下判定キルプレーンにする際に引く余裕[m]。
/// stone_arena31 は厚みの無い歩行面メッシュで、bounds最下面＝歩行面そのもの。
/// エレベーター到着地点はアリーナ面より約2m下にあり、キルプレーンを
/// 面の高さそのままにすると到着直後から毎フレーム落下リカバリが
/// 発動して移動・ジャンプができなくなる。島の厚み分だけ下へ下げる。
const ARENA_KILL_PLANE_MARGIN: f32 = 3.0;

/// アリーナが見つからない場合にエレベータ地点へフォールバックするまでの秒数。
const DRAGON_SPAWN_FALLBACK_DELAY: f32 = 5.0;
/// プレイヤーが闘技場中心からこの距離まで近づいてからドラゴンを出現させる。
const DRAGON_SPAWN_TRIGGER_RADIUS: f32 = 50.0;

#[derive(Resource)]
pub(super) struct DragonEncounterSpawn {
    spawned: bool,
    /// エレベータ到着後、アリーナを探している経過時間。
    wait_elapsed: f32,
    /// この時間を超えたらエレベータ地点へフォールバックする。
    fallback_delay: f32,
}

impl Default for DragonEncounterSpawn {
    fn default() -> Self {
        Self {
            spawned: false,
            wait_elapsed: 0.0,
            fallback_delay: DRAGON_SPAWN_FALLBACK_DELAY,
        }
    }
}

#[derive(Component)]
pub struct PlayerColliderInitialized {
    pub half_height: f32,
}

const PLAYER_INITIAL_COLLIDER_RADIUS: f32 = 0.153;
const PLAYER_INITIAL_COLLIDER_LENGTH: f32 = 0.786;

/// true の場合、マップの法線の向きが不揃いな問題を回避するため
/// マップ配下のStandardMaterialを両面描画にする。`false` にすると背面カリングが
/// 復活する（フラグメント負荷は減るが、一部の面が見えなくなる可能性がある）。
const DOUBLE_SIDED_MAP_MATERIALS: bool = true;

/// マップマテリアルの両面描画化が完了したことを示すマーカー。
/// GLBの非同期ロード完了を待つ間は未挿入で、システムが再試行を続ける。
#[derive(Resource)]
pub struct MapMaterialsFixed;

/// 法線の向きが一貫しないことによる描画不具合を修正するため、
/// **マップ配下の** StandardMaterial の背面カリングのみを無効化する。
///
/// 以前は OnEnter で全 StandardMaterial を一括変更していたため、
/// プレイヤー・ドラゴン・エフェクト等の全モデルも両面描画になり
/// バックフェースカリングが全滅していた。マップ限定にスコープすることで
/// 他モデルのフラグメント負荷を削減する（GPUバウンド環境で効果大）。
///
/// マップGLBは非同期ロードされるため Update で毎フレーム確認し、
/// マテリアルが見つかった時点で1回だけ処理して終了する。
pub fn fix_map_materials(
    mut commands: Commands,
    time: Res<Time>,
    fixed: Option<Res<MapMaterialsFixed>>,
    map_roots: Query<&Children, With<MapSceneRoot>>,
    children_query: Query<&Children>,
    material_query: Query<&MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    // ロード待ちの間はマップ全子孫（数千エンティティ）を舐めるため、
    // 4Hz に間引いて走査コストを抑える。
    mut scan_timer: Local<f32>,
) {
    if !DOUBLE_SIDED_MAP_MATERIALS || fixed.is_some() {
        return;
    }
    *scan_timer -= time.delta_secs();
    if *scan_timer > 0.0 {
        return;
    }
    *scan_timer = 0.25;

    let mut descendants = Vec::new();
    for children in &map_roots {
        crate::gameplay::player::animation::collect_descendants(
            children,
            &children_query,
            &mut descendants,
        );
    }

    let mut seen = std::collections::HashSet::new();
    let mut changed = false;
    for entity in descendants {
        let Ok(material_handle) = material_query.get(entity) else {
            continue;
        };
        // 同一マテリアルを共有するメッシュが多いので AssetId で重複排除。
        if !seen.insert(material_handle.id()) {
            continue;
        }
        // ロード未完了のハンドルは get_mut が None を返す。
        // その場合は changed=false のままなので次フレーム再試行される。
        if let Some(mut material) = materials.get_mut(material_handle) {
            material.cull_mode = None;
            changed = true;
        }
    }

    if changed {
        info!("[Scene] Map materials set to double-sided (cull_mode=None)");
        commands.insert_resource(MapMaterialsFixed);
    }
}

/// ドラゴンの当たり判定ボックス `(中心, 全長サイズ)` の一覧。
/// 座標は GLB と同じローカル空間で書く（entity の 0.5 スケールが
/// 子コライダーの Transform/Collider 双方に掛かるため、メッシュと
/// 同じ単位系＝ワールドでは半分の大きさになる）。
/// dragon.glb のバインドポーズのボーン配置から主要部位ごとに分割：
/// 胴体・腹部/脚・首・頭・尾2節・左右の翼。
fn dragon_hitbox_layout() -> [(Vec3, Vec3); 8] {
    [
        (Vec3::new(0.0, 8.0, 2.0), Vec3::new(8.0, 8.0, 16.0)), // 胴体
        (Vec3::new(0.0, 3.5, 0.5), Vec3::new(6.0, 7.0, 12.0)), // 腹部・脚
        (Vec3::new(0.0, 12.2, 17.0), Vec3::new(3.5, 4.5, 13.0)), // 首
        (Vec3::new(0.0, 13.5, 25.5), Vec3::new(5.0, 5.0, 6.0)), // 頭
        (Vec3::new(0.0, 7.8, -9.0), Vec3::new(3.0, 3.5, 10.0)), // 尾（付け根側）
        (Vec3::new(0.0, 7.2, -24.0), Vec3::new(2.0, 2.5, 18.0)), // 尾（先端側）
        (Vec3::new(-13.0, 15.0, 0.5), Vec3::new(26.0, 9.5, 14.0)), // 左翼
        (Vec3::new(13.0, 15.0, 0.5), Vec3::new(26.0, 9.5, 14.0)), // 右翼
    ]
}

/// ドラゴン entity の子として部位別のボックスコライダーを生やす。
/// avian はコライダーを最も近い RigidBody 祖先へ自動で結び付けるため、
/// `ChildOf` でぶら下げるだけでコンパウンド当たり判定になる。
fn spawn_dragon_hitboxes(commands: &mut Commands, dragon: Entity) {
    for (center, size) in dragon_hitbox_layout() {
        commands.spawn((
            GameplayEntity,
            Collider::cuboid(size.x, size.y, size.z),
            Transform::from_translation(center),
            GlobalTransform::default(),
            ChildOf(dragon),
        ));
    }
}

/// `intro_flight` が true の場合、ドラゴンは着地位置の空中
/// （`DRAGON_SPAWN_INTRO_OFFSET` 分ずれた高所）に出現し、
/// `DragonSpawnIntro` によって闘技場へ滑空・着地する。
/// false の場合は従来通りその場に出現する（ドラゴン戦テスト用）。
fn spawn_dragon(
    commands: &mut Commands,
    asset_server: &AssetServer,
    position: Vec3,
    intro_flight: bool,
    difficulty: &Difficulty,
) {
    let spawn_position = if intro_flight {
        position + DRAGON_SPAWN_INTRO_OFFSET
    } else {
        position
    };

    // 着地直後に即座に攻撃を始めないよう、短い猶予を置く。
    let mut behavior = super::dragon::DragonBehavior::default();
    behavior.cooldown_timer = DRAGON_SPAWN_INTRO_DURATION + 1.0;
    // 難易度による攻撃間隔・ダメージ補正。
    difficulty.scale_dragon_patterns(&mut behavior.attack_patterns);
    let dragon_hp = difficulty.params().dragon_hp;

    // 新しいドラゴンなのでクリスタルウェーブの出現フラグをリセットし、
    // クリスタル円配置の円心となる闘技場中心を記録する。
    commands.insert_resource(super::dragon::crystal::CrystalWaveTracker::default());
    commands.insert_resource(super::dragon::crystal::ArenaCenter(position));
    // 飛行高度の上限：着地位置から DRAGON_MAX_FLIGHT_HEIGHT まで。
    commands.insert_resource(super::dragon::DragonFlightCeiling {
        y: position.y + super::dragon::DRAGON_MAX_FLIGHT_HEIGHT,
    });

    let entity = commands
        .spawn((
            GameplayEntity,
            Dragon,
            WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(DRAGON_GLTF))),
            Transform::from_translation(spawn_position).with_scale(Vec3::splat(0.5)),
            GlobalTransform::default(),
            RigidBody::Static,
            super::character::Character::new(
                dragon_hp,
                dragon_hp,
                100,
                100,
                2,
                Vec3::new(6.0, 20.0, 6.0),
                super::character::damage::Team::Enemy,
            ),
            behavior,
            super::dragon::DragonActCues::default(),
            super::dragon::PlaceholderAnimator::default(),
            super::dragon::DragonAmbience::default(),
            super::dragon::DragonSteerPlan::default(),
        ))
        .id();

    // 部位別のボックスコライダーを子として生やす
    // （単一の巨大コライダーだと原点=足元に対して半分が地中に沈むため）。
    spawn_dragon_hitboxes(commands, entity);

    if intro_flight {
        commands
            .entity(entity)
            .insert(super::dragon::DragonSpawnIntro {
                from: spawn_position,
                to: position,
                elapsed: 0.0,
                duration: DRAGON_SPAWN_INTRO_DURATION,
            });
    }
}

/// `stone_arena31` を含む名前のメッシュ群の bounds から
/// ドラゴンのスポーン位置（アリーナ上面の中央・足元が接地する高さ）と
/// アリーナの最下面Y座標（落下判定のkill plane）を求める。
/// 見つからなければ None。
/// 戻り値は `(スポーン位置, bounds最小Y)`。
fn arena_spawn_origin(
    named_query: &Query<(Entity, &Name)>,
    children_query: &Query<&Children>,
    mesh_query: &Query<(&Mesh3d, &GlobalTransform)>,
    meshes: &Assets<Mesh>,
) -> Option<(Vec3, f32)> {
    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);
    let mut found = false;

    for (entity, name) in named_query.iter() {
        if !name
            .as_str()
            .to_ascii_lowercase()
            .contains(ARENA_SPAWN_NAME)
        {
            continue;
        }

        // 名前付きノード自身とその子孫のメッシュをすべて bounds に含める。
        let mut stack = vec![entity];
        while let Some(current) = stack.pop() {
            if let Ok((mesh3d, global_transform)) = mesh_query.get(current) {
                if let Some(mesh) = meshes.get(&mesh3d.0)
                    && let Some(positions) = mesh
                        .attribute(Mesh::ATTRIBUTE_POSITION)
                        .and_then(|attribute| attribute.as_float3())
                {
                    let matrix = global_transform.to_matrix();
                    for position in positions {
                        let world = matrix.transform_point3(Vec3::from_array(*position));
                        min = min.min(world);
                        max = max.max(world);
                        found = true;
                    }
                }
            }
            if let Ok(children) = children_query.get(current) {
                stack.extend(children.iter());
            }
        }
    }

    if !found {
        return None;
    }

    // bounds 上面の中央に足を置く。ドラゴンの原点は足元より
    // DRAGON_FEET_OFFSET だけ上にある（attack.rs の説明を参照）。
    Some((
        Vec3::new(
            (min.x + max.x) * 0.5,
            max.y + super::dragon::attack::dragon_feet_offset(),
            (min.z + max.z) * 0.5,
        ),
        min.y,
    ))
}

pub(super) fn spawn_dragon_after_elevator_arrival(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    meshes: Res<Assets<Mesh>>,
    time: Res<Time>,
    elevator: Res<super::elevator::ElevatorState>,
    mut encounter: ResMut<DragonEncounterSpawn>,
    // ドラゴン戦テスト（KAKEN_DRAGON_TEST）では専用アリーナへ出す。
    arena_test: Option<Res<super::combat_selftest::DragonArenaTest>>,
    difficulty: Res<Difficulty>,
    player_query: Query<&Transform, With<Player>>,
    named_query: Query<(Entity, &Name)>,
    children_query: Query<&Children>,
    mesh_query: Query<(&Mesh3d, &GlobalTransform)>,
    // サウンド系リソースはサウンドプラグインなしのテストでも
    // 動くよう Option で受け取る。
    sound_assets: Option<Res<super::sound::SoundAssets>>,
    sound_settings: Option<Res<super::sound::SoundSettings>>,
    audio: Option<Res<bevy_kira_audio::Audio>>,
    fx_assets: Option<Res<crate::gameplay::fx::particles::FxAssets>>,
) {
    if encounter.spawned || elevator.phase != Some(super::elevator::ElevatorPhase::Arrived) {
        return;
    }

    // アリーナboundsの最下面Y（浮島の落下判定kill plane）。
    // テストアリーナやフォールバック地点では取れないので None。
    let mut island_bottom_y = None;
    let position = if arena_test.is_some() {
        // テストモード：マップのアリーナを探さず、専用アリーナへ即出す。
        Some(dragon_test_dragon_position())
    } else {
        let arena = arena_spawn_origin(&named_query, &children_query, &mesh_query, &meshes);

        arena
            .map(|(pos, min_y)| {
                island_bottom_y = Some(min_y);
                pos
            })
            .or_else(|| {
                // マップ未読込などでアリーナが見つからない場合は少し待ち、
                // それでも駄目なら従来のエレベータ地点へフォールバックする。
                encounter.wait_elapsed += time.delta_secs();
                if encounter.wait_elapsed < encounter.fallback_delay {
                    return None;
                }
                elevator
                    .destination
                    .map(|destination| destination + DRAGON_SPAWN_OFFSET_FROM_ELEVATOR)
            })
    };

    let Some(position) = position else {
        return;
    };

    // 通常プレイでは、エレベーター到着だけで出現させず、
    // プレイヤーがアリーナ中心へ近づいたことを確認する。
    if arena_test.is_none() {
        let Some(player_transform) = player_query.iter().next() else {
            return;
        };
        let distance = Vec2::new(
            player_transform.translation.x - position.x,
            player_transform.translation.z - position.z,
        )
        .length();
        if distance > DRAGON_SPAWN_TRIGGER_RADIUS {
            return;
        }
    }

    // 浮島の最下面Yを落下判定へ引き渡す。アリーナboundsが取れた時だけ
    // 上書きし、取れない場合はマップ床メッシュから集計済みの値を残す
    // （ proximity::manage_map_proximity_colliders が設定）。
    if let Some(bottom) = island_bottom_y {
        commands.insert_resource(player::ground_stick::IslandKillPlane(Some(
            bottom - ARENA_KILL_PLANE_MARGIN,
        )));
    }

    // ドラゴン戦テストではアリーナへ即出すため出現シーケンスは省略する
    // （プレイヤー配置がドラゴンの現在位置を使うため）。
    let intro_flight = arena_test.is_none();
    spawn_dragon(
        &mut commands,
        &asset_server,
        position,
        intro_flight,
        &difficulty,
    );
    encounter.spawned = true;
    info!("[Dragon] Spawned at {position:?}");

    // 出現場所（着地地点）の周囲に黒い霧を発生させる。
    if DRAGON_SPAWN_FOG_ENABLED && let Some(fx) = fx_assets.as_ref() {
        let mut rng = rand::thread_rng();
        for i in 0..DRAGON_SPAWN_FOG_PUFFS {
            let angle = i as f32 / DRAGON_SPAWN_FOG_PUFFS as f32 * std::f32::consts::TAU
                + rng.gen_range(-0.3..0.3);
            let radius = rng.gen_range(0.0..2.5);
            let fog_position = position
                + Vec3::new(
                    angle.cos() * radius,
                    rng.gen_range(0.3..1.5),
                    angle.sin() * radius,
                );
            crate::gameplay::fx::particles::spawn_effect_lifetime(
                &mut commands,
                fx,
                crate::gameplay::fx::particles::FxKind::Fog,
                fog_position,
                DRAGON_SPAWN_FOG_LIFETIME,
            );
        }
    }

    // ドラゴン出現の咆哮（サウンド資産が揃っているときだけ鳴らす）。
    if let (Some(assets), Some(settings), Some(audio)) = (
        sound_assets.as_ref(),
        sound_settings.as_ref(),
        audio.as_ref(),
    ) {
        super::sound::play_dragon_roar(assets, settings, audio);
    }
}

/// 出現シーケンス：空の出現点から闘技場へ `DRAGON_SPAWN_INTRO_DURATION` 秒で
/// 滑空・着地する。終了時に `DragonSpawnIntro` を外し、
/// 通常のドラゴンAI（行動・ステアリング・攻撃）が引き継ぐ。
/// `DragonSpawnIntro` 付きの間は各ドラゴンシステムが `Without` で除外する。
pub fn update_dragon_spawn_intro(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    fx_assets: Option<Res<crate::gameplay::fx::particles::FxAssets>>,
    mut query: Query<
        (
            Entity,
            &mut super::dragon::DragonSpawnIntro,
            &mut Transform,
            &mut Position,
        ),
        With<Dragon>,
    >,
) {
    if pause_menu.open {
        return;
    }

    let dt = time.delta_secs();
    for (entity, mut intro, mut transform, mut position) in query.iter_mut() {
        intro.elapsed += dt;
        let t = (intro.elapsed / intro.duration).clamp(0.0, 1.0);
        // 滑らかに加速して着地する（smoothstep）。
        let ease = t * t * (3.0 - 2.0 * t);
        let pos = intro.from.lerp(intro.to, ease);
        transform.translation = pos;
        position.0 = pos;

        if t >= 1.0 {
            commands
                .entity(entity)
                .remove::<super::dragon::DragonSpawnIntro>();
            // 着地の砂埃。
            if let Some(fx) = &fx_assets {
                crate::gameplay::fx::particles::spawn_effect(
                    &mut commands,
                    fx,
                    crate::gameplay::fx::particles::FxKind::Dust,
                    intro.to + Vec3::Y * 0.5,
                );
            }
        }
    }
}

/// ドラゴン戦テスト（`KAKEN_DRAGON_TEST`）用：
/// エレベーターを「到着済み」にして、ドラゴンをアリーナへ即出現させる。
/// 通常フローではプレイヤーがエレベーターでアリーナへ上がるまで
/// ドラゴンは出ないが、テストでは待たずに戦闘を始められる。
pub fn dragon_test_prepare_elevator(
    mut elevator: ResMut<super::elevator::ElevatorState>,
    encounter: Res<DragonEncounterSpawn>,
) {
    if encounter.spawned {
        return;
    }
    elevator.phase = Some(super::elevator::ElevatorPhase::Arrived);
}

/// ドラゴン戦テスト用：マップとは無関係の専用アリーナを一度だけ生成する。
/// 当たり判定付きの平らな床（上面が `DRAGON_TEST_ARENA_CENTER.y`）と、
/// 外周を囲む高さ `DRAGON_TEST_WALL_HEIGHT` の壁4枚。
/// プレイヤーもドラゴンもこの中だけで戦い、端から落ちない。
pub fn setup_dragon_test_arena(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut test: ResMut<super::combat_selftest::DragonArenaTest>,
) {
    if test.arena_spawned {
        return;
    }
    test.arena_spawned = true;

    let center = DRAGON_TEST_ARENA_CENTER;
    let floor_center_y = center.y - DRAGON_TEST_FLOOR_THICKNESS * 0.5;
    let wall_center_y = center.y + DRAGON_TEST_WALL_HEIGHT * 0.5;

    // 床：上面が center.y に来る厚さ DRAGON_TEST_FLOOR_THICKNESS の板。
    commands.spawn((
        GameplayEntity,
        Name::new("dragon_test_arena_floor"),
        Mesh3d(meshes.add(Cuboid::new(
            DRAGON_TEST_ARENA_HALF * 2.0,
            DRAGON_TEST_FLOOR_THICKNESS,
            DRAGON_TEST_ARENA_HALF * 2.0,
        ))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.32, 0.42, 0.30),
            ..default()
        })),
        Transform::from_xyz(center.x, floor_center_y, center.z),
        GlobalTransform::from_xyz(center.x, floor_center_y, center.z),
        // 物理側の Position/Rotation は Transform とは別管理。
        // Static ボディでも明示しないと原点に置かれてしまう。
        Position(Vec3::new(center.x, floor_center_y, center.z)),
        Rotation::IDENTITY,
        RigidBody::Static,
        // Collider::cuboid は全長を取る（内部で0.5倍）。
        // 床は 80x2x80、上面が center.y=0 になる。
        Collider::cuboid(
            DRAGON_TEST_ARENA_HALF * 2.0,
            DRAGON_TEST_FLOOR_THICKNESS,
            DRAGON_TEST_ARENA_HALF * 2.0,
        ),
    ));

    // 外周の壁4枚（Z方向2枚・X方向2枚）。
    let wall_z_size = Vec3::new(
        DRAGON_TEST_ARENA_HALF * 2.0 + DRAGON_TEST_WALL_THICKNESS * 2.0,
        DRAGON_TEST_WALL_HEIGHT,
        DRAGON_TEST_WALL_THICKNESS,
    );
    let wall_x_size = Vec3::new(
        DRAGON_TEST_WALL_THICKNESS,
        DRAGON_TEST_WALL_HEIGHT,
        DRAGON_TEST_ARENA_HALF * 2.0,
    );
    let wall_specs = [
        (
            Vec3::new(center.x, wall_center_y, center.z - DRAGON_TEST_ARENA_HALF),
            wall_z_size,
        ),
        (
            Vec3::new(center.x, wall_center_y, center.z + DRAGON_TEST_ARENA_HALF),
            wall_z_size,
        ),
        (
            Vec3::new(center.x - DRAGON_TEST_ARENA_HALF, wall_center_y, center.z),
            wall_x_size,
        ),
        (
            Vec3::new(center.x + DRAGON_TEST_ARENA_HALF, wall_center_y, center.z),
            wall_x_size,
        ),
    ];
    for (translation, size) in wall_specs {
        commands.spawn((
            GameplayEntity,
            Name::new("dragon_test_arena_wall"),
            Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.45, 0.35, 0.25),
                ..default()
            })),
            Transform::from_translation(translation),
            GlobalTransform::from_translation(translation),
            Position(translation),
            Rotation::IDENTITY,
            RigidBody::Static,
            Collider::cuboid(size.x, size.y, size.z),
        ));
    }

    info!("[DragonTest] Arena spawned at {center:?}");
}

/// ドラゴン戦テスト用：ドラゴン出現後、プレイヤーをアリーナの床へ
/// ドラゴンの近くへ一度だけ移動させ、ドラゴンの方を向かせる。
/// 床の高さはドラゴン原点（足元+DRAGON_FEET_OFFSET）から逆算するため、
/// マップの実形状が読み込まれてからでないと配置できない。
pub fn place_player_for_dragon_test(
    mut test: ResMut<super::combat_selftest::DragonArenaTest>,
    dragon_query: Query<&Transform, (With<Dragon>, Without<Player>)>,
    mut player_query: Query<
        (
            &mut Transform,
            &mut Position,
            &mut LinearVelocity,
            &mut LookAngles,
            Option<&mut super::player::PlayerRecoveryCheckpoint>,
            Option<&PlayerColliderInitialized>,
        ),
        With<Player>,
    >,
) {
    if test.player_placed {
        return;
    }
    let Ok(dragon_transform) = dragon_query.single() else {
        return;
    };
    let dragon_pos = dragon_transform.translation;

    // ドラゴン足元の床から10m離れた水平位置へ置き、ドラゴンの方を向かせる。
    // Position はカプセルの中心なので、床上面 + 半高 + わずかな隙間に置く
    // （床にめり込んだ状態でスポーンすると抜け落ちる）。
    let floor_y = dragon_pos.y - super::dragon::attack::dragon_feet_offset();
    let feet_pos = Vec3::new(dragon_pos.x, floor_y, dragon_pos.z + 10.0);
    let to_dragon = Vec3::new(dragon_pos.x - feet_pos.x, 0.0, dragon_pos.z - feet_pos.z);
    // LookAngles/rotation の forward は -Z 基準：
    // yaw = atan2(-dir.x, -dir.z) で目的方向を向く。
    let yaw = if to_dragon.length_squared() > 1e-4 {
        (-to_dragon.x).atan2(-to_dragon.z)
    } else {
        0.0
    };

    for (mut transform, mut position, mut velocity, mut look, checkpoint, collider_info) in
        player_query.iter_mut()
    {
        let half_height = collider_info
            .map(|info| info.half_height)
            .unwrap_or(crate::gameplay::PLAYER_COLLIDER_HALF_HEIGHT);
        let target = feet_pos + Vec3::Y * (half_height + 0.05);
        transform.translation = target;
        transform.rotation = Quat::from_rotation_y(yaw);
        // GlobalTransform は TransformSystems::Propagate が
        // 次フレームにワールド座標へ伝播する。
        position.0 = target;
        *velocity = LinearVelocity::ZERO;
        look.yaw = yaw;
        look.pitch = 0.0;
        if let Some(mut checkpoint) = checkpoint {
            checkpoint.position = target;
        }
    }
    test.player_placed = true;
    info!("[DragonTest] Player placed at feet_pos={feet_pos:?} facing the dragon");
}

/// ドラゴン戦テスト用デバッグ：ドラゴンの子孫ノード（ボーン）の
/// 最も低いワールドYを1秒ごとにログ出力する。
/// `DRAGON_FEET_OFFSET`（足元までの距離）の実測調整用。
/// 最初の15サンプルだけ出す。
pub fn dragon_test_log_dragon_feet(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut timer: Local<f32>,
    mut count: Local<u8>,
    dragon_query: Query<Entity, (With<Dragon>, Without<Player>)>,
    children_query: Query<&Children>,
    transform_query: Query<&GlobalTransform>,
) {
    if pause_menu.open || *count >= 15 {
        return;
    }
    *timer += time.delta_secs();
    if *timer < 1.0 {
        return;
    }
    *timer = 0.0;
    *count += 1;

    let Ok(dragon) = dragon_query.single() else {
        return;
    };
    // ドラゴン自身と全子孫の GlobalTransform を走査する。
    let mut min_y = f32::MAX;
    let mut origin_y = f32::NAN;
    let mut stack = vec![dragon];
    while let Some(entity) = stack.pop() {
        if let Ok(global) = transform_query.get(entity) {
            let y = global.translation().y;
            if entity == dragon {
                origin_y = y;
            }
            min_y = min_y.min(y);
        }
        if let Ok(children) = children_query.get(entity) {
            stack.extend(children.iter());
        }
    }
    info!(
        "[DragonTest] feet probe: origin_y={origin_y:.3} lowest_node_y={min_y:.3} (sample {})",
        *count
    );
}

/// スカイドームをカメラ位置に追従させる。
/// マップが原点から離れているため、ドームが常に
/// プレイヤーを包むようにカメラの位置に合わせる。
pub fn follow_sky_dome(
    camera_query: Query<&GlobalTransform, (With<Camera3d>, Without<SkyDome>)>,
    mut sky_query: Query<&mut Transform, (With<SkyDome>, Without<Camera3d>)>,
) {
    let Ok(camera) = camera_query.single() else {
        return;
    };

    for mut transform in &mut sky_query {
        transform.translation = camera.translation();
    }
}

/// マップ・ボス・プレイヤー・共有アニメーションリソースを生成する。
pub fn setup_game(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut pause_menu: ResMut<PauseMenuState>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut dragon_encounter: ResMut<DragonEncounterSpawn>,
    selftest: Option<Res<super::combat_selftest::CombatSelfTest>>,
    settings: Res<crate::menu::settings::GameSettings>,
    difficulty: Res<Difficulty>,
) {
    pause_menu.open = false;
    dragon_encounter.spawned = false;
    let player_hp = difficulty.params().player_hp;
    let dragon_hp = difficulty.params().dragon_hp;

    // 見た目用マップ
    commands.spawn((
        GameplayEntity,
        MapSceneRoot,
        WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(MAP_GLB))),
        Transform::IDENTITY,
    ));

    // 当たり判定用マップ
    let collider_entity = commands
        .spawn((
            GameplayEntity,
            WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(MAP_COL_GLB))),
            Visibility::Hidden,
            Transform::IDENTITY,
            MapColliderRoot,
        ))
        .id();

    commands.insert_resource(MapColliderScene(collider_entity));

    // 自動戦闘ハーネスをエレベーターの移動に依存させない。
    if selftest.is_some() {
        // 難易度による攻撃パターン補正（通常出現と同じ扱い）。
        let mut dragon_behavior = super::dragon::DragonBehavior::default();
        difficulty.scale_dragon_patterns(&mut dragon_behavior.attack_patterns);
        let dragon_entity = commands
            .spawn((
                GameplayEntity,
                Dragon,
                WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(DRAGON_GLTF))),
                Transform::from_translation(SELFTEST_DRAGON_POSITION).with_scale(Vec3::splat(0.5)),
                GlobalTransform::default(), // 攻撃判定ゾーンのチェック用ワールド座標
                RigidBody::Static,
                super::character::Character::new(
                    dragon_hp,
                    dragon_hp,
                    100,
                    100,
                    2,
                    // 攻撃判定ゾーンのチェック（damage.rs）で使うヒットボリューム
                    // （全幅・全高・全奥行）。ボスのエンティティはy=10に浮いており、
                    // メッシュは数ユニット四方あるため、アリーナの床から届くよう
                    // 十分な高さを確保する：エンティティ原点の周囲y=0..20をカバー。
                    // 詳細はmemo2.txtの[B1] / [B5]を参照。
                    Vec3::new(6.0, 20.0, 6.0),
                    super::character::damage::Team::Enemy,
                ),
                dragon_behavior,
                super::dragon::DragonActCues::default(),
                super::dragon::PlaceholderAnimator::default(),
                super::dragon::DragonAmbience::default(),
            ))
            .id();
        spawn_dragon_hitboxes(&mut commands, dragon_entity);
        commands.insert_resource(super::dragon::crystal::CrystalWaveTracker::default());
        dragon_encounter.spawned = true;
    }

    // 空: assets/3d/sky/skybox.glb があればGLBシーンをそのまま使い、
    // なければパノラマテクスチャを内側から見える球体に貼る。
    if skybox_uses_glb() {
        commands.spawn((
            GameplayEntity,
            SkyDome,
            WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(SKY_GLB))),
            Transform::IDENTITY,
        ));
    } else {
        let sky_texture: Handle<Image> = asset_server.load(SKY_PANORAMA_TEXTURE);
        commands.spawn((
            GameplayEntity,
            SkyDome,
            Mesh3d(meshes.add(Sphere::new(800.0).mesh().uv(64, 32))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgba(
                    super::constants::SKY_TEXTURE_BRIGHTNESS,
                    super::constants::SKY_TEXTURE_BRIGHTNESS,
                    super::constants::SKY_TEXTURE_BRIGHTNESS,
                    1.0,
                ),
                base_color_texture: Some(sky_texture),
                unlit: true,
                cull_mode: Some(Face::Front),
                ..default()
            })),
            // SKY_DOME_YAW_OFFSET でパノラマを180°回し、
            // 明部（晴れ）がプレイヤー正面(-Z)を向くようにする。
            Transform::from_rotation(
                Quat::from_rotation_y(super::constants::SKY_DOME_YAW_OFFSET)
                    * Quat::from_euler(
                        EulerRot::XYZ,
                        SKY_DOME_ROTATION.x,
                        SKY_DOME_ROTATION.y,
                        SKY_DOME_ROTATION.z,
                    ),
            ),
        ));
    }

    // ライト
    commands.insert_resource(GlobalAmbientLight {
        // Blenderのワールド光は無彩色なので、青みのある色をやめて
        // ニュートラルにする（AgXトーンマッピングと合わせて
        // Blenderレンダリングに近い発色を目指す）。
        color: Color::WHITE,
        brightness: settings.graphics_quality.ambient_brightness(),
        ..default()
    });
    commands.insert_resource(ClearColor(Color::srgb(0.5, 0.7, 1.0)));

    commands.spawn((
        GameplayEntity,
        DirectionalLight {
            illuminance: super::constants::SUN_ILLUMINANCE,
            ..default()
        },
        Transform::from_xyz(5.0, 8.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // 破壊可能な木箱（剣で壊すと物理デブリになる）
    super::breakable::spawn_breakable_barrels(&mut commands, &asset_server);

    // プレイヤーのFBXクリップはGLBに変換済みで、Siroino/Mixamoリグを共有する。
    let mut player_graph = AnimationGraph::new();
    let player_idle_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_IDLE_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_walk_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_WALK_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_sprint_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_SPRINT_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_run_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_RUN_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_sprint_left_node = player_graph.add_clip(
        asset_server
            .load(GltfAssetLabel::Animation(0).from_asset(PLAYER_SPRINT_LEFT_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_jog_diagonal_node = player_graph.add_clip(
        asset_server
            .load(GltfAssetLabel::Animation(0).from_asset(PLAYER_JOG_DIAGONAL_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_side_step_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_SIDE_STEP_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_jump_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_JUMP_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_roll_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_ROLL_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_guard_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_GUARD_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    let player_cast_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_CAST_ANIMATION_GLB)),
        1.0,
        player_graph.root,
    );
    // 通常攻撃クリップ（GreatSwordPack）。状況に応じて
    // player::attack::select_attack_clip が選ぶ。
    let player_attack_slash1_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_ATTACK_SLASH1_GLB)),
        1.0,
        player_graph.root,
    );
    let player_attack_slash3_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_ATTACK_SLASH3_GLB)),
        1.0,
        player_graph.root,
    );
    let player_attack_slash4_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_ATTACK_SLASH4_GLB)),
        1.0,
        player_graph.root,
    );
    let player_attack_slash5_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_ATTACK_SLASH5_GLB)),
        1.0,
        player_graph.root,
    );
    let player_attack_heavy_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_ATTACK_HEAVY_GLB)),
        1.0,
        player_graph.root,
    );
    let player_attack_impact_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_ATTACK_IMPACT_GLB)),
        1.0,
        player_graph.root,
    );
    let player_attack_spin_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_ATTACK_SPIN_GLB)),
        1.0,
        player_graph.root,
    );
    let player_attack_slide_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_ATTACK_SLIDE_GLB)),
        1.0,
        player_graph.root,
    );
    let player_attack_jump_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_ATTACK_JUMP_GLB)),
        1.0,
        player_graph.root,
    );
    // 被弾フリンチ・死亡モーション（PLAYER_HURT_REACTION /
    // PLAYER_DEATH_ANIMATION が false のときもノードは登録する。
    // 使われないだけで害はない）。
    let player_hurt_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_HURT_GLB)),
        1.0,
        player_graph.root,
    );
    let player_death_node = player_graph.add_clip(
        asset_server.load(GltfAssetLabel::Animation(0).from_asset(PLAYER_DEATH_GLB)),
        1.0,
        player_graph.root,
    );
    let player_graph_handle = AnimationGraphHandle(graphs.add(player_graph));
    commands.insert_resource(PlayerAnimations {
        graph: player_graph_handle.clone(),
        idle_node: player_idle_node,
        walk_node: player_walk_node,
        sprint_node: player_sprint_node,
        run_node: player_run_node,
        sprint_left_node: player_sprint_left_node,
        jog_diagonal_node: player_jog_diagonal_node,
        side_step_node: player_side_step_node,
        jump_node: player_jump_node,
        roll_node: player_roll_node,
        guard_node: player_guard_node,
        cast_node: player_cast_node,
        attack_slash1_node: player_attack_slash1_node,
        attack_slash3_node: player_attack_slash3_node,
        attack_slash4_node: player_attack_slash4_node,
        attack_slash5_node: player_attack_slash5_node,
        attack_heavy_node: player_attack_heavy_node,
        attack_impact_node: player_attack_impact_node,
        attack_spin_node: player_attack_spin_node,
        attack_slide_node: player_attack_slide_node,
        attack_jump_node: player_attack_jump_node,
        hurt_node: player_hurt_node,
        death_node: player_death_node,
    });

    info!(
        "[Scene] Player animations loaded: idle = {:?}, walk = {:?}, sprint = {:?}",
        player_idle_node, player_walk_node, player_sprint_node
    );

    // ドラゴンのアニメーションクリップ（assets/3d/dragon/animations/*.glb）。
    // 未配置のクリップはスキップされ、プレースホルダ表示のままになる。
    let dragon_animations = super::dragon::build_dragon_animations(&mut *graphs, &asset_server);
    commands.insert_resource(dragon_animations);
    // ---------------------------------------------------------------------------
    // プレイヤーのスポーン（ソロ）
    // ---------------------------------------------------------------------------

    let player_spawn_position = Vec3::new(58.0, -8.0, 65.0);
    let player_entity = commands
        .spawn((
            GameplayEntity,
            Player,
            LocalPlayer,
            super::player::PlayerRecoveryCheckpoint {
                position: player_spawn_position,
            },
            LookAngles {
                yaw: 0.0,
                pitch: 0.0,
            },
            // コライダーの底面をスポーン地点のアリーナ床に合わせる。
            Transform::from_translation(player_spawn_position),
            GlobalTransform::default(), // 攻撃判定ゾーンのチェック用ワールド座標
            // プレイヤーモデル等の可視子が InheritedVisibility を
            // 正しく継承できるようにする（B0004警告の解消）。
            Visibility::Inherited,
            // キネマティック化：動的剛体+ソルバーだと、でこぼこした
            // 地形メッシュの接触法線が毎ステップ水平速度を削り、
            // 草地でダッシュが効かなくなっていた。移動は
            // player_move_and_slide が MoveAndSlide で直接計算する。
            RigidBody::Kinematic,
            // ソルバーの位置積分を無効化する。これがないと
            // integrate_positions が LinearVelocity*dt を Position に
            // 加算し、writeback がソルバー側の衝突結果で Transform を
            // 上書きしてしまい、move_and_slide の結果が毎ティック
            // 破棄される(=実質ソルバー移動に戻り減速が再発する)。
            avian3d::prelude::CustomPositionIntegration,
            Collider::capsule(
                PLAYER_INITIAL_COLLIDER_RADIUS,
                PLAYER_INITIAL_COLLIDER_LENGTH,
            ),
            IkState::default(),
            PlayerJumpState::default(),
            PlayerMoveIntent::default(),
        ))
        .insert((
            SweptCcd::default(),
            LockedAxes::ROTATION_LOCKED,
            // でこぼこした地形メッシュ(数万枚の三角形)の上で
            // カプセルが常時接触し、デフォルト摩擦0.5だと接線方向の
            // 速度が毎ステップ削られてダッシュが効かなくなる。
            // 動的摩擦を下げて微小な凹凸を滑るようにする。
            // Minルールで地形側の摩擦に関わらずこの値が使われる。
            Friction::new(0.1)
                .with_static_coefficient(0.3)
                .with_combine_rule(CoefficientCombine::Min),
            // ダッシュ減速の原因特定用。実際に接触している
            // コライダーのエンティティ一覧を保持する。
            avian3d::prelude::CollidingEntities::default(),
            LinearVelocity::ZERO,
            AngularVelocity::ZERO,
            super::character::Character::new(
                player_hp,
                player_hp,
                100,
                100,
                2,
                // 攻撃判定ゾーンのチェック（damage.rs）で使うヒットボリューム
                // （全幅・全高・全奥行）。プレイヤーモデルをおおよそカプセル状に
                // 囲む大きさで、ボスの攻撃がプレイヤーの原点だけでなく
                // 体全体に届くようにする。詳細はmemo2.txtの[B1] / [B5]を参照。
                Vec3::new(0.8, 1.8, 0.8),
                super::character::damage::Team::Player,
            ),
        ))
        .id();

    // 読み込んだアーマチュアを正立させつつ、元のモデル原点を維持する。
    commands.entity(player_entity).with_child((
        GameplayEntity,
        super::ik::PlayerVisualRoot,
        super::ik::FootContactOffset::default(),
        WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(PLAYER_GLB))),
        player_graph_handle,
        super::ik::upright_player_visual_transform(),
    ));

    info!("[Scene] Player model spawned with animation graph");

    // カメラはGameCameraPluginがスポーンする
}

pub fn initialize_player_collider(
    mut commands: Commands,
    players: Query<
        (Entity, &Children, &Transform),
        (With<Player>, Without<PlayerColliderInitialized>),
    >,
    visual_roots: Query<&Children, With<super::ik::PlayerVisualRoot>>,
    mut visual_root_transforms: Query<
        &mut Transform,
        (With<super::ik::PlayerVisualRoot>, Without<Player>),
    >,
    children_query: Query<&Children>,
    mesh_query: Query<(&Mesh3d, &GlobalTransform)>,
    meshes: Res<Assets<Mesh>>,
) {
    for (player_entity, children, player_transform) in &players {
        let mut stack = Vec::new();
        let mut visual_root_entity = None;

        for child in children.iter() {
            if let Ok(root_children) = visual_roots.get(child) {
                visual_root_entity = Some(child);
                stack.extend(root_children.iter());
            }
        }

        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        let mut found = false;

        while let Some(entity) = stack.pop() {
            if let Ok((mesh_handle, global_transform)) = mesh_query.get(entity) {
                if let Some(mesh) = meshes.get(&mesh_handle.0) {
                    if let Some(positions) = mesh
                        .attribute(Mesh::ATTRIBUTE_POSITION)
                        .and_then(|attribute| attribute.as_float3())
                    {
                        let matrix = global_transform.to_matrix();

                        for position in positions {
                            let world_position =
                                matrix.transform_point3(Vec3::from_array(*position));

                            min_y = min_y.min(world_position.y);
                            max_y = max_y.max(world_position.y);
                            found = true;
                        }
                    }
                }
            }
            if let Ok(descendants) = children_query.get(entity) {
                stack.extend(descendants.iter());
            }
        }

        if !found {
            continue;
        }

        let height = max_y - min_y;

        if !height.is_finite() || height <= 0.1 {
            continue;
        }

        let radius = (height * 0.14).clamp(0.14, 0.22);
        let capsule_length = (height - radius * 2.0).max(0.0);
        commands.entity(player_entity).insert((
            Collider::capsule(radius, capsule_length),
            PlayerColliderInitialized {
                half_height: height * 0.5,
            },
        ));

        // メッシュ底面(足)をカプセル底面に合わせる。
        // モデル原点はカプセル中心より上にあるため、この補正がないと
        // 地面に立ったとき見た目の足が浮いて見える。
        if let Some(visual_root) = visual_root_entity {
            let mesh_bottom_relative = min_y - player_transform.translation.y;
            let capsule_bottom_relative = -height * 0.5;
            let float_offset = mesh_bottom_relative - capsule_bottom_relative;

            if float_offset.abs() > 0.001
                && let Ok(mut visual_transform) = visual_root_transforms.get_mut(visual_root)
            {
                visual_transform.translation.y -= float_offset;
                info!("[Player] Aligned visual feet to capsule bottom by {float_offset:.3}");
            }
        }

        info!(
            "[Player] Collider initialized: model_height={:.3}, radius={:.3}, length={:.3}",
            height, radius, capsule_length
        );
        debug!(
            "[Player collider debug] mesh_bottom_y={:.3} mesh_top_y={:.3} mesh_height={:.3} root_relative_bounds=[{:.3},{:.3}]",
            min_y,
            max_y,
            max_y - min_y,
            min_y - player_transform.translation.y,
            max_y - player_transform.translation.y,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::animation::AnimationClip;
    use bevy::asset::{AssetApp, AssetPlugin};
    use bevy::gltf::Gltf;

    #[test]
    fn dragon_spawns_when_player_enters_arena_center_radius() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<AnimationGraph>()
            .init_asset::<AnimationClip>()
            .init_asset::<Gltf>()
            .init_asset::<WorldAsset>()
            .init_asset::<Image>()
            .insert_resource(PauseMenuState::default())
            .init_resource::<DragonEncounterSpawn>()
            .init_resource::<super::elevator::ElevatorState>()
            .init_resource::<Difficulty>()
            .insert_resource(crate::menu::settings::GameSettings::default())
            .add_systems(Startup, setup_game)
            .add_systems(Update, spawn_dragon_after_elevator_arrival);

        app.world_mut().run_schedule(Startup);

        let world = app.world_mut();
        let mut players = world.query_filtered::<Entity, With<Player>>();
        let player_entities = players.iter(world).collect::<Vec<_>>();
        assert_eq!(player_entities.len(), 1);
        let player_transform = world.get::<Transform>(player_entities[0]).unwrap();
        assert_eq!(player_transform.translation, Vec3::new(58.0, -8.0, 65.0));
        let player = world.get::<Character>(player_entities[0]).unwrap();
        assert_eq!(player.hp, 100);
        assert_eq!(player.team, super::super::character::damage::Team::Player);

        let mut dragons = world.query_filtered::<Entity, With<Dragon>>();
        assert_eq!(dragons.iter(world).count(), 0);

        {
            let mut elevator = world.resource_mut::<super::elevator::ElevatorState>();
            elevator.phase = Some(super::elevator::ElevatorPhase::Arrived);
            elevator.destination = Some(Vec3::new(34.0, 12.0, -106.0));
        }
        // アリーナが見つからない場合のフォールバックを即時発動させる。
        world.resource_mut::<DragonEncounterSpawn>().fallback_delay = 0.0;
        app.update();

        {
            let world = app.world_mut();
            let player = player_entities[0];
            let center = Vec3::new(31.0, 0.0, -101.0);
            world.get_mut::<Transform>(player).unwrap().translation =
                Vec3::new(center.x + DRAGON_SPAWN_TRIGGER_RADIUS + 0.1, 0.0, center.z);
        }
        app.update();
        {
            let world = app.world_mut();
            let mut dragons = world.query_filtered::<Entity, With<Dragon>>();
            assert_eq!(dragons.iter(world).count(), 0);
        }

        {
            let world = app.world_mut();
            let player = player_entities[0];
            let center = Vec3::new(31.0, 0.0, -101.0);
            world.get_mut::<Transform>(player).unwrap().translation =
                Vec3::new(center.x + DRAGON_SPAWN_TRIGGER_RADIUS - 0.1, 0.0, center.z);
        }
        app.update();

        let world = app.world_mut();
        let mut dragons = world.query_filtered::<Entity, With<Dragon>>();
        let dragon_entities = dragons.iter(world).collect::<Vec<_>>();
        assert_eq!(dragon_entities.len(), 1);
        let dragon_transform = world.get::<Transform>(dragon_entities[0]).unwrap();
        // 出現シーケンスで空中（着地位置+DRAGON_SPAWN_INTRO_OFFSET）に出る。
        assert_eq!(
            dragon_transform.translation,
            Vec3::new(31.0, 22.0, -101.0) + DRAGON_SPAWN_INTRO_OFFSET
        );
        assert!(
            world
                .get::<super::dragon::DragonSpawnIntro>(dragon_entities[0])
                .is_some(),
            "出現シーケンス用の DragonSpawnIntro が付いていない"
        );
        let dragon = world.get::<Character>(dragon_entities[0]).unwrap();
        assert_eq!(dragon.hp, 1000);
        assert_eq!(dragon.team, super::super::character::damage::Team::Enemy);

        app.update();
        let world = app.world_mut();
        let mut dragons = world.query_filtered::<Entity, With<Dragon>>();
        assert_eq!(dragons.iter(world).count(), 1);
    }

    #[test]
    fn dragon_spawns_on_stone_arena31() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<AnimationGraph>()
            .init_asset::<AnimationClip>()
            .init_asset::<Gltf>()
            .init_asset::<WorldAsset>()
            .init_asset::<Image>()
            .insert_resource(PauseMenuState::default())
            .init_resource::<DragonEncounterSpawn>()
            .init_resource::<super::elevator::ElevatorState>()
            .init_resource::<Difficulty>()
            .insert_resource(crate::menu::settings::GameSettings::default())
            .add_systems(Startup, setup_game)
            .add_systems(Update, spawn_dragon_after_elevator_arrival);

        app.world_mut().run_schedule(Startup);

        // stone_arena31 の代わりに 10x2x10 の直方体メッシュを置く。
        // bounds = x[45,55] y[19,21] z[-85,-75] → スポーンは (50, 30.5, -80)。
        {
            let world = app.world_mut();
            let mut players = world.query_filtered::<Entity, With<Player>>();
            let player = players.single(world).unwrap();
            world.get_mut::<Transform>(player).unwrap().translation = Vec3::new(50.0, 21.0, -80.0);
            let mesh = world
                .resource_mut::<Assets<Mesh>>()
                .add(Cuboid::new(10.0, 2.0, 10.0));
            world.spawn((
                Name::new("stone_arena31"),
                Mesh3d(mesh),
                Transform::from_xyz(50.0, 20.0, -80.0),
                GlobalTransform::from_xyz(50.0, 20.0, -80.0),
            ));

            let mut elevator = world.resource_mut::<super::elevator::ElevatorState>();
            elevator.phase = Some(super::elevator::ElevatorPhase::Arrived);
            elevator.destination = Some(Vec3::new(34.0, 12.0, -106.0));
        }
        app.update();

        let world = app.world_mut();
        let mut dragons = world.query_filtered::<Entity, With<Dragon>>();
        let dragon_entities = dragons.iter(world).collect::<Vec<_>>();
        assert_eq!(dragon_entities.len(), 1);
        let dragon_transform = world.get::<Transform>(dragon_entities[0]).unwrap();
        // 出現シーケンスで空中（アリーナ上面+DRAGON_SPAWN_INTRO_OFFSET）に出る。
        assert_eq!(
            dragon_transform.translation,
            Vec3::new(
                50.0,
                21.0 + super::dragon::attack::dragon_feet_offset(),
                -80.0
            ) + DRAGON_SPAWN_INTRO_OFFSET
        );
    }

    /// ドラゴン戦テスト（KAKEN_DRAGON_TEST）：エレベーターが強制到着扱いに
    /// なり、ドラゴン出現後にプレイヤーがアリーナの床へ置かれること。
    #[test]
    fn dragon_test_mode_places_player_near_the_dragon() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .insert_resource(PauseMenuState::default())
            .init_resource::<super::elevator::ElevatorState>()
            .init_resource::<DragonEncounterSpawn>()
            .insert_resource(super::combat_selftest::DragonArenaTest::default())
            .add_systems(
                Update,
                (
                    setup_dragon_test_arena,
                    dragon_test_prepare_elevator,
                    place_player_for_dragon_test,
                ),
            );

        // エレベーターが「到着済み」に強制される（ドラゴン即出現のトリガー）。
        app.update();
        assert_eq!(
            app.world()
                .resource::<super::elevator::ElevatorState>()
                .phase,
            Some(super::elevator::ElevatorPhase::Arrived)
        );

        // 専用アリーナ（床＋壁）が一度だけ生成される。
        {
            let world = app.world_mut();
            let floor_count = world
                .query_filtered::<Entity, With<Name>>()
                .iter(world)
                .filter(|entity| {
                    world
                        .get::<Name>(*entity)
                        .is_some_and(|name| name.as_str() == "dragon_test_arena_floor")
                })
                .count();
            assert_eq!(floor_count, 1);
        }

        // テストアリーナのドラゴン出現位置とプレイヤーを配置。
        app.world_mut().spawn((
            Dragon,
            Transform::from_translation(dragon_test_dragon_position()),
        ));
        app.world_mut().spawn((
            Player,
            Transform::from_xyz(0.0, -7.98, 5.0),
            Position(Vec3::new(0.0, -7.98, 5.0)),
            LinearVelocity::ZERO,
            LookAngles {
                yaw: 0.0,
                pitch: 0.0,
            },
            super::player::PlayerRecoveryCheckpoint {
                position: Vec3::ZERO,
            },
        ));

        app.update();

        let world = app.world_mut();
        // プレイヤーはドラゴン足元の床（y=0）から10m、ドラゴンの方（-Z）を向く。
        // Position はカプセル中心なので床 + 半高(0.546) + 0.05 の高さに置かれる。
        let player_transform = {
            let mut query = world.query_filtered::<&Transform, With<Player>>();
            *query.single(world).unwrap()
        };
        assert_eq!(
            player_transform.translation,
            Vec3::new(
                0.0,
                crate::gameplay::PLAYER_COLLIDER_HALF_HEIGHT + 0.05,
                -1998.0
            )
        );
        let look = {
            let mut query = world.query_filtered::<&LookAngles, With<Player>>();
            let look = query.single(world).unwrap();
            (look.yaw, look.pitch)
        };
        assert_eq!(look, (0.0, 0.0));
        assert!(
            app.world()
                .resource::<super::combat_selftest::DragonArenaTest>()
                .player_placed
        );
    }
}
