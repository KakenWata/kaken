//! ドラゴンのリグアニメーション再生（RiggedAnimator）。
//!
//! [C1] の Behavior / Presentation 分離どおり、`DragonBehaviorState` を
//! 見てクリップを切り替えるだけで、攻撃の実体生成（attack.rs）には
//! 一切関与しない。クリップが1つも無い間は何もせず、
//! `PlaceholderAnimator` の発光・脈動だけが表示される。
//!
//! クリップの規約: `assets/3d/dragon/animations/<name>.glb` に
//! リグ共有のアニメーションGLBを置く。ファイルが存在するものだけ
//! グラフに追加されるため、揃っていない段階でも動く。
//!
//! 注意: Bevy の glTF ローダは「そのGLB自身がアニメーションを持つ」
//! 場合にのみ `AnimationTargetId` / `AnimatedBy` / `AnimationPlayer`
//! をノードへ付与する。dragon.glb にアニメーションが1本も無いと
//! クリップを再生する先が存在しないため、アニメーション書き出し時は
//! dragon.glb 側にも最低1本のアニメーションを含めること
//! （プレイヤーの panime.glb と同じ前提）。

use super::{DragonAct, DragonBehavior, DragonBehaviorState};
use crate::gameplay::{DRAGON_ANIMATIONS_DIR, Dragon, PauseMenuState};
use bevy::animation::graph::{AnimationGraph, AnimationGraphHandle, AnimationNodeIndex};
use bevy::animation::{AnimationPlayer, RepeatAnimation};
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use std::collections::HashMap;
use std::time::Duration;

/// クリップ名 → グラフノード。ファイル未配置のクリップは `None`。
#[derive(Resource)]
pub struct DragonAnimations {
    pub graph: AnimationGraphHandle,
    pub idle: Option<AnimationNodeIndex>,
    pub telegraph: Option<AnimationNodeIndex>,
    /// アクション別のテレグラフ（プロシージャル経路のみ。
    /// 実GLB規約には無いので `None` のまま `telegraph` へフォールバック）。
    pub telegraph_breath: Option<AnimationNodeIndex>,
    pub telegraph_charge: Option<AnimationNodeIndex>,
    pub telegraph_bite: Option<AnimationNodeIndex>,
    pub telegraph_swoop: Option<AnimationNodeIndex>,
    pub telegraph_tail: Option<AnimationNodeIndex>,
    pub breath: Option<AnimationNodeIndex>,
    pub charge: Option<AnimationNodeIndex>,
    pub tail_sweep: Option<AnimationNodeIndex>,
    /// アクション別の攻撃バリエーション（プロシージャル経路のみ）。
    pub bite: Option<AnimationNodeIndex>,
    pub swoop: Option<AnimationNodeIndex>,
    pub recover: Option<AnimationNodeIndex>,
    pub stagger: Option<AnimationNodeIndex>,
    /// このグラフが procedural_animation によるコード生成クリップか。
    /// 実GLB由来の場合は false。プロシージャル構築システムが
    /// 「実クリップ優先・2体目以降のドラゴンにもリグを張る」判定に使う。
    pub procedural: bool,
}

impl DragonAnimations {
    /// 1本でもクリップがあれば true。
    pub fn has_any(&self) -> bool {
        self.idle.is_some()
            || self.telegraph.is_some()
            || self.telegraph_breath.is_some()
            || self.telegraph_charge.is_some()
            || self.telegraph_bite.is_some()
            || self.telegraph_swoop.is_some()
            || self.telegraph_tail.is_some()
            || self.breath.is_some()
            || self.charge.is_some()
            || self.tail_sweep.is_some()
            || self.bite.is_some()
            || self.swoop.is_some()
            || self.recover.is_some()
            || self.stagger.is_some()
    }
}

/// 期待するクリップ名（`assets/3d/dragon/animations/<name>.glb`）。
/// procedural_animation の仮クリップもこの順序に合わせる。
pub(crate) const DRAGON_CLIP_NAMES: [&str; 7] = [
    "idle",
    "telegraph",
    "breath",
    "charge",
    "tail_sweep",
    "recover",
    "stagger",
];

/// `DragonBehaviorState` に対応するクリップノード。
fn dragon_animation_node(
    state: DragonBehaviorState,
    animations: &DragonAnimations,
) -> Option<AnimationNodeIndex> {
    match state {
        DragonBehaviorState::Idle => animations.idle,
        DragonBehaviorState::Telegraph(act) => match act {
            // アクション別の溜めがあればそちらを使い、無ければ汎用へ。
            DragonAct::Breath => animations.telegraph_breath.or(animations.telegraph),
            DragonAct::Charge => animations.telegraph_charge.or(animations.telegraph),
            DragonAct::Bite => animations.telegraph_bite.or(animations.telegraph),
            DragonAct::Swoop => animations.telegraph_swoop.or(animations.telegraph),
            DragonAct::TailSweep => animations.telegraph_tail.or(animations.telegraph),
            _ => animations.telegraph,
        },
        DragonBehaviorState::Attack(act) => match act {
            DragonAct::Breath => animations.breath,
            DragonAct::Charge => animations.charge,
            DragonAct::Bite => animations.bite.or(animations.charge),
            DragonAct::Swoop => animations.swoop.or(animations.charge),
            DragonAct::TailSweep => animations.tail_sweep,
            // Idle/Telegraph/Stagger/Recover が Attack に来ることは
            // 現状の behavior では無いが、来ても破綻しないようにする。
            _ => animations.telegraph,
        },
        DragonBehaviorState::Recover => animations.recover,
        DragonBehaviorState::Stagger => animations.stagger,
    }
}

