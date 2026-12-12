use super::ik::IkState;
use super::map::MapColliderRoot;
use super::map::MapColliderScene;
use super::*;
use bevy::gltf::GltfAssetLabel;
use bevy::render::render_resource::Face;

const DRAGON_SPAWN_OFFSET_FROM_ELEVATOR: Vec3 = Vec3::new(-3.0, 10.0, 5.0);
const SELFTEST_DRAGON_POSITION: Vec3 = Vec3::new(-3.0, 10.0, 5.0);

/// ドラゴンのスポーン先となる闘技場メッシュの名前（部分一致）。
const ARENA_SPAWN_NAME: &str = "stone_arena31";

/// アリーナが見つからない場合にエレベータ地点へフォールバックするまでの秒数。
const DRAGON_SPAWN_FALLBACK_DELAY: f32 = 5.0;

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

fn dragon_collision_shape() -> Collider {
    let vertices = vec![
        Vec3::new(-2.5, -10.0, -2.0),
        Vec3::new(2.5, -10.0, -2.0),
        Vec3::new(-2.5, -10.0, 2.0),
        Vec3::new(2.5, -10.0, 2.0),
        Vec3::new(-3.0, 0.0, -2.5),
        Vec3::new(3.0, 0.0, -2.5),
        Vec3::new(-3.0, 0.0, 2.5),
        Vec3::new(3.0, 0.0, 2.5),
        Vec3::new(-1.8, 10.0, -1.5),
        Vec3::new(1.8, 10.0, -1.5),
        Vec3::new(-1.8, 10.0, 1.5),
        Vec3::new(1.8, 10.0, 1.5),
    ];

    Collider::convex_hull(vertices).unwrap_or_else(|| Collider::cuboid(2.0, 2.0, 2.0))
}

fn spawn_dragon(commands: &mut Commands, asset_server: &AssetServer, position: Vec3) {
    commands.spawn((
        GameplayEntity,
        Dragon,
        WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(DRAGON_GLTF))),
        Transform::from_translation(position).with_scale(Vec3::splat(0.5)),
        GlobalTransform::default(),
        RigidBody::Static,
        dragon_collision_shape(),
        super::character::Character::new(
            1000,
            1000,
            100,
            100,
            2,
            Vec3::new(6.0, 20.0, 6.0),
            super::character::damage::Team::Enemy,
        ),
        super::dragon::DragonBehavior::default(),
        super::dragon::DragonActCues::default(),
        super::dragon::PlaceholderAnimator::default(),
        super::dragon::DragonAmbience::default(),
        super::dragon::DragonSteerPlan::default(),
    ));
}

/// `stone_arena31` を含む名前のメッシュ群の bounds から
/// ドラゴンのスポーン位置（アリーナ上面の中央・足元が接地する高さ）を求める。
/// 見つからなければ None。
fn arena_spawn_origin(
    named_query: &Query<(Entity, &Name)>,
    children_query: &Query<&Children>,
    mesh_query: &Query<(&Mesh3d, &GlobalTransform)>,
    meshes: &Assets<Mesh>,
) -> Option<Vec3> {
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
    Some(Vec3::new(
        (min.x + max.x) * 0.5,
        max.y + super::dragon::attack::DRAGON_FEET_OFFSET,
        (min.z + max.z) * 0.5,
    ))
}

