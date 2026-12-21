//! クエスト進行の管理。
//!
//! 歩行距離・木箱破壊数・ドラゴンへの接近・ドラゴンとの交戦・
//! 紫クリスタル破壊を追跡し、クエストログUI
//! （`menu/hud/quest.rs`）へ状態を提供する。
//! クリスタル破壊だけは破壊と同時にエンティティが消えるため、
//! `dragon/crystal.rs` の破壊処理から直接フラグを立ててもらう。

use std::collections::HashSet;

use bevy::prelude::*;

use super::breakable::BreakableBarrel;
use super::{Character, Dragon, PauseMenuState, Player};

/// 「歩き回る」クエストの目標水平移動距離[ m ]。
pub const QUEST_WALK_GOAL_METERS: f32 = 30.0;
/// 「木箱を壊す」クエストの目標数。
pub const QUEST_BARREL_GOAL: u32 = 6;
/// ドラゴンへ「着いた」とみなす水平距離[ m ]。
pub const QUEST_DRAGON_ARRIVE_DISTANCE: f32 = 20.0;
/// ドラゴンへ「着いた」とみなす鉛直距離[ m ]。
/// 闘技場はエレベーターで約20m上がった別フロアにあるため、
/// 真下を通過しただけで到着扱いにならないよう高さも条件にする。
pub const QUEST_DRAGON_ARRIVE_HEIGHT: f32 = 15.0;
/// クエストのステップ総数（UIの行数と一致させる）。
pub const QUEST_STEP_COUNT: usize = 5;

/// クエストの進行状態。ラン開始時にリセットされる。
#[derive(Resource, Default)]
pub struct QuestState {
    /// 累積した水平移動距離[ m ]。
    pub walk_distance_m: f32,
    /// 破壊した木箱の数。
    pub barrels_broken: u32,
    /// ドラゴンの一定距離まで近づいたか。
    pub reached_dragon: bool,
    /// ドラゴンにダメージを与えた（HPが最大値を下回った）か。
    pub fight_started: bool,
    /// これまでに出現した紫クリスタルの総数。
    /// `dragon/crystal.rs` のウェーブ出現時に加算される。
    pub crystals_spawned: u32,
    /// 破壊した紫クリスタルの数。
    pub crystals_destroyed: u32,
    /// 出現済みのクリスタルを全て壊し切ったか。
    /// 1個壊しただけでは立たず、出現数に達した時点でラッチする
    /// （後のウェーブ追加で未達成へ戻らない）。
    pub crystal_cleared: bool,
    /// 歩行距離計測用の前フレーム位置。
    last_player_position: Option<Vec3>,
    /// 破壊数にカウント済みの木箱エンティティ。
    counted_barrels: HashSet<Entity>,
}

/// クエスト進行を1フレーム分更新する。
/// ポーズ中は凍結する（他のゲームロジックと同じ方式）。
pub fn update_quest_progress(
    pause_menu: Res<PauseMenuState>,
    mut quest: ResMut<QuestState>,
    players: Query<&Transform, With<Player>>,
    dragons: Query<(&Transform, &Character), With<Dragon>>,
    barrels: Query<(Entity, &BreakableBarrel)>,
) {
    if pause_menu.open {
        return;
    }

    let Ok(player_transform) = players.single() else {
        return;
    };
    let player_pos = player_transform.translation;

    // 歩行距離：前フレームからの水平移動量を累積する。
    // テレポート（転落復帰・テスト配置）を距離に数えないよう、
    // 1フレームの移動量が大きすぎる場合は加算しない。
    if let Some(last) = quest.last_player_position {
        let delta = Vec2::new(player_pos.x - last.x, player_pos.z - last.z).length();
        if delta < 5.0 {
            quest.walk_distance_m += delta;
        }
    }
    quest.last_player_position = Some(player_pos);

    // 木箱：broken フラグが立った個体をエンティティごとに1回だけ数える。
    for (entity, barrel) in &barrels {
        if barrel.broken && quest.counted_barrels.insert(entity) {
            quest.barrels_broken += 1;
        }
    }

    // ドラゴン関連：出現後のみ評価する。
    if let Some((dragon_transform, dragon_character)) = dragons.iter().next() {
        let horizontal = Vec2::new(
            player_pos.x - dragon_transform.translation.x,
            player_pos.z - dragon_transform.translation.z,
        )
        .length();
        // 高さも条件に含める：エレベーター下の地上を真下に通過しただけでは
        // 「ドラゴンのもとへ着いた」ことにならない（別フロア対策）。
        let vertical = (player_pos.y - dragon_transform.translation.y).abs();
        if horizontal <= QUEST_DRAGON_ARRIVE_DISTANCE && vertical <= QUEST_DRAGON_ARRIVE_HEIGHT {
            quest.reached_dragon = true;
        }
        if dragon_character.hp < dragon_character.max_hp {
            quest.fight_started = true;
        }
    }
}

/// ラン開始時にクエスト状態をリセットする。
pub fn reset_quest(mut quest: ResMut<QuestState>) {
    reset_quest_state(&mut quest);
}

fn reset_quest_state(quest: &mut QuestState) {
    *quest = QuestState::default();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quest_state_starts_empty_and_resets() {
        let mut quest = QuestState::default();
        quest.walk_distance_m = 12.0;
        quest.barrels_broken = 3;
        quest.reached_dragon = true;
        quest.fight_started = true;
        quest.crystals_spawned = 6;
        quest.crystals_destroyed = 6;
        quest.crystal_cleared = true;
        reset_quest_state(&mut quest);
        assert_eq!(quest.walk_distance_m, 0.0);
        assert_eq!(quest.barrels_broken, 0);
        assert!(!quest.reached_dragon);
        assert!(!quest.fight_started);
        assert_eq!(quest.crystals_spawned, 0);
        assert_eq!(quest.crystals_destroyed, 0);
        assert!(!quest.crystal_cleared);
    }
}