/// ループ再生するか。待機・予兆はループ、
/// 単発のブレス・突進・尻尾払い・硬直・怯みは1回再生して末尾ポーズを保持する。
fn dragon_animation_repeats(state: DragonBehaviorState) -> bool {
    matches!(
        state,
        DragonBehaviorState::Idle | DragonBehaviorState::Telegraph(_)
    )
}

/// ドラゴンのアニメーショングラフを構築する。
/// `setup_game` から呼ばれ、存在するクリップだけノードになる。
pub fn build_dragon_animations(
    graphs: &mut Assets<AnimationGraph>,
    asset_server: &AssetServer,
) -> DragonAnimations {
    let mut graph = AnimationGraph::new();
    let mut nodes = Vec::with_capacity(DRAGON_CLIP_NAMES.len());

    for name in DRAGON_CLIP_NAMES {
        let path = format!("{DRAGON_ANIMATIONS_DIR}/{name}.glb");
        // ファイルが無いクリップは読みに行かない（未配置のまま
        // エラーログを出さないため）。埋め込みアセットはコンパイル時に
        // 取り込まれるので、ファイル追加後は再ビルドが必要。
        if !std::path::Path::new("assets").join(&path).is_file() {
            nodes.push(None);
            continue;
        }
        let node = graph.add_clip(
            asset_server.load(GltfAssetLabel::Animation(0).from_asset(path)),
            1.0,
            graph.root,
        );
        nodes.push(Some(node));
    }

    let [
        idle,
        telegraph,
        breath,
        charge,
        tail_sweep,
        recover,
        stagger,
    ] = nodes
        .try_into()
        .unwrap_or_else(|_| unreachable!("DRAGON_CLIP_NAMES と nodes の長さは一致する"));

    info!(
        "[Scene] Dragon animation clips: idle={idle:?} telegraph={telegraph:?} breath={breath:?} charge={charge:?} tail_sweep={tail_sweep:?} recover={recover:?} stagger={stagger:?}",
    );

    DragonAnimations {
        graph: AnimationGraphHandle(graphs.add(graph)),
        idle,
        telegraph,
        telegraph_breath: None,
        telegraph_charge: None,
        telegraph_bite: None,
        telegraph_swoop: None,
        telegraph_tail: None,
        breath,
        charge,
        tail_sweep,
        bite: None,
        swoop: None,
        recover,
        stagger,
        procedural: false,
    }
}

/// `DragonBehaviorState` に応じて AnimationGraph のノードを切り替える。
/// プレイヤーの `player_animation` と同じ方式（[C1]）。
/// クリップ未配置の間は早期リターンし、プレースホルダ表示を維持する。
pub fn dragon_animation(
    mut commands: Commands,
    animations: Res<DragonAnimations>,
    pause_menu: Res<PauseMenuState>,
    mut warned_missing_player: Local<bool>,
    // ドラゴンEntity → AnimationPlayer を持つ子孫Entityのキャッシュ。
    // 子孫ツリー（ボーン100前後）を毎フレーム舐めて Query::get_mut するのを
    // 避けるため、一度見つけたホストを使い回す。GLB未ロードや
    // procedural リグ付与前は空のままなので、空の間は毎フレーム再スキャンする。
    mut anim_hosts: Local<HashMap<Entity, Vec<Entity>>>,
    mut dragon_query: Query<(Entity, &Children, &DragonBehavior), With<Dragon>>,
    children_query: Query<&Children>,
    mut animation_players: Query<(
        Entity,
        &mut AnimationPlayer,
        Option<&mut AnimationTransitions>,
        Option<&AnimationGraphHandle>,
    )>,
) {
    if pause_menu.open || !animations.has_any() {
        return;
    }

    for (dragon_entity, children, behavior) in &mut dragon_query {
        let hosts = anim_hosts.entry(dragon_entity).or_default();
        if hosts.is_empty() {
            let mut descendants = Vec::new();
            super::super::player::animation::collect_descendants(
                children,
                &children_query,
                &mut descendants,
            );
            hosts.extend(
                descendants
                    .into_iter()
                    .filter(|entity| animation_players.contains(*entity)),
            );
        }

        let node = dragon_animation_node(behavior.state, &animations);
        let mut found_player = false;

        for &entity in hosts.iter() {
            let Ok((animation_entity, mut player, transitions, graph)) =
                animation_players.get_mut(entity)
            else {
                continue;
            };
            found_player = true;

            if graph.is_none_or(|graph| graph.0 != animations.graph.0) {
                player.stop_all();
                commands
                    .entity(animation_entity)
                    .insert((animations.graph.clone(), AnimationTransitions::default()));
                continue;
            }

            if transitions.is_none() {
                commands
                    .entity(animation_entity)
                    .insert(AnimationTransitions::default());
                continue;
            }

            let Some(mut transitions) = transitions else {
                continue;
            };
            let Some(node) = node else {
                continue;
            };

            if transitions.get_main_animation() != Some(node) {
                let active_animation =
                    transitions.play(&mut player, node, Duration::from_millis(120));

                if dragon_animation_repeats(behavior.state) {
                    active_animation.repeat();
                } else {
                    active_animation.set_repeat(RepeatAnimation::Never);
                }
            }
        }

        // クリップはあるのに AnimationPlayer がシーン内に無い場合、
        // dragon.glb にアニメーションが1本も含まれていない可能性が高い。
        // （glTF ローダはアニメーションを持つGLBにのみ AnimationPlayer を付ける）
        if !found_player && !*warned_missing_player {
            *warned_missing_player = true;
            warn!(
                "[DragonAnim] {dragon_entity:?}: クリップはあるが AnimationPlayer が見つからない。dragon.glb にアニメーションを1本以上含めて再エクスポートすること"
            );
        }
    }
}