pub(super) fn spawn_dragon_after_elevator_arrival(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    meshes: Res<Assets<Mesh>>,
    time: Res<Time>,
    elevator: Res<super::elevator::ElevatorState>,
    mut encounter: ResMut<DragonEncounterSpawn>,
    named_query: Query<(Entity, &Name)>,
    children_query: Query<&Children>,
    mesh_query: Query<(&Mesh3d, &GlobalTransform)>,
    // サウンド系リソースはサウンドプラグインなしのテストでも
    // 動くよう Option で受け取る。
    sound_assets: Option<Res<super::sound::SoundAssets>>,
    sound_settings: Option<Res<super::sound::SoundSettings>>,
    audio: Option<Res<bevy_kira_audio::Audio>>,
) {
    if encounter.spawned || elevator.phase != Some(super::elevator::ElevatorPhase::Arrived) {
        return;
    }

    let arena_position = arena_spawn_origin(&named_query, &children_query, &mesh_query, &meshes);

    let position = arena_position.or_else(|| {
        // マップ未読込などでアリーナが見つからない場合は少し待ち、
        // それでも駄目なら従来のエレベータ地点へフォールバックする。
        encounter.wait_elapsed += time.delta_secs();
        if encounter.wait_elapsed < encounter.fallback_delay {
            return None;
        }
        elevator
            .destination
            .map(|destination| destination + DRAGON_SPAWN_OFFSET_FROM_ELEVATOR)
    });

    let Some(position) = position else {
        return;
    };

    spawn_dragon(&mut commands, &asset_server, position);
    encounter.spawned = true;
    info!("[Dragon] Spawned at {position:?}");

    // ドラゴン出現の咆哮（サウンド資産が揃っているときだけ鳴らす）。
    if let (Some(assets), Some(settings), Some(audio)) = (
        sound_assets.as_ref(),
        sound_settings.as_ref(),
        audio.as_ref(),
    ) {
        super::sound::play_dragon_roar(assets, settings, audio);
    }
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
) {
    pause_menu.open = false;
    dragon_encounter.spawned = false;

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
        let _dragon_entity = commands
            .spawn((
                GameplayEntity,
                Dragon,
                WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(DRAGON_GLTF))),
                Transform::from_translation(SELFTEST_DRAGON_POSITION).with_scale(Vec3::splat(0.5)),
                GlobalTransform::default(), // 攻撃判定ゾーンのチェック用ワールド座標
                RigidBody::Static,
                dragon_collision_shape(),
                super::character::Character::new(
                    1000,
                    1000,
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
                super::dragon::DragonBehavior::default(),
                super::dragon::DragonActCues::default(),
                super::dragon::PlaceholderAnimator::default(),
                super::dragon::DragonAmbience::default(),
            ))
            .id();
        dragon_encounter.spawned = true;
    }

    // 空: assets/3d/sky/skybox.glb があればGLBシーンをそのまま使い、
    // なければEXRパノラマを内側から見える球体に貼る。
    if skybox_uses_glb() {
        commands.spawn((
            GameplayEntity,
            SkyDome,
            WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(SKY_GLB))),
            Transform::IDENTITY,
        ));
    } else {
        let sky_texture: Handle<Image> = asset_server.load(SKY_PMREM_EXR);
        commands.spawn((
            GameplayEntity,
            SkyDome,
            Mesh3d(meshes.add(Sphere::new(800.0).mesh().uv(64, 32))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color_texture: Some(sky_texture),
                unlit: true,
                cull_mode: Some(Face::Front),
                ..default()
            })),
            Transform::from_rotation(Quat::from_euler(
                EulerRot::XYZ,
                SKY_DOME_ROTATION.x,
                SKY_DOME_ROTATION.y,
                SKY_DOME_ROTATION.z,
            )),
        ));
    }

    // ライト
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.6, 0.7, 1.0),
        brightness: settings.graphics_quality.ambient_brightness(),
        ..default()
    });
    commands.insert_resource(ClearColor(Color::srgb(0.5, 0.7, 1.0)));

    commands.spawn((
        GameplayEntity,
        DirectionalLight {
            illuminance: 10000.0,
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
    let player_graph_handle = AnimationGraphHandle(graphs.add(player_graph));
    commands.insert_resource(PlayerAnimations {
        graph: player_graph_handle.clone(),
        idle_node: player_idle_node,
        walk_node: player_walk_node,
        sprint_node: player_sprint_node,
        sprint_left_node: player_sprint_left_node,
        jog_diagonal_node: player_jog_diagonal_node,
        side_step_node: player_side_step_node,
        jump_node: player_jump_node,
        roll_node: player_roll_node,
        guard_node: player_guard_node,
        cast_node: player_cast_node,
    });

    info!(
        "[Scene] Player animations loaded: idle = {:?}, walk = {:?}, sprint = {:?}",
        player_idle_node, player_walk_node, player_sprint_node
    );

    // ドラゴンのアニメーションクリップ（assets/3d/dragon/animations/*.glb）。
    // 未配置のクリップはスキップされ、プレースホルダ表示のままになる。
    let dragon_animations =
        super::dragon::build_dragon_animations(&mut *graphs, &asset_server);
    commands.insert_resource(dragon_animations);
    // ---------------------------------------------------------------------------
    // プレイヤーのスポーン（ソロ）
    // ---------------------------------------------------------------------------

    let player_spawn_position = Vec3::new(0.0, -7.98, 5.0);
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
                100,
                100,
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
    fn setup_game_spawns_dragon_after_elevator_arrival() {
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
            .insert_resource(crate::menu::settings::GameSettings::default())
            .add_systems(Startup, setup_game)
            .add_systems(Update, spawn_dragon_after_elevator_arrival);

        app.world_mut().run_schedule(Startup);

        let world = app.world_mut();
        let mut players = world.query_filtered::<Entity, With<Player>>();
        let player_entities = players.iter(world).collect::<Vec<_>>();
        assert_eq!(player_entities.len(), 1);
        let player_transform = world.get::<Transform>(player_entities[0]).unwrap();
        assert_eq!(player_transform.translation, Vec3::new(0.0, -7.98, 5.0));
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
        world
            .resource_mut::<DragonEncounterSpawn>()
            .fallback_delay = 0.0;
        app.update();

        let world = app.world_mut();
        let mut dragons = world.query_filtered::<Entity, With<Dragon>>();
        let dragon_entities = dragons.iter(world).collect::<Vec<_>>();
        assert_eq!(dragon_entities.len(), 1);
        let dragon_transform = world.get::<Transform>(dragon_entities[0]).unwrap();
        assert_eq!(dragon_transform.translation, Vec3::new(31.0, 22.0, -101.0));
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
            .insert_resource(crate::menu::settings::GameSettings::default())
            .add_systems(Startup, setup_game)
            .add_systems(Update, spawn_dragon_after_elevator_arrival);

        app.world_mut().run_schedule(Startup);

        // stone_arena31 の代わりに 10x2x10 の直方体メッシュを置く。
        // bounds = x[45,55] y[19,21] z[-85,-75] → スポーンは (50, 30.5, -80)。
        {
            let world = app.world_mut();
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
        assert_eq!(
            dragon_transform.translation,
            Vec3::new(50.0, 30.5, -80.0)
        );
    }
}
