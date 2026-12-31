use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;

use crate::gameplay::character::Character;
use crate::gameplay::combat::CombatState;
use crate::gameplay::constants::SWORD_BACK_SHEATH;
use crate::gameplay::{GameplayEntity, PauseMenuState, Player, SWORD_GLB};
use crate::menu::settings::GameSettings;
use std::collections::HashSet;

use super::attack::SwordAttack;

const RIGHT_HAND_BONE_NAME: &str = "Hand_R";
/// 背中への収納先となるボーン名。Chest は肩・首の親で、
/// 胴体の上下動に追従しつつ剣を背中へ固定できる。
const BACK_SOCKET_BONE_NAME: &str = "Chest";

// 剣の柄はGLBのZ -0.66〜+1.71（刃は負のZへ伸びる）の範囲にあり、
// 幾何中心は約0.5。モデルの中点ではなく、この柄の中心を手のひらの中心に合わせる。
const SWORD_GRIP_MODEL_POSITION: Vec3 = Vec3::new(0.0, 0.0, 0.55);
const SWORD_MODEL_SCALE: f32 = 0.28;

// ハンドボーン（Hand_R）のローカル軸はキャラクターの前後と一致しないため、
// モデル空間で回転させて刃がキャラクターの前下方を向くように補正する。
// 値は panime.glb の骨格に対し idle/walk/guard/cast/jump の各クリップを
// サンプリングし、「刃先が進行方向(-Z)の前下側」を平均的に満たすよう
// 数値的に求めたもの（tmp_anim/grid_sword.py, refine_sword.py で検証）。
// この回転がないと刃がキャラクターの後方（+Z）を向き、
// 尻に刺さっているように見える。
pub(crate) fn sword_model_rotation() -> Quat {
    Quat::from_xyzw(0.156, 0.820, -0.501, 0.229)
}

#[derive(Component)]
pub struct HeldSword {
    pub player: Entity,
}

#[derive(Component)]
pub struct SwordGripSocket;

#[derive(Resource, Default)]
pub struct WeaponAttachmentDiagnostics {
    missing_or_ambiguous_players: HashSet<Entity>,
}

fn sword_model_transform() -> Transform {
    let scale = Vec3::splat(SWORD_MODEL_SCALE);
    let rotation = sword_model_rotation();
    Transform {
        translation: -(rotation * (SWORD_GRIP_MODEL_POSITION * scale)),
        rotation,
        scale,
    }
}

// ============================================================================
// 背中への剣の収納（draw / sheath）
// ============================================================================
//
// 非戦闘時は剣のピボット（HeldSword）を Chest ボーンの子に付け替え、
// 下記のローカル姿勢で背中へ斜めに装着する。攻撃・詠唱・パリィ
// ウィンドウ中は Hand_R へ戻して抜刀状態にする。
//
// SWORD_SHEATH_LOCAL_* は panime.glb のバインドポーズから
// tmp_anim/sheath/calc2.py で算出した「Chest ボーンローカルでの
// 剣ピボット姿勢」。剣の刃が左肩方向へ抜ける斜め装着になる。
// 体格やアニメの印象で微調整が必要な場合はこの2定数を弄る。

/// Chest ボーンの子としての剣ピボット位置（メートル）。
const SWORD_SHEATH_LOCAL_POSITION: Vec3 = Vec3::new(-0.10, -0.1297, -0.2020);
/// Chest ボーンの子としての剣ピボット回転。
const SWORD_SHEATH_LOCAL_ROTATION: Quat = Quat::from_xyzw(0.1858, 0.9230, 0.1756, -0.2875);

/// Chest ボーンローカルでの収納姿勢（スケールは常に等倍）。
fn sword_sheath_local_transform() -> Transform {
    Transform {
        translation: SWORD_SHEATH_LOCAL_POSITION,
        rotation: SWORD_SHEATH_LOCAL_ROTATION,
        scale: Vec3::ONE,
    }
}

