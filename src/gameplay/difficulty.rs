//! 難易度（EASY / NORMAL / HARD）の定義とパラメータ。
//!
//! スタートメニューで選択され、`Res<Difficulty>` としてゲーム全体に供給される。
//! 各パラメータはスポーン時（HP）または攻撃生成時（ダメージ・攻撃間隔）に
//! 既存の定数へ乗算/加算して適用する。差分の一覧は `docs/differences.md` を参照。

use bevy::prelude::*;

use super::dragon::AttackPattern;

/// 難易度。デフォルトは NORMAL。
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Difficulty {
    Easy,
    #[default]
    Normal,
    Hard,
}

/// 難易度ごとのパラメータ一式。
#[derive(Debug, Clone, Copy)]
pub struct DifficultyParams {
    /// プレイヤーの最大HP。
    pub player_hp: i32,
    /// ドラゴンの最大HP。
    pub dragon_hp: i32,
    /// プレイヤー攻撃ダメージへの乗数。
    pub player_damage_mult: f32,
    /// ドラゴン攻撃ダメージへの乗数。
    pub dragon_damage_mult: f32,
    /// ドラゴンの攻撃クールダウンへの乗数（小さいほど頻繁に攻撃）。
    pub dragon_cooldown_mult: f32,
    /// ドラゴンのテレグラフ（予兆）時間への乗数（大きいほど回避しやすい）。
    pub dragon_telegraph_mult: f32,
    /// ドラゴンの攻撃・硬直時間への乗数（小さいほど攻撃が速い）。
    pub dragon_attack_mult: f32,
    /// プレイヤーの移動速度への乗数。
    pub player_speed_mult: f32,
}

impl Difficulty {
    /// UI 表示用のラベル。
    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Easy => "EASY",
            Difficulty::Normal => "NORMAL",
            Difficulty::Hard => "HARD",
        }
    }

    /// 難易度パラメータを返す。
    pub fn params(self) -> DifficultyParams {
        match self {
            Difficulty::Easy => DifficultyParams {
                player_hp: 150,
                dragon_hp: 700,
                player_damage_mult: 1.3,
                dragon_damage_mult: 0.7,
                dragon_cooldown_mult: 1.35,
                dragon_telegraph_mult: 1.3,
                dragon_attack_mult: 1.15,
                player_speed_mult: 1.1,
            },
            Difficulty::Normal => DifficultyParams {
                player_hp: 100,
                dragon_hp: 1000,
                player_damage_mult: 1.0,
                dragon_damage_mult: 1.0,
                dragon_cooldown_mult: 1.0,
                dragon_telegraph_mult: 1.0,
                dragon_attack_mult: 1.0,
                player_speed_mult: 1.0,
            },
            Difficulty::Hard => DifficultyParams {
                player_hp: 75,
                dragon_hp: 1400,
                player_damage_mult: 0.8,
                dragon_damage_mult: 1.3,
                dragon_cooldown_mult: 0.75,
                dragon_telegraph_mult: 0.8,
                dragon_attack_mult: 0.85,
                player_speed_mult: 0.9,
            },
        }
    }

    /// プレイヤー攻撃のダメージを難易度で補正する（最低1）。
    pub fn player_damage(self, base: i32) -> i32 {
        ((base as f32) * self.params().player_damage_mult)
            .round()
            .max(1.0) as i32
    }

    /// ドラゴンの攻撃パターン群へ難易度補正を適用する。
    /// スポーン時に1回だけ呼ぶ（`DragonBehavior::default()` 直後）。
    pub fn scale_dragon_patterns(self, patterns: &mut [AttackPattern]) {
        let p = self.params();
        for pattern in patterns {
            pattern.telegraph_duration *= p.dragon_telegraph_mult;
            pattern.attack_duration *= p.dragon_attack_mult;
            pattern.recover_duration *= p.dragon_attack_mult;
            pattern.cooldown *= p.dragon_cooldown_mult;
            pattern.damage = ((pattern.damage as f32) * p.dragon_damage_mult)
                .round()
                .max(1.0) as i32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_is_default_and_has_base_values() {
        assert_eq!(Difficulty::default(), Difficulty::Normal);
        let p = Difficulty::Normal.params();
        assert_eq!(p.player_hp, 100);
        assert_eq!(p.dragon_hp, 1000);
        assert_eq!(Difficulty::Normal.player_damage(15), 15);
    }

    #[test]
    fn easy_is_easier_and_hard_is_harder() {
        let easy = Difficulty::Easy.params();
        let hard = Difficulty::Hard.params();
        assert!(easy.player_hp > hard.player_hp);
        assert!(easy.dragon_hp < hard.dragon_hp);
        assert!(easy.dragon_cooldown_mult > hard.dragon_cooldown_mult);
        assert!(easy.dragon_telegraph_mult > hard.dragon_telegraph_mult);
        assert!(Difficulty::Easy.player_damage(15) > Difficulty::Hard.player_damage(15));
    }

    #[test]
    fn scale_dragon_patterns_multiplies_all_timings() {
        let mut patterns = vec![AttackPattern::breath(), AttackPattern::bite()];
        let base_telegraph = patterns[0].telegraph_duration;
        let base_cooldown = patterns[0].cooldown;
        let base_damage = patterns[0].damage;
        Difficulty::Hard.scale_dragon_patterns(&mut patterns);
        assert!(patterns[0].telegraph_duration < base_telegraph);
        assert!(patterns[0].cooldown < base_cooldown);
        assert!(patterns[0].damage > base_damage);
        // 全パターンに適用される。
        assert!(patterns[1].cooldown < AttackPattern::bite().cooldown);
    }
}