/// 抜刀・収納トランジションの所要時間（秒）。
/// 短すぎると瞬間移動に見え、長すぎると攻撃開始に間に合わない。
const SWORD_SHEATH_BLEND_SECONDS: f32 = 0.22;
/// トランジション中に剣を身体から外へ持ち上げる弧の高さ（メートル）。
const SWORD_SHEATH_ARC_HEIGHT: f32 = 0.15;

/// 剣の装備状態。Drawn=手に持つ、Sheathed=背中に収納、
/// Drawing/Sheathing=ワールド空間で補間中のトランジション。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwordSheathState {
    Drawn,
    Sheathed,
    Drawing,
    Sheathing,
}

impl SwordSheathState {
    /// この状態が向かっている最終状態（トランジション中も含む）。
    pub fn target(self) -> Self {
        match self {
            Self::Drawing => Self::Drawn,
            Self::Sheathing => Self::Sheathed,
            state => state,
        }
    }

    /// 背中側の状態か。移動時ガードブレンドの抑制判定に使う。
    pub fn is_on_back(self) -> bool {
        matches!(self, Self::Sheathed | Self::Sheathing)
    }
}

/// 剣ピボット（HeldSword と同じエンティティ）に付く収納状態。
#[derive(Component)]
pub struct SwordSheath {
    pub state: SwordSheathState,
    /// トランジション開始からの経過時間。
    pub elapsed: f32,
    /// トランジション開始時のワールド姿勢（剣ピボット原点）。
    pub start_translation: Vec3,
    pub start_rotation: Quat,
    /// 抜刀時の取り付け先（Hand_R ボーン）。
    pub hand_socket: Entity,
    /// 収納時の取り付け先（Chest ボーン）。GLTF の非同期ロードで
    /// 未解決の間は None で、その間は常に抜刀状態になる。
    pub back_socket: Option<Entity>,
}

pub(super) fn find_named_descendants(
    roots: &[Entity],
    wanted_name: &str,
    mut children_of: impl FnMut(Entity) -> Vec<Entity>,
    mut has_name: impl FnMut(Entity, &str) -> bool,
) -> Vec<Entity> {
    let mut stack = roots.to_vec();
    let mut matches = Vec::new();

    while let Some(entity) = stack.pop() {
        if has_name(entity, wanted_name) {
            matches.push(entity);
        }

        stack.extend(children_of(entity));
    }

    matches
}

pub fn attach_sword_to_right_hand(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    players: Query<(Entity, &Children), With<Player>>,
    children_query: Query<&Children>,
    name_query: Query<&Name>,
    sockets: Query<(), With<SwordGripSocket>>,
    mut diagnostics: ResMut<WeaponAttachmentDiagnostics>,
) {
    for (player, player_children) in &players {
        let hands = find_named_descendants(
            &player_children.iter().collect::<Vec<_>>(),
            RIGHT_HAND_BONE_NAME,
            |entity| {
                children_query
                    .get(entity)
                    .map(|children| children.iter().collect())
                    .unwrap_or_default()
            },
            |entity, wanted| {
                name_query
                    .get(entity)
                    .is_ok_and(|name| name.as_str() == wanted)
            },
        );

        let [hand] = hands.as_slice() else {
            let armature_loaded = find_named_descendants(
                &player_children.iter().collect::<Vec<_>>(),
                "Armature",
                |entity| {
                    children_query
                        .get(entity)
                        .map(|children| children.iter().collect())
                        .unwrap_or_default()
                },
                |entity, wanted| {
                    name_query
                        .get(entity)
                        .is_ok_and(|name| name.as_str() == wanted)
                },
            )
            .len()
                > 0;
            if armature_loaded && diagnostics.missing_or_ambiguous_players.insert(player) {
                warn!(
                    "[Weapon] Player {player} has {} {RIGHT_HAND_BONE_NAME} bones after armature load; sword attachment skipped",
                    hands.len()
                );
            }
            continue;
        };

        diagnostics.missing_or_ambiguous_players.remove(&player);
        if sockets.get(*hand).is_ok() {
            continue;
        }

        // 背中収納用の Chest ボーンも同時に解決する。
        // 見つからない場合は back_socket=None のまま抜刀状態で運用する。
        let chests = find_named_descendants(
            &player_children.iter().collect::<Vec<_>>(),
            BACK_SOCKET_BONE_NAME,
            |entity| {
                children_query
                    .get(entity)
                    .map(|children| children.iter().collect())
                    .unwrap_or_default()
            },
            |entity, wanted| {
                name_query
                    .get(entity)
                    .is_ok_and(|name| name.as_str() == wanted)
            },
        );
        let back_socket = match chests.as_slice() {
            [chest] => Some(*chest),
            _ => None,
        };

        // スポーン直後は非戦闘なので、背中ソケットが解決できていれば
        // 最初から収納状態で Chest の子として出す（手から背中へ
        // 飛んでいく初期トランジションを見せない）。
        let sheathed_at_spawn = SWORD_BACK_SHEATH && back_socket.is_some();
        let (socket, initial_state, initial_transform) = if sheathed_at_spawn {
            (
                back_socket.expect("checked above"),
                SwordSheathState::Sheathed,
                sword_sheath_local_transform(),
            )
        } else {
            (*hand, SwordSheathState::Drawn, Transform::IDENTITY)
        };

        let pivot = commands
            .spawn((
                GameplayEntity,
                HeldSword { player },
                SwordSheath {
                    state: initial_state,
                    elapsed: 0.0,
                    start_translation: Vec3::ZERO,
                    start_rotation: Quat::IDENTITY,
                    hand_socket: *hand,
                    back_socket,
                },
                initial_transform,
                GlobalTransform::default(),
                // 剣 GLB 子の InheritedVisibility が親を辿れるようにする。
                Visibility::Inherited,
                ChildOf(socket),
            ))
            .id();
        commands.entity(*hand).insert(SwordGripSocket);
        commands.entity(pivot).with_child((
            GameplayEntity,
            WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(SWORD_GLB))),
            sword_model_transform(),
            GlobalTransform::default(),
        ));
        info!("[Weapon] Attached sword to player's {RIGHT_HAND_BONE_NAME} bone");
    }
}

/// 剣の収納状態を更新する。
///
/// PostUpdate の `TransformSystems::Propagate` 直前に実行し、
/// トランジション中はワールド空間で姿勢を補間してから新しい親の
/// ローカル座標へ変換して書き込む。親の付け替え（ChildOf）は
/// コマンド経由で行うため、同一フレーム内の伝播に間に合う。
///
/// 優先順位: SwordAttack > CombatState::Attacking/CastingSkillA/B >
/// パリィウィンドウ > 移動。移動だけでは抜刀しない
/// （移動中も背中に収納したまま）。
pub fn update_sword_sheath(
    mut commands: Commands,
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    settings: Res<GameSettings>,
    mut swords: Query<
        (
            Entity,
            &HeldSword,
            &mut SwordSheath,
            &mut Transform,
            &GlobalTransform,
            Has<SwordAttack>,
        ),
        (Without<Player>, Without<super::attack::HomingSword>),
    >,
    players: Query<(&Character, &Children), With<Player>>,
    children_query: Query<&Children>,
    name_query: Query<&Name>,
    bone_transforms: Query<&GlobalTransform>,
) {
    if pause_menu.open || !SWORD_BACK_SHEATH {
        return;
    }

    for (entity, held, mut sheath, mut transform, global, has_attack) in &mut swords {
        let Ok((character, player_children)) = players.get(held.player) else {
            continue;
        };

        // Chest ボーンはアーマチュアのロード順によっては attach 時点で
        // 未解決のことがあるため、ここで遅延解決する。
        if sheath.back_socket.is_none() {
            let chests = find_named_descendants(
                &player_children.iter().collect::<Vec<_>>(),
                BACK_SOCKET_BONE_NAME,
                |e| {
                    children_query
                        .get(e)
                        .map(|children| children.iter().collect())
                        .unwrap_or_default()
                },
                |e, wanted| name_query.get(e).is_ok_and(|name| name.as_str() == wanted),
            );
            if let [chest] = chests.as_slice() {
                sheath.back_socket = Some(*chest);
            }
        }

        // 抜刀すべき状態か。攻撃系の状態を最優先し、
        // 移動入力だけでは抜刀しない。
        let combat_drawn = matches!(
            character.combat_state,
            CombatState::Attacking | CombatState::CastingSkillA | CombatState::CastingSkillB
        ) || character.parry_window > 0.0;
        let drawn = !settings.sword_back_sheath
            || has_attack
            || combat_drawn
            || sheath.back_socket.is_none();
        let target = if drawn {
            SwordSheathState::Drawn
        } else {
            SwordSheathState::Sheathed
        };

        // 攻撃中（SwordAttack あり）は補間を待たず即座に手へ戻す。
        // 0.22秒のブレンドを待つと攻撃開始直後のヒットゾーンが
        // 背中〜手の途中を指してしまうため。
        if has_attack && sheath.state != SwordSheathState::Drawn {
            sheath.state = SwordSheathState::Drawn;
            sheath.elapsed = 0.0;
            commands.entity(entity).insert(ChildOf(sheath.hand_socket));
            // ローカル姿勢を手元のキャリブレーション値へ戻す。
            // 回転は update_sword_attacks が毎フレーム上書きするので
            // ここでは translation/scale も含めて IDENTITY に揃える。
            *transform = Transform::IDENTITY;
            continue;
        }

        if sheath.state.target() != target {
            // トランジション開始: 現在のワールド姿勢を記録し、
            // 目的の親へ付け替える。ローカル Transform はこれからの
            // ブレンド計算で毎フレーム上書きする。
            sheath.elapsed = 0.0;
            sheath.start_translation = global.translation();
            sheath.start_rotation = global.rotation();
            sheath.state = if target == SwordSheathState::Drawn {
                SwordSheathState::Drawing
            } else {
                SwordSheathState::Sheathing
            };
            let parent = match target {
                SwordSheathState::Drawn => sheath.hand_socket,
                _ => sheath
                    .back_socket
                    .expect("drawn==false implies back_socket"),
            };
            commands.entity(entity).insert(ChildOf(parent));
        }

        match sheath.state {
            SwordSheathState::Drawn => {
                // 抜刀中は Transform を一切書かない。
                // update_sword_attacks が攻撃中に刃方向の回転を書き込むため、
                // ここで上書きするとアニメ連携が壊れる。
            }
            SwordSheathState::Sheathed => {
                // 収納中は Chest ボーンローカルの固定姿勢を維持する。
                // Chest がアニメーションで動けば剣も追従する。
                *transform = sword_sheath_local_transform();
            }
            SwordSheathState::Drawing | SwordSheathState::Sheathing => {
                sheath.elapsed += time.delta_secs();
                let raw = (sheath.elapsed / SWORD_SHEATH_BLEND_SECONDS).clamp(0.0, 1.0);
                // smoothstep で緩急を付け、瞬間移動に見えないようにする。
                let t = raw * raw * (3.0 - 2.0 * raw);

                // 目的のワールド姿勢。Drawing は手の骨、
                // Sheathing は Chest 骨×収納ローカル姿勢。
                let end_world = if sheath.state == SwordSheathState::Drawing {
                    bone_transforms.get(sheath.hand_socket).ok().map(|gt| {
                        let t = gt.compute_transform();
                        Transform {
                            translation: t.translation,
                            rotation: t.rotation,
                            scale: t.scale,
                        }
                    })
                } else {
                    sheath.back_socket.and_then(|back| {
                        bone_transforms
                            .get(back)
                            .ok()
                            .map(|gt| gt.compute_transform() * sword_sheath_local_transform())
                    })
                };
                let Some(end_world) = end_world else {
                    continue;
                };
                let parent_gt = match sheath.state {
                    SwordSheathState::Drawing => bone_transforms.get(sheath.hand_socket).ok(),
                    _ => sheath
                        .back_socket
                        .and_then(|back| bone_transforms.get(back).ok()),
                };
                let Some(parent_gt) = parent_gt else {
                    continue;
                };

                let start_translation = sheath.start_translation;
                let start_rotation = sheath.start_rotation;
                let mut world_translation = start_translation.lerp(end_world.translation, t);
                // 身体を避けるため、トランジション中盤で外側へ弧を描く。
                world_translation.y += (t * (1.0 - t) * 4.0) * SWORD_SHEATH_ARC_HEIGHT;
                let world_rotation = start_rotation.slerp(end_world.rotation, t);

                // 新しい親のワールド変換の逆行列でローカルへ変換する
                // （Transform::inverse は無いので TRS を手動で逆算する）。
                let parent_world = parent_gt.compute_transform();
                let inv_parent_rotation = parent_world.rotation.inverse();
                *transform = Transform {
                    translation: inv_parent_rotation
                        * ((world_translation - parent_world.translation) / parent_world.scale),
                    rotation: inv_parent_rotation * world_rotation,
                    scale: end_world.scale / parent_world.scale,
                };

                if raw >= 1.0 {
                    sheath.state = match sheath.state {
                        SwordSheathState::Drawing => SwordSheathState::Drawn,
                        _ => SwordSheathState::Sheathed,
                    };
                    // 収束時に誤差を残さないよう最終姿勢へスナップする。
                    *transform = match sheath.state {
                        SwordSheathState::Drawn => Transform::IDENTITY,
                        _ => sword_sheath_local_transform(),
                    };
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gameplay::player::attack::SWORD_BLADE_SWING_ANGLE;
    use std::collections::HashMap;

    const SWORD_BLADE_TIP_MODEL_POSITION: Vec3 = Vec3::new(0.0, 0.0, -0.66);

    #[test]
    fn finds_only_the_exact_right_hand_bone_in_nested_armature() {
        let mut world = World::new();
        let visual_root = world.spawn(Name::new("Armature")).id();
        let lower_arm = world
            .spawn((Name::new("LowerArm_R"), ChildOf(visual_root)))
            .id();
        let right_hand = world
            .spawn((Name::new(RIGHT_HAND_BONE_NAME), ChildOf(lower_arm)))
            .id();
        world.spawn((Name::new("Hand_L"), ChildOf(visual_root)));
        let names = HashMap::from([
            (
                visual_root,
                world.get::<Name>(visual_root).unwrap().as_str().to_owned(),
            ),
            (
                lower_arm,
                world.get::<Name>(lower_arm).unwrap().as_str().to_owned(),
            ),
            (
                right_hand,
                world.get::<Name>(right_hand).unwrap().as_str().to_owned(),
            ),
        ]);
        let parents = HashMap::from([
            (
                visual_root,
                world.get::<Children>(visual_root).unwrap().iter().collect(),
            ),
            (
                lower_arm,
                world.get::<Children>(lower_arm).unwrap().iter().collect(),
            ),
        ]);

        let found = find_named_descendants(
            &[visual_root],
            RIGHT_HAND_BONE_NAME,
            |entity| parents.get(&entity).cloned().unwrap_or_default(),
            |entity, wanted| names.get(&entity).is_some_and(|name| name == wanted),
        );

        assert_eq!(found, vec![right_hand]);
    }

    #[test]
    fn calibrated_grip_point_lands_at_the_hand_pivot() {
        let transform = sword_model_transform();
        let grip_position = transform.transform_point(SWORD_GRIP_MODEL_POSITION);
        let blade_tip = transform.transform_point(SWORD_BLADE_TIP_MODEL_POSITION);

        assert!(grip_position.length() < 1e-5, "grip at {grip_position:?}");
        assert!((transform.scale.x - SWORD_MODEL_SCALE).abs() < f32::EPSILON);
        assert!(
            blade_tip.length() > 0.3,
            "blade tip should be more than 0.3m from the hand pivot: {blade_tip:?}"
        );
        let start = Quat::from_rotation_z(-SWORD_BLADE_SWING_ANGLE) * blade_tip;
        let end = Quat::from_rotation_z(SWORD_BLADE_SWING_ANGLE) * blade_tip;
        assert!(
            start.distance(end) > 0.4,
            "blade tip should travel visibly while staying at the hand pivot"
        );
    }

    #[test]
    fn sword_rotation_is_calibrated_for_the_hand_bone_axes() {
        // 回帰防止: IDENTITY に戻すと刃がキャラクター後方を向く。
        // 値の算出根拠は sword_model_rotation のコメントを参照。
        let rotation = sword_model_rotation();
        let expected = Quat::from_xyzw(0.156, 0.820, -0.501, 0.229);
        assert!(rotation.abs_diff_eq(expected, 1e-3));
    }

    // ------------------------------------------------------------------
    // update_sword_sheath のECSテスト
    // ------------------------------------------------------------------

    use crate::gameplay::character::Character;
    use crate::gameplay::character::damage::Team;
    use crate::gameplay::{PauseMenuState, Player};
    use crate::menu::settings::GameSettings;

    /// プレイヤー＋Hand_R/Chest ボーン＋剣ピボットの最小ワールドを組み立てる。
    /// 戻り値は (player, hand, chest, sword)。
    fn sheath_test_world(
        app: &mut App,
        initial_state: SwordSheathState,
        combat_state: CombatState,
        sword_back_sheath: bool,
    ) -> (Entity, Entity, Entity, Entity) {
        app.init_resource::<Time<()>>()
            .insert_resource(PauseMenuState::default())
            .insert_resource(GameSettings {
                sword_back_sheath,
                ..GameSettings::default()
            })
            .add_systems(Update, update_sword_sheath);

        let player = app
            .world_mut()
            .spawn((
                Player,
                Character::new(100, 100, 0, 0, 0, Vec3::ONE, Team::Player),
                Transform::IDENTITY,
                GlobalTransform::IDENTITY,
            ))
            .id();
        app.world_mut()
            .get_mut::<Character>(player)
            .unwrap()
            .combat_state = combat_state;
        let hand = app
            .world_mut()
            .spawn((
                Name::new(RIGHT_HAND_BONE_NAME),
                GlobalTransform::from_xyz(0.3, 1.0, 0.2),
                ChildOf(player),
            ))
            .id();
        let chest = app
            .world_mut()
            .spawn((
                Name::new(BACK_SOCKET_BONE_NAME),
                GlobalTransform::from_xyz(0.0, 1.2, -0.1),
                ChildOf(player),
            ))
            .id();
        let (parent, transform) = match initial_state {
            SwordSheathState::Sheathed => (chest, sword_sheath_local_transform()),
            _ => (hand, Transform::IDENTITY),
        };
        let sword = app
            .world_mut()
            .spawn((
                HeldSword { player },
                SwordSheath {
                    state: initial_state,
                    elapsed: 0.0,
                    start_translation: Vec3::ZERO,
                    start_rotation: Quat::IDENTITY,
                    hand_socket: hand,
                    back_socket: Some(chest),
                },
                transform,
                GlobalTransform::default(),
                Visibility::Inherited,
                ChildOf(parent),
            ))
            .id();
        (player, hand, chest, sword)
    }

    fn advance(app: &mut App, seconds: f32) {
        app.world_mut()
            .resource_mut::<Time<()>>()
            .advance_by(std::time::Duration::from_secs_f32(seconds));
        app.update();
    }

    #[test]
    fn idle_player_sheathes_sword_onto_the_back() {
        let mut app = App::new();
        let (_, hand, chest, sword) =
            sheath_test_world(&mut app, SwordSheathState::Drawn, CombatState::Idle, true);

        // 収納トランジション（0.22秒）より十分長く進める。
        advance(&mut app, 0.05);
        advance(&mut app, 0.4);

        let sheath = app.world().get::<SwordSheath>(sword).unwrap();
        assert_eq!(sheath.state, SwordSheathState::Sheathed);
        assert_eq!(app.world().get::<ChildOf>(sword).unwrap().parent(), chest);
        let transform = app.world().get::<Transform>(sword).unwrap();
        assert!(
            transform
                .translation
                .abs_diff_eq(SWORD_SHEATH_LOCAL_POSITION, 1e-4),
            "sheath local position: {:?}",
            transform.translation
        );
        assert!(
            transform
                .rotation
                .abs_diff_eq(SWORD_SHEATH_LOCAL_ROTATION, 1e-3),
            "sheath local rotation: {:?}",
            transform.rotation
        );
        // 手元には残っていない。
        assert_ne!(app.world().get::<ChildOf>(sword).unwrap().parent(), hand);
    }

    #[test]
    fn attacking_keeps_sword_drawn_on_the_hand() {
        let mut app = App::new();
        let (_, hand, _, sword) = sheath_test_world(
            &mut app,
            SwordSheathState::Sheathed,
            CombatState::Attacking,
            true,
        );

        advance(&mut app, 0.05);
        advance(&mut app, 0.4);

        let sheath = app.world().get::<SwordSheath>(sword).unwrap();
        assert_eq!(sheath.state, SwordSheathState::Drawn);
        assert_eq!(app.world().get::<ChildOf>(sword).unwrap().parent(), hand);
        let transform = app.world().get::<Transform>(sword).unwrap();
        assert_eq!(transform.translation, Vec3::ZERO);
        assert_eq!(transform.rotation, Quat::IDENTITY);
    }

    #[test]
    fn combat_state_wins_over_movement_sheath() {
        // 攻撃が終わって Idle に戻ると再び背中へ収まる。
        let mut app = App::new();
        let (player, _, _, sword) = sheath_test_world(
            &mut app,
            SwordSheathState::Drawn,
            CombatState::Attacking,
            true,
        );
        advance(&mut app, 0.4);
        assert_eq!(
            app.world().get::<SwordSheath>(sword).unwrap().state,
            SwordSheathState::Drawn
        );

        app.world_mut()
            .get_mut::<Character>(player)
            .unwrap()
            .combat_state = CombatState::Idle;
        advance(&mut app, 0.4);

        assert_eq!(
            app.world().get::<SwordSheath>(sword).unwrap().state,
            SwordSheathState::Sheathed
        );
    }

    #[test]
    fn disabled_setting_keeps_legacy_drawn_behavior() {
        let mut app = App::new();
        let (_, hand, _, sword) =
            sheath_test_world(&mut app, SwordSheathState::Drawn, CombatState::Idle, false);

        advance(&mut app, 0.05);
        advance(&mut app, 0.4);

        let sheath = app.world().get::<SwordSheath>(sword).unwrap();
        assert_eq!(sheath.state, SwordSheathState::Drawn);
        assert_eq!(app.world().get::<ChildOf>(sword).unwrap().parent(), hand);
        // Transform は一切書き換えられない（従来挙動）。
        let transform = app.world().get::<Transform>(sword).unwrap();
        assert_eq!(transform, &Transform::IDENTITY);
    }
}
