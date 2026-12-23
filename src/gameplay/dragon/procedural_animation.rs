//! ドラゴンのプロシージャル仮アニメーション（戦闘テスト用）。
//!
//! 本番アニメーション（`assets/3d/dragon/animations/<name>.glb`）が
//! 1本も配置されていない間だけ動作し、コードだけで `AnimationClip` を
//! 生成してボーンのローカル回転を直接アニメーションする。
//! 「溜め（windup）→ 攻撃（strike）→ 戻り（recovery）」の流れが
//! ボーンの動きから読み取れることを目的とし、見た目の美しさよりも
//! **動きの意図が分かりやすいこと**を優先する。
//!
//! dragon.glb にはアニメーションが1本も無いため、glTFローダは
//! `AnimationTargetId` / `AnimatedBy` / `AnimationPlayer` を付与しない。
//! このモジュールがそれらを手動で付け、クリップも自前で焼く。
//!
//! 本番への差し替え:
//! `build_dragon_animations` が実GLBを1本でも見つけると
//! `DragonAnimations::has_any()` が true になり、このシステムは
//! 何もしなくなる（実GLBが自動的に優先される）。
//! その場合このファイルごと削除してよい。

use super::super::player::animation::collect_descendants;
use super::animation::{DRAGON_CLIP_NAMES, DragonAnimations};
use crate::gameplay::{DRAGON_PROCEDURAL_ANIMATION, Dragon, PauseMenuState};
use bevy::animation::animation_curves::{AnimatableCurve, AnimatableKeyframeCurve};
use bevy::animation::graph::{AnimationGraph, AnimationGraphHandle};
use bevy::animation::{
    AnimatedBy, AnimationClip, AnimationPlayer, AnimationTargetId, animated_field,
};
use bevy::prelude::*;
use std::collections::HashMap;

// ============================================================================
// リグ構築済みマーカー
// ============================================================================

/// プロシージャルリグを構築済みのドラゴンに付く目印。
/// 2回目以降の構築を防ぐ（`Without<DragonBoneRig>` でクエリから除外）。
#[derive(Component)]
pub struct DragonBoneRig;

// ============================================================================
// ボーン分類
// ============================================================================

/// アニメーションを適用するボーンの役割グループ。
/// グループごとに位相遅れ・振幅・トラックを変えて、
/// 「胴が反って→首が遅れて→頭が出る→尾が波打つ」という
/// 波及の順序が見えるようにする。
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum BoneGroup {
    /// 胴体（spine/chest/hip）。全体の姿勢の土台。
    Body,
    /// 首（neck.001-006）。胴の動きに遅れて付いてくる。
    Neck,
    /// 頭・顎・舌（head/tongue）。攻撃の照準と威嚇を担当。
    Head,
    /// 翼（wing.*）。溜めで掲げ、攻撃で広げる/たたむ。
    Wing,
    /// 尾（tail/tail.001-007）。うねり・薙ぎ払いの主役。先端ほど位相が遅れる。
    Tail,
    /// 前肢・右/左（shoulder.*/UpperLeg.*）。四足の前足。
    LegForeL,
    LegForeR,
    /// 後肢・右/左（Root.001.*/LowerLeg.*）。四足の後足。
    LegHindL,
    LegHindR,
}

/// ボーン名から役割グループを判定する。対象外（Root/アーマチュア/
/// 指のボーン等）は `None` を返し、アニメーションしない。
fn bone_group(name: &str) -> Option<BoneGroup> {
    // 指のボーンは微細すぎるためアニメーション対象外。
    if name.contains("Finger") {
        return None;
    }
    if name.starts_with("neck") {
        Some(BoneGroup::Neck)
    } else if name.starts_with("head") || name.starts_with("tongue") {
        Some(BoneGroup::Head)
    } else if name.starts_with("spine") || name.starts_with("chest") || name == "hip" {
        Some(BoneGroup::Body)
    } else if name.starts_with("tail") {
        Some(BoneGroup::Tail)
    } else if name.starts_with("wing") {
        Some(BoneGroup::Wing)
    } else {
        leg_group(name)
    }
}

/// 前肢（shoulder/UpperLeg）・後肢（Root.001/LowerLeg）を左右別の
/// グループへ振り分ける。四足の接地感・重心移動を脚に出すための分類。
fn leg_group(name: &str) -> Option<BoneGroup> {
    let side = if name.ends_with(".L") {
        'L'
    } else if name.ends_with(".R") {
        'R'
    } else {
        return None;
    };
    let fore = name.starts_with("shoulder.") || name.starts_with("UpperLeg.");
    let hind = name.starts_with("Root.001.") || name.starts_with("LowerLeg.");
    match (fore, hind, side) {
        (true, false, 'L') => Some(BoneGroup::LegForeL),
        (true, false, 'R') => Some(BoneGroup::LegForeR),
        (false, true, 'L') => Some(BoneGroup::LegHindL),
        (false, true, 'R') => Some(BoneGroup::LegHindR),
        _ => None,
    }
}

// ============================================================================
// 位相遅れ・振幅（ボーンごとの個性付け）
// ============================================================================

/// グループ内のボーン1つあたりの位相遅れ[秒/本]。
/// チェーンの先ほど大きくし、動きが根本→先端へ波のように伝わる。
const TAIL_PHASE_STEP: f32 = 0.10;
const NECK_PHASE_STEP: f32 = 0.05;
const HEAD_PHASE_STEP: f32 = 0.03;
const WING_PHASE_STEP: f32 = 0.04;
const BODY_PHASE_STEP: f32 = 0.03;
const LEG_PHASE_STEP: f32 = 0.05;

fn group_phase_step(group: BoneGroup) -> f32 {
    match group {
        BoneGroup::Tail => TAIL_PHASE_STEP,
        BoneGroup::Neck => NECK_PHASE_STEP,
        BoneGroup::Head => HEAD_PHASE_STEP,
        BoneGroup::Wing => WING_PHASE_STEP,
        BoneGroup::LegForeL | BoneGroup::LegForeR | BoneGroup::LegHindL | BoneGroup::LegHindR => {
            LEG_PHASE_STEP
        }
        BoneGroup::Body => BODY_PHASE_STEP,
    }
}

/// 尾は先端ほど振りが大きくなる（根元0.6倍→先端1.3倍程度）。
/// それ以外は全ボーン等倍。
fn chain_amplitude(group: BoneGroup, index: usize, len: usize) -> f32 {
    match group {
        BoneGroup::Tail => {
            let ratio = index as f32 / len.saturating_sub(1).max(1) as f32;
            0.6 + 0.7 * ratio
        }
        _ => 1.0,
    }
}

/// 首・頭グループの振幅スケール。首振り・見回し・威嚇の首の動きを
/// 全クリップ一律で半分にする（攻撃の照準ピッチも同じ比率で緩くなる）。
const NECK_HEAD_SWAY_SCALE: f32 = 0.5;

fn group_sway_scale(group: BoneGroup) -> f32 {
    match group {
        BoneGroup::Neck | BoneGroup::Head => NECK_HEAD_SWAY_SCALE,
        _ => 1.0,
    }
}

/// 右側翼（`.R`）に掛けるオイラー角デルタのミラー係数。
/// ボーンのローカル軸が左右でミラー済みなら `1.0` のままで対称に動く。
/// 実機で翼が非対称に見えたら `-1.0` にする（x/z成分の符号が反転する）。
const WING_R_MIRROR: f32 = 1.0;

// ============================================================================
// クリップスペック（トラック表）
// ============================================================================

/// キー列（静的テーブル・関数内リテラルどちらでも使える）。
/// `(時間[秒], オイラー角デルタ[度])` の昇順列。
/// Vec3 = (x, y, z) で、各成分はボーンのローカル空間での回転角[度]。
///
/// 軸の意味はモデルの骨軸に依存するため暫定的な対応付け:
///   x … おおむね上下の屈伸（前傾/反り）
///   y … おおむね首振り・体のひねり
///   z … おおむね横倒れ・尾のうねり・翼の開閉
/// 実機で方向が逆・弱い場合はこの表の数値の符号や大きさを調整する。
const ZERO: Vec3 = Vec3::ZERO;
const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// キー列を所有 Vec へ変換する。
fn tk(keys: &[(f32, Vec3)]) -> Vec<(f32, Vec3)> {
    keys.to_vec()
}

/// 全キーで同じ姿勢を返す静止トラック。脚を「その場に踏ん張らせる」
/// ときなど、微小な構えだけを維持したい場合に使う。
fn still(duration: f32, value: Vec3) -> Vec<(f32, Vec3)> {
    vec![(0.0, value), (duration, value)]
}

/// 余弦で滑らかに往復するトラック。脚の重心移動や呼吸の補助に使う。
/// `duration` は `period` の整数倍にすること（始端と終端が一致し、
/// ループの継ぎ目が出ない）。
fn osc(duration: f32, period: f32, amp: Vec3) -> Vec<(f32, Vec3)> {
    const STEPS: usize = 8;
    (0..=STEPS)
        .map(|i| {
            let t = duration * i as f32 / STEPS as f32;
            let w = (t / period * std::f32::consts::TAU).cos();
            (t, amp * w)
        })
        .collect()
}

/// 1クリップ分の定義。`tracks` は「グループ → そのグループ全ボーンが
/// 位相遅れつきでサンプルする共通トラック」の対応表。
/// 脚トラックはクリップごとに位相・振幅が違うため、静的配列ではなく
/// 生成関数（`clip_specs`）で組み立てる。
struct ClipSpec {
    /// クリップ長[秒]。
    duration: f32,
    /// ループ再生するか。idle/telegraph/breath はループ、
    /// charge/tail_sweep/recover/stagger は1回再生して末尾ポーズを保持
    /// （`dragon_animation` 側の RepeatAnimation と対応）。
    looped: bool,
    tracks: Vec<(BoneGroup, Vec<(f32, Vec3)>)>,
}

// ---- idle: 呼吸と尾のうねり＋四足の重心移動（ループ 3.2s）----
// 体がゆっくり上下し、首・頭が遅れて揺れ、尾に位相遅れの波が走る。
// 脚は斜めペア（左前＋右後 / 右前＋左後）でゆっくり体重を移し、
// 浮遊中でも「立っている」接地感を残す。
fn idle_clip() -> ClipSpec {
    ClipSpec {
        duration: 3.2,
        looped: true,
        tracks: vec![
            (
                BoneGroup::Body,
                tk(&[
                    (0.0, ZERO),
                    (0.8, v(1.4, 0.7, 0.0)),
                    (1.6, ZERO),
                    (2.4, v(-1.4, -0.7, 0.0)),
                    (3.2, ZERO),
                ]),
            ),
            (
                BoneGroup::Neck,
                tk(&[(0.0, ZERO), (1.6, v(-1.6, 1.6, 0.0)), (3.2, ZERO)]),
            ),
            // 呼吸に合わせてゆっくり左右を見回す。
            (
                BoneGroup::Head,
                tk(&[
                    (0.0, v(0.0, -9.0, 0.0)),
                    (0.8, v(0.5, 0.0, 0.0)),
                    (1.6, v(0.0, 9.0, 0.0)),
                    (2.4, v(-0.5, 0.0, 0.0)),
                    (3.2, v(0.0, -9.0, 0.0)),
                ]),
            ),
            (
                BoneGroup::Wing,
                // 浮遊中（Idle/Recover）の羽ばたき。周期約1.6秒で
                // z（開閉）を大きく往復させ、x（前後の捩り）を位相差で
                // 重ねて羽全体がはためく見た目にする。
                tk(&[
                    (0.0, v(0.0, 0.0, 0.0)),
                    (0.4, v(4.0, 0.0, 7.0)),
                    (0.8, v(-3.0, 0.0, -5.0)),
                    (1.2, v(4.0, 0.0, 7.0)),
                    (1.6, v(-3.0, 0.0, -5.0)),
                    (2.0, v(4.0, 0.0, 7.0)),
                    (2.4, v(-3.0, 0.0, -5.0)),
                    (2.8, v(4.0, 0.0, 7.0)),
                    (3.2, v(0.0, 0.0, 0.0)),
                ]),
            ),
            (
                BoneGroup::Tail,
                tk(&[
                    (0.0, ZERO),
                    (0.8, v(0.0, 0.0, 4.5)),
                    (1.6, ZERO),
                    (2.4, v(0.0, 0.0, -4.5)),
                    (3.2, ZERO),
                ]),
            ),
            // 脚の重心移動：斜めペアでゆっくり揺れる。
            (BoneGroup::LegForeL, osc(3.2, 3.2, v(0.8, 0.0, 2.0))),
            (BoneGroup::LegForeR, osc(3.2, 3.2, v(0.8, 0.0, -2.0))),
            (BoneGroup::LegHindL, osc(3.2, 3.2, v(0.8, 0.0, -2.0))),
            (BoneGroup::LegHindR, osc(3.2, 3.2, v(0.8, 0.0, 2.0))),
        ],
    }
}

// ---- telegraph: 汎用の溜め（ループ 1.2s）----
// 体を反らせ（x負）、首を引き、翼を掲げ、尾を反らせて「今にも出そう」
// な緊張感を出す。テレグラフ時間は行動ごとに異なるためループ再生。
// アクション別の telegraph_* が無い場合のフォールバックとして残す。
fn telegraph_clip() -> ClipSpec {
    ClipSpec {
        duration: 1.2,
        looped: true,
        tracks: vec![
            (
                BoneGroup::Body,
                tk(&[
                    (0.0, v(-3.0, 0.0, 0.0)),
                    (0.3, v(-6.0, 0.0, 0.0)),
                    (0.6, v(-5.0, 0.0, 0.0)),
                    (0.9, v(-6.0, 0.0, 0.0)),
                    (1.2, v(-3.0, 0.0, 0.0)),
                ]),
            ),
            (
                BoneGroup::Neck,
                tk(&[
                    (0.0, v(-2.0, 0.0, 0.0)),
                    (0.6, v(-7.0, 0.0, 0.0)),
                    (1.2, v(-2.0, 0.0, 0.0)),
                ]),
            ),
            // 威嚇の小刻みな首振り。
            (
                BoneGroup::Head,
                tk(&[
                    (0.0, ZERO),
                    (0.15, v(0.0, 4.0, 0.0)),
                    (0.30, v(0.0, -4.0, 0.0)),
                    (0.45, v(0.0, 4.0, 0.0)),
                    (0.60, v(0.0, -4.0, 0.0)),
                    (0.75, v(0.0, 4.0, 0.0)),
                    (0.90, v(0.0, -4.0, 0.0)),
                    (1.05, v(0.0, 4.0, 0.0)),
                    (1.20, ZERO),
                ]),
            ),
            (
                BoneGroup::Wing,
                tk(&[
                    (0.0, v(0.0, 0.0, 5.0)),
                    (0.6, v(0.0, 0.0, 9.0)),
                    (1.2, v(0.0, 0.0, 5.0)),
                ]),
            ),
            (
                BoneGroup::Tail,
                tk(&[
                    (0.0, v(-3.0, 0.0, 0.0)),
                    (0.6, v(-7.0, 0.0, 0.0)),
                    (1.2, v(-3.0, 0.0, 0.0)),
                ]),
            ),
            // 脚は軽く沈めて踏ん張る。
            (BoneGroup::LegForeL, still(1.2, v(2.0, 0.0, 1.0))),
            (BoneGroup::LegForeR, still(1.2, v(2.0, 0.0, -1.0))),
            (BoneGroup::LegHindL, still(1.2, v(2.0, 0.0, -1.0))),
            (BoneGroup::LegHindR, still(1.2, v(2.0, 0.0, 1.0))),
        ],
    }
}

// ---- telegraph_breath: 吐息の構えへの溜め（ループ 1.5s）----
// 数秒間（クリップはループ）の溜めとして、前脚を折り上げて空中に
// 上げ、頭部を大きく反らせる。攻撃側の breath_clip はここから
// 「前足を先に接地→頭が照準へ向く」順で抜ける。
fn telegraph_breath_clip() -> ClipSpec {
    ClipSpec {
        duration: 1.5,
        looped: true,
        tracks: vec![
            (
                BoneGroup::Body,
                tk(&[
                    (0.0, v(-8.0, 0.0, 0.0)),
                    (0.4, v(-12.0, 0.0, 0.0)),
                    (0.8, v(-10.0, 0.0, 0.0)),
                    (1.1, v(-12.0, 0.0, 0.0)),
                    (1.5, v(-8.0, 0.0, 0.0)),
                ]),
            ),
            (
                BoneGroup::Neck,
                tk(&[
                    (0.0, v(-10.0, 0.0, 0.0)),
                    (0.5, v(-16.0, 0.0, 0.0)),
                    (1.0, v(-14.0, 0.0, 0.0)),
                    (1.5, v(-10.0, 0.0, 0.0)),
                ]),
            ),
            // 照準を探るようにゆっくり首を左右へ振りつつ、頭は反り返らせる。
            (
                BoneGroup::Head,
                tk(&[
                    (0.0, v(-6.0, -7.0, 0.0)),
                    (0.3, v(-6.0, 0.0, 0.0)),
                    (0.6, v(-6.0, 7.0, 0.0)),
                    (0.9, v(-6.0, 0.0, 0.0)),
                    (1.2, v(-6.0, -7.0, 0.0)),
                    (1.5, v(-6.0, -7.0, 0.0)),
                ]),
            ),
            (
                BoneGroup::Wing,
                tk(&[
                    (0.0, v(0.0, 0.0, 12.0)),
                    (0.75, v(0.0, 0.0, 16.0)),
                    (1.5, v(0.0, 0.0, 12.0)),
                ]),
            ),
            (
                BoneGroup::Tail,
                tk(&[
                    (0.0, v(-6.0, 0.0, 0.0)),
                    (0.75, v(-12.0, 0.0, 0.0)),
                    (1.5, v(-6.0, 0.0, 0.0)),
                ]),
            ),
            // 前脚を大きく折り上げて宙に構え、後脚で踏ん張る。
            (BoneGroup::LegForeL, still(1.5, v(7.0, 0.0, 1.5))),
            (BoneGroup::LegForeR, still(1.5, v(7.0, 0.0, -1.5))),
            (BoneGroup::LegHindL, still(1.5, v(4.0, 0.0, -1.0))),
            (BoneGroup::LegHindR, still(1.5, v(4.0, 0.0, 1.0))),
        ],
    }
}

// ---- telegraph_charge: 突進への溜め（ループ 0.9s）----
// 低く沈めて翼をたたみ、脚を折りたたんでバネのように縮こまる。
// charge の「縮小→伸長」と対になる前座。
fn telegraph_charge_clip() -> ClipSpec {
    ClipSpec {
        duration: 0.9,
        looped: true,
        tracks: vec![
            (
                BoneGroup::Body,
                tk(&[
                    (0.0, v(4.0, 0.0, 0.0)),
                    (0.22, v(8.0, 0.0, 0.0)),
                    (0.45, v(6.0, 0.0, 0.0)),
                    (0.68, v(8.0, 0.0, 0.0)),
                    (0.9, v(4.0, 0.0, 0.0)),
                ]),
            ),
            (
                BoneGroup::Neck,
                tk(&[
                    (0.0, v(-4.0, 0.0, 0.0)),
                    (0.45, v(-10.0, 0.0, 0.0)),
                    (0.9, v(-4.0, 0.0, 0.0)),
                ]),
            ),
            (
                BoneGroup::Head,
                tk(&[
                    (0.0, v(0.0, 6.0, 0.0)),
                    (0.45, v(0.0, -6.0, 0.0)),
                    (0.9, v(0.0, 6.0, 0.0)),
                ]),
            ),
            (
                BoneGroup::Wing,
                tk(&[
                    (0.0, v(0.0, 0.0, -4.0)),
                    (0.45, v(0.0, 0.0, -9.0)),
                    (0.9, v(0.0, 0.0, -4.0)),
                ]),
            ),
            (
                BoneGroup::Tail,
                tk(&[
                    (0.0, v(4.0, 0.0, 0.0)),
                    (0.45, v(8.0, 0.0, 0.0)),
                    (0.9, v(4.0, 0.0, 0.0)),
                ]),
            ),
            // 四肢を折りたたんで沈み込む（x正＝屈曲、zで左右に開く）。
            (
                BoneGroup::LegForeL,
                tk(&[(0.0, ZERO), (0.45, v(7.0, 0.0, 2.0)), (0.9, ZERO)]),
            ),
            (
                BoneGroup::LegForeR,
                tk(&[(0.0, ZERO), (0.45, v(7.0, 0.0, -2.0)), (0.9, ZERO)]),
            ),
            (
                BoneGroup::LegHindL,
                tk(&[(0.0, ZERO), (0.45, v(7.0, 0.0, -2.0)), (0.9, ZERO)]),
            ),
            (
                BoneGroup::LegHindR,
                tk(&[(0.0, ZERO), (0.45, v(7.0, 0.0, 2.0)), (0.9, ZERO)]),
            ),
        ],
    }
}

// ---- telegraph_bite: 噛みつきへの溜め（ループ 0.55s）----
// 短く鋭いコイル。体を沈めて首を大きく引き、顎を構える。
// ひと呼吸で出る速い技なので周期も短めにする。
fn telegraph_bite_clip() -> ClipSpec {
    ClipSpec {
        duration: 0.55,
        looped: true,
        tracks: vec![
            (
                BoneGroup::Body,
                tk(&[
                    (0.0, v(5.0, 0.0, 0.0)),
                    (0.28, v(9.0, 0.0, 0.0)),
                    (0.55, v(5.0, 0.0, 0.0)),
                ]),
            ),
            (
                BoneGroup::Neck,
                tk(&[
                    (0.0, v(-8.0, 0.0, 0.0)),
                    (0.28, v(-13.0, 0.0, 0.0)),
                    (0.55, v(-8.0, 0.0, 0.0)),
                ]),
            ),
            // 噛みつき直前の小刻みな首振り。頭はわずかに上げて構える。
            (
                BoneGroup::Head,
                tk(&[
                    (0.0, v(-4.0, 5.0, 0.0)),
                    (0.14, v(-4.0, -5.0, 0.0)),
                    (0.28, v(-4.0, 4.0, 0.0)),
                    (0.42, v(-4.0, -4.0, 0.0)),
                    (0.55, v(-4.0, 0.0, 0.0)),
                ]),
            ),
            (
                BoneGroup::Wing,
                tk(&[
                    (0.0, v(0.0, 0.0, -2.0)),
                    (0.28, v(0.0, 0.0, -6.0)),
                    (0.55, v(0.0, 0.0, -2.0)),
                ]),
            ),
            (
                BoneGroup::Tail,
                tk(&[
                    (0.0, v(3.0, 0.0, 0.0)),
                    (0.28, v(6.0, 0.0, 0.0)),
                    (0.55, v(3.0, 0.0, 0.0)),
                ]),
            ),
            (
                BoneGroup::LegForeL,
                tk(&[(0.0, ZERO), (0.28, v(8.0, 0.0, 2.0)), (0.55, ZERO)]),
            ),
            (
                BoneGroup::LegForeR,
                tk(&[(0.0, ZERO), (0.28, v(8.0, 0.0, -2.0)), (0.55, ZERO)]),
            ),
            (
                BoneGroup::LegHindL,
                tk(&[(0.0, ZERO), (0.28, v(8.0, 0.0, -2.0)), (0.55, ZERO)]),
            ),
            (
                BoneGroup::LegHindR,
                tk(&[(0.0, ZERO), (0.28, v(8.0, 0.0, 2.0)), (0.55, ZERO)]),
            ),
        ],
    }
}

// ---- telegraph_swoop: 急降下への溜め（ループ 0.9s）----
// 翼を大きく羽ばたかせながら体を沈め、脚を後ろへ引く「飛び込み前の
// 羽ばたき」。翼の上下動で急降下の推進感を予告する。
fn telegraph_swoop_clip() -> ClipSpec {
    ClipSpec {
        duration: 0.9,
        looped: true,
        tracks: vec![
            (
                BoneGroup::Body,
                tk(&[
                    (0.0, v(3.0, 0.0, 0.0)),
                    (0.45, v(7.0, 0.0, 0.0)),
                    (0.9, v(3.0, 0.0, 0.0)),
                ]),
            ),
            (
                BoneGroup::Neck,
                tk(&[
                    (0.0, v(-5.0, 0.0, 0.0)),
                    (0.45, v(-9.0, 0.0, 0.0)),
                    (0.9, v(-5.0, 0.0, 0.0)),
                ]),
            ),
            (
                BoneGroup::Head,
                tk(&[
                    (0.0, v(0.0, 5.0, 0.0)),
                    (0.45, v(0.0, -5.0, 0.0)),
                    (0.9, v(0.0, 5.0, 0.0)),
                ]),
            ),
            (
                BoneGroup::Wing,
                tk(&[
                    (0.0, v(0.0, 0.0, -6.0)),
                    (0.22, v(0.0, 0.0, 8.0)),
                    (0.45, v(0.0, 0.0, -6.0)),
                    (0.68, v(0.0, 0.0, 8.0)),
                    (0.9, v(0.0, 0.0, -6.0)),
                ]),
            ),
            (
                BoneGroup::Tail,
                tk(&[
                    (0.0, v(3.0, 0.0, 0.0)),
                    (0.45, v(7.0, 0.0, 0.0)),
                    (0.9, v(3.0, 0.0, 0.0)),
                ]),
            ),
            // 脚を後ろへ引いてバランスを取る。
            (
                BoneGroup::LegForeL,
                tk(&[(0.0, ZERO), (0.45, v(9.0, 0.0, 0.0)), (0.9, ZERO)]),
            ),
            (
                BoneGroup::LegForeR,
                tk(&[(0.0, ZERO), (0.45, v(9.0, 0.0, 0.0)), (0.9, ZERO)]),
            ),
            (
                BoneGroup::LegHindL,
                tk(&[(0.0, ZERO), (0.45, v(9.0, 0.0, 0.0)), (0.9, ZERO)]),
            ),
            (
                BoneGroup::LegHindR,
                tk(&[(0.0, ZERO), (0.45, v(9.0, 0.0, 0.0)), (0.9, ZERO)]),
            ),
        ],
    }
}

// ---- telegraph_tail: 尻尾払いへの溜め（ループ 0.8s）----
// 体を大きくひねって尾の反対側へ重心を移し、尾をねじり込む。
// tail_sweep の「ひねり→振り抜き」と対になる前座。
fn telegraph_tail_clip() -> ClipSpec {
    ClipSpec {
        duration: 0.8,
        looped: true,
        tracks: vec![
            (
                BoneGroup::Body,
                tk(&[
                    (0.0, v(0.0, 12.0, 0.0)),
                    (0.4, v(0.0, 17.0, 0.0)),
                    (0.8, v(0.0, 12.0, 0.0)),
                ]),
            ),
            (
                BoneGroup::Neck,
                tk(&[
                    (0.0, v(0.0, -6.0, 0.0)),
                    (0.4, v(0.0, -9.0, 0.0)),
                    (0.8, v(0.0, -6.0, 0.0)),
                ]),
            ),
            (
                BoneGroup::Head,
                tk(&[
                    (0.0, v(0.0, 8.0, 0.0)),
                    (0.4, v(0.0, 12.0, 0.0)),
                    (0.8, v(0.0, 8.0, 0.0)),
                ]),
            ),
            (
                BoneGroup::Wing,
                tk(&[
                    (0.0, v(0.0, 0.0, 4.0)),
                    (0.4, v(0.0, 0.0, 8.0)),
                    (0.8, v(0.0, 0.0, 4.0)),
                ]),
            ),
            // 尾を大きくねじり込む（振り抜き前の巻き込み）。
            (
                BoneGroup::Tail,
                tk(&[(0.0, ZERO), (0.4, v(-10.0, 14.0, -10.0)), (0.8, ZERO)]),
            ),
            // 重心をひねりと逆側へ移して踏ん張る（斜めペアで支える）。
            (
                BoneGroup::LegForeL,
                tk(&[(0.0, ZERO), (0.4, v(0.0, 0.0, 3.0)), (0.8, ZERO)]),
            ),
            (
                BoneGroup::LegForeR,
                tk(&[(0.0, ZERO), (0.4, v(0.0, 0.0, -3.0)), (0.8, ZERO)]),
            ),
            (
                BoneGroup::LegHindL,
                tk(&[(0.0, ZERO), (0.4, v(0.0, 0.0, -3.0)), (0.8, ZERO)]),
            ),
            (
                BoneGroup::LegHindR,
                tk(&[(0.0, ZERO), (0.4, v(0.0, 0.0, 3.0)), (0.8, ZERO)]),
            ),
        ],
    }
}

// ---- breath: 吐息（単発 1.6s）----
// telegraph_breath の「前脚を上げて頭を反らす」構えから、
// 0.22s までに前足を先に接地させ、0.5s で頭が着弾予定地点へ
// 完全に向く（attack.rs の BREATH_FIRE_DELAY と対応）。
// その後は地面へめり込まない程度の前傾を保って火球を放ち、
// 1.3s 以降でニュートラルへ戻す。ループしない。
fn breath_clip() -> ClipSpec {
    ClipSpec {
        duration: 1.6,
        looped: false,
        tracks: vec![
            (
                BoneGroup::Body,
                tk(&[
                    (0.0, v(-6.0, 0.0, 0.0)),
                    (0.2, v(-2.0, 0.0, 0.0)),
                    (0.4, v(2.0, 0.0, 0.0)),
                    (0.55, v(2.0, 0.0, 0.0)),
                    (0.9, v(2.0, 0.0, 0.0)),
                    (1.3, ZERO),
                    (1.6, ZERO),
                ]),
            ),
            (
                BoneGroup::Neck,
                tk(&[
                    (0.0, v(-12.0, 0.0, 0.0)),
                    (0.2, v(-4.0, 0.0, 0.0)),
                    (0.4, v(6.0, 0.0, 0.0)),
                    (0.5, v(8.0, 0.0, 0.0)),
                    (0.9, v(8.0, 0.0, 0.0)),
                    (1.3, ZERO),
                    (1.6, ZERO),
                ]),
            ),
            // 頭は照準へ向く最終姿勢を 0.5s に合わせる。
            // x を強く入れすぎると地面へ潜るため、前傾は控えめにする。
            (
                BoneGroup::Head,
                tk(&[
                    (0.0, v(-6.0, 0.0, 0.0)),
                    (0.2, v(-1.0, 0.0, 0.0)),
                    (0.4, v(4.0, 0.0, 0.0)),
                    (0.5, v(6.0, 0.0, 0.0)),
                    (0.9, v(6.0, 0.0, 0.0)),
                    (1.3, ZERO),
                    (1.6, ZERO),
                ]),
            ),
            (
                BoneGroup::Wing,
                tk(&[
                    (0.0, v(0.0, 0.0, 12.0)),
                    (0.3, v(0.0, 0.0, 14.0)),
                    (0.6, v(0.0, 0.0, 12.0)),
                    (1.0, v(0.0, 0.0, 7.0)),
                    (1.6, ZERO),
                ]),
            ),
            (
                BoneGroup::Tail,
                tk(&[
                    (0.0, v(-8.0, 0.0, 0.0)),
                    (0.3, v(2.0, 0.0, 0.0)),
                    (0.6, v(4.0, 0.0, 0.0)),
                    (0.9, v(4.0, 0.0, 0.0)),
                    (1.3, ZERO),
                    (1.6, ZERO),
                ]),
            ),
            // 前足は頭が照準へ向く前（0.22s）に接地へ戻す。
            // x 負は脚を伸ばして踏み込む向き、x 正は折り上げ。
            (
                BoneGroup::LegForeL,
                tk(&[
                    (0.0, v(7.0, 0.0, 1.5)),
                    (0.22, v(-4.0, 0.0, 1.0)),
                    (0.6, v(-4.0, 0.0, 1.0)),
                    (1.2, ZERO),
                    (1.6, ZERO),
                ]),
            ),
            (
                BoneGroup::LegForeR,
                tk(&[
                    (0.0, v(7.0, 0.0, -1.5)),
                    (0.22, v(-4.0, 0.0, -1.0)),
                    (0.6, v(-4.0, 0.0, -1.0)),
                    (1.2, ZERO),
                    (1.6, ZERO),
                ]),
            ),
            (
                BoneGroup::LegHindL,
                tk(&[
                    (0.0, v(4.0, 0.0, -1.0)),
                    (0.3, v(1.0, 0.0, -0.5)),
                    (0.8, v(1.0, 0.0, -0.5)),
                    (1.4, ZERO),
                    (1.6, ZERO),
                ]),
            ),
            (
                BoneGroup::LegHindR,
                tk(&[
                    (0.0, v(4.0, 0.0, 1.0)),
                    (0.3, v(1.0, 0.0, 0.5)),
                    (0.8, v(1.0, 0.0, 0.5)),
                    (1.4, ZERO),
                    (1.6, ZERO),
                ]),
            ),
        ],
    }
}

// ---- charge: 突進（単発 1.5s）----
// telegraph_charge の縮こまりから、頭部と前脚をわずかに上げ、
// 地面へ振り下ろす。振り下ろしは頭が地面へめり込まない程度に
// 控え、0.7s 以降で体勢を戻す。DragonLunge の位置復帰
// （sin カーブで 1.5s かけて往復）と同じ時間軸で収める。
fn charge_clip() -> ClipSpec {
    ClipSpec {
        duration: 1.5,
        looped: false,
        tracks: vec![
            (
                BoneGroup::Body,
                tk(&[
                    (0.0, v(-2.0, 0.0, 0.0)),
                    (0.18, v(-4.0, 0.0, 0.0)),
                    (0.32, v(5.0, 0.0, 0.0)),
                    (0.7, v(5.0, 0.0, 0.0)),
                    (1.05, ZERO),
                    (1.5, ZERO),
                ]),
            ),
            (
                BoneGroup::Neck,
                tk(&[
                    (0.0, v(-3.0, 0.0, 0.0)),
                    (0.18, v(-6.0, 0.0, 0.0)),
                    (0.32, v(6.0, 0.0, 0.0)),
                    (0.7, v(6.0, 0.0, 0.0)),
                    (1.05, ZERO),
                    (1.5, ZERO),
                ]),
            ),
            // 頭は振り下ろしの瞬間だけ前へ出し、保持は短くする。
            (
                BoneGroup::Head,
                tk(&[
                    (0.0, v(-3.0, 0.0, 0.0)),
                    (0.18, v(-5.0, 0.0, 0.0)),
                    (0.32, v(4.0, 3.0, 0.0)),
                    (0.7, v(4.0, 3.0, 0.0)),
                    (1.05, ZERO),
                    (1.5, ZERO),
                ]),
            ),
            // 翼は溜めで畳み、発勁で一度広げてから畳み直す。
            (
                BoneGroup::Wing,
                tk(&[
                    (0.0, v(0.0, 0.0, -6.0)),
                    (0.18, v(0.0, 0.0, -10.0)),
                    (0.32, v(0.0, 0.0, 10.0)),
                    (0.7, v(0.0, 0.0, 10.0)),
                    (1.1, ZERO),
                    (1.5, ZERO),
                ]),
            ),
            (
                BoneGroup::Tail,
                tk(&[
                    (0.0, v(4.0, 0.0, 0.0)),
                    (0.18, v(7.0, 0.0, 0.0)),
                    (0.32, v(-8.0, 0.0, 0.0)),
                    (0.7, v(-8.0, 0.0, 0.0)),
                    (1.1, ZERO),
                    (1.5, ZERO),
                ]),
            ),
            // 前脚：わずかに上げてから地面へ踏み込み、位置復帰に合わせて戻す。
            (
                BoneGroup::LegForeL,
                tk(&[
                    (0.0, v(5.0, 0.0, 1.0)),
                    (0.18, v(8.0, 0.0, 1.5)),
                    (0.32, v(-5.0, 0.0, 0.5)),
                    (0.7, v(-5.0, 0.0, 0.5)),
                    (1.1, ZERO),
                    (1.5, ZERO),
                ]),
            ),
            (
                BoneGroup::LegForeR,
                tk(&[
                    (0.0, v(5.0, 0.0, -1.0)),
                    (0.18, v(8.0, 0.0, -1.5)),
                    (0.32, v(-5.0, 0.0, -0.5)),
                    (0.7, v(-5.0, 0.0, -0.5)),
                    (1.1, ZERO),
                    (1.5, ZERO),
                ]),
            ),
            // 後脚も同じ時間軸で沈み込み→蹴り→復帰する。
            (
                BoneGroup::LegHindL,
                tk(&[
                    (0.0, v(3.0, 0.0, -0.5)),
                    (0.18, v(6.0, 0.0, -1.0)),
                    (0.32, v(-6.0, 0.0, -0.5)),
                    (0.7, v(-6.0, 0.0, -0.5)),
                    (1.1, ZERO),
                    (1.5, ZERO),
                ]),
            ),
            (
                BoneGroup::LegHindR,
                tk(&[
                    (0.0, v(3.0, 0.0, 0.5)),
                    (0.18, v(6.0, 0.0, 1.0)),
                    (0.32, v(-6.0, 0.0, 0.5)),
                    (0.7, v(-6.0, 0.0, 0.5)),
                    (1.1, ZERO),
                    (1.5, ZERO),
                ]),
            ),
        ],
    }
}

// ---- bite: 噛みつき（単発 0.45s）----
// telegraph_bite の小刻みな構えから、素早く地面へ振り下ろす。
// 前傾は頭が地面へめり込まない範囲に留め、身体全体を持ち上げる
// ような大きな反りは入れない。打撃姿勢は短く保ち、0.45s で
// ほぼニュートラルへ戻す（Recover が残りの隙を受け持つ）。
fn bite_clip() -> ClipSpec {
    ClipSpec {
        duration: 0.45,
        looped: false,
        tracks: vec![
            (
                BoneGroup::Body,
                tk(&[
                    (0.0, v(-2.0, 0.0, 0.0)),
                    (0.1, v(5.0, 0.0, 0.0)),
                    (0.14, v(6.0, 0.0, 0.0)),
                    (0.3, v(6.0, 0.0, 0.0)),
                    (0.45, ZERO),
                ]),
            ),
            (
                BoneGroup::Neck,
                tk(&[
                    (0.0, v(-4.0, 0.0, 0.0)),
                    (0.1, v(6.0, 0.0, 0.0)),
                    (0.14, v(7.0, 0.0, 0.0)),
                    (0.3, v(7.0, 0.0, 0.0)),
                    (0.45, ZERO),
                ]),
            ),
            // 噛み付きの瞬間だけ素早く前へ出してすぐ引く。
            (
                BoneGroup::Head,
                tk(&[
                    (0.0, v(-3.0, 0.0, 0.0)),
                    (0.1, v(4.0, 3.0, 0.0)),
                    (0.14, v(5.0, 0.0, 0.0)),
                    (0.3, v(5.0, 0.0, 0.0)),
                    (0.45, ZERO),
                ]),
            ),
            // 翼は小さく畳んで体を引き締める。
            (
                BoneGroup::Wing,
                tk(&[
                    (0.0, v(0.0, 0.0, 2.0)),
                    (0.1, v(0.0, 0.0, -6.0)),
                    (0.3, v(0.0, 0.0, -4.0)),
                    (0.45, ZERO),
                ]),
            ),
            (
                BoneGroup::Tail,
                tk(&[
                    (0.0, ZERO),
                    (0.1, v(-6.0, 0.0, 0.0)),
                    (0.3, v(-6.0, 0.0, 0.0)),
                    (0.45, ZERO),
                ]),
            ),
            // 四肢で床を蹴って前へ踏み込むが、持ち上げすぎない。
            (
                BoneGroup::LegForeL,
                tk(&[
                    (0.0, v(4.0, 0.0, 1.0)),
                    (0.1, v(-4.0, 0.0, 0.5)),
                    (0.3, v(-4.0, 0.0, 0.5)),
                    (0.45, ZERO),
                ]),
            ),
            (
                BoneGroup::LegForeR,
                tk(&[
                    (0.0, v(4.0, 0.0, -1.0)),
                    (0.1, v(-4.0, 0.0, -0.5)),
                    (0.3, v(-4.0, 0.0, -0.5)),
                    (0.45, ZERO),
                ]),
            ),
            (
                BoneGroup::LegHindL,
                tk(&[
                    (0.0, v(4.0, 0.0, -0.5)),
                    (0.1, v(-4.0, 0.0, -0.5)),
                    (0.3, v(-4.0, 0.0, -0.5)),
                    (0.45, ZERO),
                ]),
            ),
            (
                BoneGroup::LegHindR,
                tk(&[
                    (0.0, v(4.0, 0.0, 0.5)),
                    (0.1, v(-4.0, 0.0, 0.5)),
                    (0.3, v(-4.0, 0.0, 0.5)),
                    (0.45, ZERO),
                ]),
            ),
        ],
    }
}

// ---- swoop: 急降下（単発 1.1s）----
// attack.rs の DragonSwoop と同じ時間軸：
// 0.22s まで上昇、0.38s まで目標へピッチ、0.85s で着地、
// その後は接地したまま体勢を戻す。翼は上昇中に羽ばたき、
// 急降下では後ろへ掃いて推進力にする。
fn swoop_clip() -> ClipSpec {
    ClipSpec {
        duration: 1.1,
        looped: false,
        tracks: vec![
            (
                BoneGroup::Body,
                tk(&[
                    (0.0, ZERO),
                    (0.22, v(-3.0, 0.0, 0.0)),
                    (0.38, v(12.0, 0.0, 0.0)),
                    (0.8, v(12.0, 0.0, 0.0)),
                    (1.1, ZERO),
                ]),
            ),
            (
                BoneGroup::Neck,
                tk(&[
                    (0.0, ZERO),
                    (0.22, v(-4.0, 0.0, 0.0)),
                    (0.38, v(10.0, 0.0, 0.0)),
                    (0.8, v(10.0, 0.0, 0.0)),
                    (1.1, ZERO),
                ]),
            ),
            (
                BoneGroup::Head,
                tk(&[
                    (0.0, ZERO),
                    (0.22, v(-3.0, 0.0, 0.0)),
                    (0.38, v(8.0, 0.0, 0.0)),
                    (0.8, v(8.0, 0.0, 0.0)),
                    (1.1, ZERO),
                ]),
            ),
            // 上昇中は羽ばたき、急降下では翼を大きく後ろへ掃く。
            (
                BoneGroup::Wing,
                tk(&[
                    (0.0, v(0.0, 0.0, 0.0)),
                    (0.1, v(0.0, 0.0, 8.0)),
                    (0.2, v(0.0, 0.0, -6.0)),
                    (0.3, v(0.0, 0.0, 8.0)),
                    (0.38, v(0.0, 0.0, -12.0)),
                    (0.8, v(0.0, 0.0, -12.0)),
                    (1.0, v(0.0, 0.0, 4.0)),
                    (1.1, ZERO),
                ]),
            ),
            (
                BoneGroup::Tail,
                tk(&[
                    (0.0, ZERO),
                    (0.22, v(-4.0, 0.0, 0.0)),
                    (0.38, v(10.0, 0.0, 0.0)),
                    (0.8, v(10.0, 0.0, 0.0)),
                    (1.1, ZERO),
                ]),
            ),
            // 四肢は上昇で引き、急降下で後ろへ伸ばし、着地後に戻す。
            (
                BoneGroup::LegForeL,
                tk(&[
                    (0.0, ZERO),
                    (0.22, v(6.0, 0.0, 1.0)),
                    (0.38, v(10.0, 0.0, 1.0)),
                    (0.8, v(10.0, 0.0, 1.0)),
                    (1.05, ZERO),
                    (1.1, ZERO),
                ]),
            ),
            (
                BoneGroup::LegForeR,
                tk(&[
                    (0.0, ZERO),
                    (0.22, v(6.0, 0.0, -1.0)),
                    (0.38, v(10.0, 0.0, -1.0)),
                    (0.8, v(10.0, 0.0, -1.0)),
                    (1.05, ZERO),
                    (1.1, ZERO),
                ]),
            ),
            (
                BoneGroup::LegHindL,
                tk(&[
                    (0.0, ZERO),
                    (0.22, v(6.0, 0.0, -0.5)),
                    (0.38, v(10.0, 0.0, -0.5)),
                    (0.8, v(10.0, 0.0, -0.5)),
                    (1.05, ZERO),
                    (1.1, ZERO),
                ]),
            ),
            (
                BoneGroup::LegHindR,
                tk(&[
                    (0.0, ZERO),
                    (0.22, v(6.0, 0.0, 0.5)),
                    (0.38, v(10.0, 0.0, 0.5)),
                    (0.8, v(10.0, 0.0, 0.5)),
                    (1.05, ZERO),
                    (1.1, ZERO),
                ]),
            ),
        ],
    }
}

// ---- tail_sweep: 尻尾払い（単発 1.0s）----
// 体を片側にひねって溜め（0.25s）→ 尻尾を激しく振り回して薙ぐ（0.4s）
// → オーバーシュートで跳ね返って戻る。尻尾は3軸とも大きく振り、
// 溜め→打撃→戻りの緩急をはっきり付ける。
fn tail_sweep_clip() -> ClipSpec {
    ClipSpec {
        duration: 1.0,
        looped: false,
        tracks: vec![
            (
                BoneGroup::Body,
                tk(&[
                    (0.0, ZERO),
                    (0.25, v(0.0, 14.0, 0.0)),
                    (0.4, v(0.0, -20.0, 0.0)),
                    (0.65, v(0.0, -10.0, 0.0)),
                    (1.0, ZERO),
                ]),
            ),
            (
                BoneGroup::Neck,
                tk(&[
                    (0.0, ZERO),
                    (0.25, v(0.0, -7.0, 0.0)),
                    (0.4, v(0.0, 12.0, 0.0)),
                    (0.65, v(0.0, 5.0, 0.0)),
                    (1.0, ZERO),
                ]),
            ),
            (
                BoneGroup::Head,
                tk(&[
                    (0.0, ZERO),
                    (0.4, v(0.0, 14.0, 0.0)),
                    (0.7, v(0.0, 6.0, 0.0)),
                    (1.0, ZERO),
                ]),
            ),
            (
                BoneGroup::Wing,
                tk(&[
                    (0.0, ZERO),
                    (0.25, v(0.0, 0.0, -6.0)),
                    (0.4, v(0.0, 0.0, 14.0)),
                    (0.65, v(0.0, 0.0, 9.0)),
                    (1.0, ZERO),
                ]),
            ),
            // 尻尾：溜めで大きくねじり（x負/y正/z負）、打撃で一気に
            // 反対へ振り抜き（x正/y負/z大）、跳ね返りを挟んで収める。
            (
                BoneGroup::Tail,
                tk(&[
                    (0.0, ZERO),
                    (0.25, v(-12.0, 14.0, -10.0)),
                    (0.4, v(10.0, -18.0, 20.0)),
                    (0.55, v(-10.0, 10.0, -14.0)),
                    (0.75, v(4.0, -4.0, 6.0)),
                    (1.0, ZERO),
                ]),
            ),
            // 脚はひねりに合わせて斜めペアで重心を移し、打撃の瞬間に
            // 体が振り切れないよう踏ん張る。
            (
                BoneGroup::LegForeL,
                tk(&[
                    (0.0, ZERO),
                    (0.25, v(0.0, 0.0, 3.0)),
                    (0.4, v(0.0, 0.0, -2.0)),
                    (0.65, v(0.0, 0.0, -1.0)),
                    (1.0, ZERO),
                ]),
            ),
            (
                BoneGroup::LegForeR,
                tk(&[
                    (0.0, ZERO),
                    (0.25, v(0.0, 0.0, -3.0)),
                    (0.4, v(0.0, 0.0, 2.0)),
                    (0.65, v(0.0, 0.0, 1.0)),
                    (1.0, ZERO),
                ]),
            ),
            (
                BoneGroup::LegHindL,
                tk(&[
                    (0.0, ZERO),
                    (0.25, v(0.0, 0.0, -3.0)),
                    (0.4, v(0.0, 0.0, 2.0)),
                    (0.65, v(0.0, 0.0, 1.0)),
                    (1.0, ZERO),
                ]),
            ),
            (
                BoneGroup::LegHindR,
                tk(&[
                    (0.0, ZERO),
                    (0.25, v(0.0, 0.0, 3.0)),
                    (0.4, v(0.0, 0.0, -2.0)),
                    (0.65, v(0.0, 0.0, -1.0)),
                    (1.0, ZERO),
                ]),
            ),
        ],
    }
}

// ---- recover: 隙・硬直（単発 1.2s）----
// 攻撃直後の「疲れた姿勢」（体が沈み首が垂れ翼がだらん）から
// スムーズにニュートラルへ戻る。末尾で微小なオーバーシュートを入れ、
// 「ふっ」と戻る感じを出す。
fn recover_clip() -> ClipSpec {
    ClipSpec {
        duration: 1.2,
        looped: false,
        tracks: vec![
            (
                BoneGroup::Body,
                tk(&[
                    (0.0, v(-5.0, 0.0, 0.0)),
                    (0.4, v(-2.0, 0.0, 0.0)),
                    (0.8, v(1.0, 0.0, 0.0)),
                    (1.0, ZERO),
                    (1.1, v(0.5, 0.0, 0.0)),
                    (1.2, ZERO),
                ]),
            ),
            (
                BoneGroup::Neck,
                tk(&[
                    (0.0, v(5.0, 0.0, 0.0)),
                    (0.5, v(1.0, 0.0, 0.0)),
                    (0.9, ZERO),
                    (1.2, ZERO),
                ]),
            ),
            (
                BoneGroup::Head,
                tk(&[(0.0, v(-4.0, 0.0, 0.0)), (0.6, ZERO), (1.2, ZERO)]),
            ),
            (
                BoneGroup::Wing,
                tk(&[
                    (0.0, v(0.0, 0.0, -4.0)),
                    (0.5, v(0.0, 0.0, 2.0)),
                    (0.9, ZERO),
                    (1.2, ZERO),
                ]),
            ),
            (
                BoneGroup::Tail,
                tk(&[
                    (0.0, v(-6.0, 0.0, 0.0)),
                    (0.5, v(-2.0, 0.0, 0.0)),
                    (0.9, ZERO),
                    (1.2, ZERO),
                ]),
            ),
            // 着地の重み：脚が一瞬沈んで（x正）からニュートラルへ戻る。
            // 攻撃クリップ末尾の脚の伸びをここで「受け止める」形にする。
            (
                BoneGroup::LegForeL,
                tk(&[
                    (0.0, v(-4.0, 0.0, 0.0)),
                    (0.3, v(3.0, 0.0, 0.5)),
                    (0.7, v(1.0, 0.0, 0.0)),
                    (1.2, ZERO),
                ]),
            ),
            (
                BoneGroup::LegForeR,
                tk(&[
                    (0.0, v(-4.0, 0.0, 0.0)),
                    (0.3, v(3.0, 0.0, -0.5)),
                    (0.7, v(1.0, 0.0, 0.0)),
                    (1.2, ZERO),
                ]),
            ),
            (
                BoneGroup::LegHindL,
                tk(&[
                    (0.0, v(-5.0, 0.0, 0.0)),
                    (0.3, v(4.0, 0.0, -0.5)),
                    (0.7, v(1.0, 0.0, 0.0)),
                    (1.2, ZERO),
                ]),
            ),
            (
                BoneGroup::LegHindR,
                tk(&[
                    (0.0, v(-5.0, 0.0, 0.0)),
                    (0.3, v(4.0, 0.0, 0.5)),
                    (0.7, v(1.0, 0.0, 0.0)),
                    (1.2, ZERO),
                ]),
            ),
        ],
    }
}

// ---- stagger: 怯み（単発 0.9s）----
// 被弾などで一瞬びくんと跳ね、頭を振ってから復帰する。
fn stagger_clip() -> ClipSpec {
    ClipSpec {
        duration: 0.9,
        looped: false,
        tracks: vec![
            (
                BoneGroup::Body,
                tk(&[
                    (0.0, ZERO),
                    (0.12, v(-9.0, 0.0, 0.0)),
                    (0.3, v(-4.0, 0.0, 0.0)),
                    (0.6, v(2.0, 0.0, 0.0)),
                    (0.9, ZERO),
                ]),
            ),
            (
                BoneGroup::Neck,
                tk(&[
                    (0.0, ZERO),
                    (0.12, v(-7.0, 0.0, 0.0)),
                    (0.3, v(-3.0, 0.0, 0.0)),
                    (0.6, ZERO),
                    (0.9, ZERO),
                ]),
            ),
            (
                BoneGroup::Head,
                tk(&[
                    (0.0, ZERO),
                    (0.12, v(0.0, 8.0, 0.0)),
                    (0.24, v(0.0, -8.0, 0.0)),
                    (0.36, v(0.0, 5.0, 0.0)),
                    (0.6, ZERO),
                    (0.9, ZERO),
                ]),
            ),
            (
                BoneGroup::Wing,
                tk(&[
                    (0.0, ZERO),
                    (0.15, v(0.0, 0.0, -8.0)),
                    (0.5, v(0.0, 0.0, 2.0)),
                    (0.9, ZERO),
                ]),
            ),
            (
                BoneGroup::Tail,
                tk(&[
                    (0.0, ZERO),
                    (0.12, v(0.0, 0.0, 8.0)),
                    (0.4, v(0.0, 0.0, -5.0)),
                    (0.9, ZERO),
                ]),
            ),
            // 被弾で四肢を外へ開いて踏ん張る（受け身の構え）。
            (
                BoneGroup::LegForeL,
                tk(&[
                    (0.0, ZERO),
                    (0.12, v(0.0, 0.0, 5.0)),
                    (0.3, v(0.0, 0.0, 3.0)),
                    (0.6, v(0.0, 0.0, 1.0)),
                    (0.9, ZERO),
                ]),
            ),
            (
                BoneGroup::LegForeR,
                tk(&[
                    (0.0, ZERO),
                    (0.12, v(0.0, 0.0, -5.0)),
                    (0.3, v(0.0, 0.0, -3.0)),
                    (0.6, v(0.0, 0.0, -1.0)),
                    (0.9, ZERO),
                ]),
            ),
            (
                BoneGroup::LegHindL,
                tk(&[
                    (0.0, ZERO),
                    (0.12, v(0.0, 0.0, -5.0)),
                    (0.3, v(0.0, 0.0, -3.0)),
                    (0.6, v(0.0, 0.0, -1.0)),
                    (0.9, ZERO),
                ]),
            ),
            (
                BoneGroup::LegHindR,
                tk(&[
                    (0.0, ZERO),
                    (0.12, v(0.0, 0.0, 5.0)),
                    (0.3, v(0.0, 0.0, 3.0)),
                    (0.6, v(0.0, 0.0, 1.0)),
                    (0.9, ZERO),
                ]),
            ),
        ],
    }
}

/// プロシージャルクリップの生成順。
/// 前半7本は `DRAGON_CLIP_NAMES`（実GLB規約）と同じ並びで、
/// dragon_animation のノード対応付けに使う。
/// 後半7本はアクション別の溜め/攻撃バリエーションで、実GLBが無い
/// プロシージャル経路でのみ意味を持つ。
fn clip_specs() -> [ClipSpec; 14] {
    [
        idle_clip(),
        telegraph_clip(),
        telegraph_breath_clip(),
        telegraph_charge_clip(),
        telegraph_bite_clip(),
        telegraph_swoop_clip(),
        telegraph_tail_clip(),
        breath_clip(),
        charge_clip(),
        tail_sweep_clip(),
        bite_clip(),
        swoop_clip(),
        recover_clip(),
        stagger_clip(),
    ]
}

const _: () = assert!(
    DRAGON_CLIP_NAMES.len() == 7,
    "実GLB規約のクリップ数が変わったら clip_specs の並びも見直すこと"
);

// ============================================================================
// クリップ生成（純粋ロジック）
// ============================================================================

/// 前肢のバインド姿勢補正（四足化）。
/// dragon.glb の shoulder/UpperLeg は二足方向けのバインドのため、
/// このままでは前足が体の真下に立ち「腕立て」状態に見える。
/// 静止時からこのローカル回転デルタを `rest` の直後へ常時合成し、
/// 前足先を地面・前方へ出して四足の接地姿勢にする。
/// 値は `tmp_anim/solve_dragon_pose.py` の FK ソルバが算出した
/// 「手先が地面に届き前方へ張り出す」姿勢のローカル回転（x,y,z,w）。
/// R側はX成分をミラーした対称値。
const LEG_BASE_POSE: &[(&str, [f32; 4])] = &[
    ("shoulder.L", [0.036275, 0.0, 0.466649, 0.883699]),
    ("UpperLeg.001.L", [0.041464, 0.0, 0.028113, 0.998744]),
    ("UpperLeg.002.L", [0.439977, 0.0, -0.254274, 0.861258]),
    ("UpperLeg.003.L", [-0.296229, 0.006703, 0.217226, 0.930063]),
    ("shoulder.R", [0.036275, 0.0, -0.466649, 0.883699]),
    ("UpperLeg.001.R", [0.041464, 0.0, -0.028113, 0.998744]),
    ("UpperLeg.002.R", [0.439976, 0.0, 0.254274, 0.861258]),
    (
        "UpperLeg.003.R",
        [-0.296229, -0.006703, -0.217226, 0.930063],
    ),
];

/// ボーン1本分のバインド情報。リグ構築時に1回だけ集める。
struct BoneBinding {
    /// ソート用の名前（グループ内チェーン順の決定に使う）。
    name: Name,
    target_id: AnimationTargetId,
    /// バインドポーズのローカル回転。全キーフレームは
    /// `rest * base_pose * delta` で合成するため、静止時は必ず
    /// 補正済みバインド姿勢に戻る。
    rest: Quat,
    /// バインド姿勢に常時掛かるローカル回転デルタ（脚の四足化補正）。
    /// アニメーションデルタより内側に合成される。
    base_pose: Quat,
    /// `.R` の翼に掛けるミラー係数（WING_R_MIRROR）。
    mirror_xz: f32,
}

/// トラックを時刻 `t` でサンプリングする（線形補間・度数）。
/// `t` はループ時は `[0, duration)` に折り返し、単発時は両端にクランプする。
fn sample_track(track: &[(f32, Vec3)], t: f32, duration: f32, looped: bool) -> Vec3 {
    let Some(&(first_t, first_v)) = track.first() else {
        return ZERO;
    };
    if track.len() == 1 {
        return first_v;
    }
    // 位相ずれで負になった時刻は、ループなら duration で折り返し、
    // 単発なら先頭キーにクランプする（評価順を間違えないこと）。
    let t = if looped {
        t.rem_euclid(duration.max(f32::EPSILON))
    } else {
        t.max(first_t)
    };
    if t <= first_t {
        return first_v;
    }
    for pair in track.windows(2) {
        let (t0, v0) = (pair[0].0, pair[0].1);
        let (t1, v1) = (pair[1].0, pair[1].1);
        if t <= t1 {
            let s = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0.0 };
            return v0.lerp(v1, s.clamp(0.0, 1.0));
        }
    }
    track.last().map(|&(_, v)| v).unwrap_or(first_v)
}

/// あるボーンの時刻 `t` におけるローカル回転を返す。
/// 位相遅れ・振幅・右翼ミラーをここで一括適用する。
fn bone_rotation(
    bone: &BoneBinding,
    group: BoneGroup,
    track: &[(f32, Vec3)],
    spec: &ClipSpec,
    t: f32,
    chain_index: usize,
    chain_len: usize,
) -> Quat {
    let phase = chain_index as f32 * group_phase_step(group);
    let amp = chain_amplitude(group, chain_index, chain_len);
    let shifted = t - phase;
    let mut euler = sample_track(track, shifted, spec.duration, spec.looped) * amp;
    // 首・頭の振り（首振り・見回し・威嚇）は全体的に大きすぎたため半分にする。
    euler *= group_sway_scale(group);
    // 右側翼は x/z 成分を反転して左右対称にする（WING_R_MIRROR で調整可）。
    euler.x *= bone.mirror_xz;
    euler.z *= bone.mirror_xz;
    let anim = Quat::from_euler(
        EulerRot::XYZ,
        euler.x.to_radians(),
        euler.y.to_radians(),
        euler.z.to_radians(),
    );
    // ローカル空間でのデルタをバインド姿勢に後乗算する。
    // base_pose（四足化補正）は anim より内側＝rest の直後に合成し、
    // アニメーションが補正済み姿勢を基準に揺れるようにする。
    bone.rest * (bone.base_pose * anim)
}

/// 1クリップ分の AnimationClip を生成して Assets に登録する。
fn build_procedural_clip(
    spec: &ClipSpec,
    groups: &HashMap<BoneGroup, Vec<BoneBinding>>,
    clips: &mut Assets<AnimationClip>,
) -> Handle<AnimationClip> {
    let mut clip = AnimationClip::default();
    clip.set_duration(spec.duration);

    for (group, track) in &spec.tracks {
        let Some(bones) = groups.get(group) else {
            continue;
        };
        // キー時刻はトラックの時刻 + 両端（位相遅れで端が欠けないように）。
        let mut times: Vec<f32> = track.iter().map(|&(t, _)| t).collect();
        times.push(0.0);
        times.push(spec.duration);
        times.sort_by(f32::total_cmp);
        times.dedup();

        for (chain_index, bone) in bones.iter().enumerate() {
            let keys: Vec<(f32, Quat)> = times
                .iter()
                .map(|&t| {
                    (
                        t,
                        bone_rotation(bone, *group, track, spec, t, chain_index, bones.len()),
                    )
                })
                .collect();
            let curve = AnimatableKeyframeCurve::new(keys)
                .expect("procedural dragon clip: キーフレームは2つ以上・時刻は有限");
            clip.add_curve_to_target(
                bone.target_id,
                AnimatableCurve::new(animated_field!(Transform::rotation), curve),
            );
        }
    }

    clips.add(clip)
}

// ============================================================================
// リグ構築システム
// ============================================================================

/// ドラゴンのボーンへ `AnimationTargetId` / `AnimatedBy` / `AnimationPlayer`
/// を手動で付与し、プロシージャル `AnimationClip` 7本を焼いて
/// `DragonAnimations` リソースを実クリップ相当に置き換える。
///
/// 実GLBクリップが1本でもあれば `has_any()` で早期リターンするため、
/// 本番素材の投入後は自動的にこの経路は使われなくなる。
pub fn ensure_dragon_procedural_rig(
    mut commands: Commands,
    animations: Res<DragonAnimations>,
    mut clips: ResMut<Assets<AnimationClip>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    pause_menu: Res<PauseMenuState>,
    mut dragon_query: Query<(Entity, &Children), (With<Dragon>, Without<DragonBoneRig>)>,
    children_query: Query<&Children>,
    name_query: Query<&Name>,
    transform_query: Query<&Transform>,
    target_query: Query<&AnimationTargetId>,
    player_query: Query<&AnimationPlayer>,
    mut names_logged: Local<bool>,
) {
    // 実GLBクリップが存在する場合のみスキップする。
    // プロシージャル構築後は has_any() も true になるため、
    // procedural フラグで「自分が生成したリソースか」を区別し、
    // 2体目以降のドラゴンにもリグを張れるようにする。
    if pause_menu.open || !DRAGON_PROCEDURAL_ANIMATION {
        return;
    }
    if animations.has_any() && !animations.procedural {
        return;
    }

    for (dragon_entity, children) in &mut dragon_query {
        let mut descendants = Vec::new();
        collect_descendants(children, &children_query, &mut descendants);

        // 名前付きノードを収集。GLBシーンがまだ展開されていなければ
        // 空のままなので、次フレーム以降に再試行される。
        let mut named: Vec<(Entity, Name)> = Vec::new();
        for entity in &descendants {
            if let Ok(name) = name_query.get(*entity) {
                named.push((*entity, name.clone()));
            }
        }
        if named.is_empty() {
            continue;
        }

        if !*names_logged {
            *names_logged = true;
            info!("[DragonRig] ノード名一覧（{}件）:", named.len());
            for (_, name) in &named {
                info!("  - {name}");
            }
        }

        // AnimationPlayer のホスト: アーマチュアノード優先、
        // 見つからなければ先頭の子孫。dragon_animation が子孫を
        // 走査するため、ルートではなく子孫に置く必要がある。
        let host = named
            .iter()
            .find(|(_, name)| {
                let n = name.as_str().to_ascii_lowercase();
                n.contains("armature") || name.as_str().contains("アーマチュア")
            })
            .map(|(entity, _)| *entity)
            .or_else(|| descendants.first().copied())
            .expect("named が空でないなら descendants も空でない");

        // 既存の AnimationPlayer があればそれを使い、無ければホストに挿入。
        let player_entity = descendants
            .iter()
            .find(|entity| player_query.get(**entity).is_ok())
            .copied()
            .unwrap_or(host);
        if player_query.get(player_entity).is_err() {
            commands
                .entity(player_entity)
                .insert(AnimationPlayer::default());
        }

        // 全名前付きノードへ AnimationTargetId + AnimatedBy を付与。
        // （ローダが付けた既存IDは上書きしない）
        for (entity, name) in &named {
            if target_query.get(*entity).is_ok() {
                continue;
            }
            commands.entity(*entity).insert((
                AnimationTargetId::from_name(name),
                AnimatedBy(player_entity),
            ));
        }

        // ボーンをグループ別に集め、名前順（チェーン順）にソートする。
        let mut groups: HashMap<BoneGroup, Vec<BoneBinding>> = HashMap::new();
        let mut bone_count = 0usize;
        for (entity, name) in &named {
            let Some(group) = bone_group(name.as_str()) else {
                continue;
            };
            let Ok(transform) = transform_query.get(*entity) else {
                continue;
            };
            let is_wing_r = group == BoneGroup::Wing && name.as_str().ends_with(".R");
            // 脚ボーンには四足化のベースポーズ補正を引く。
            let base_pose = LEG_BASE_POSE
                .iter()
                .find(|(bone_name, _)| *bone_name == name.as_str())
                .map(|(_, q)| Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize())
                .unwrap_or(Quat::IDENTITY);
            groups.entry(group).or_default().push(BoneBinding {
                name: name.clone(),
                target_id: AnimationTargetId::from_name(name),
                rest: transform.rotation,
                base_pose,
                mirror_xz: if is_wing_r { WING_R_MIRROR } else { 1.0 },
            });
            bone_count += 1;
        }
        for bones in groups.values_mut() {
            bones.sort_by(|a, b| a.name.as_str().cmp(b.name.as_str()));
        }

        // アニメーション対象ボーンが1本も無い場合はリグを諦める
        // （モデル差し替え等）。パニックせず警告だけ出して次回に備える。
        if bone_count == 0 {
            warn!("[DragonRig] {dragon_entity:?}: アニメーション対象のボーンが見つからない");
            commands.entity(dragon_entity).insert(DragonBoneRig);
            continue;
        }

        // プロシージャルクリップを焼き、実GLBと同じ形式の
        // DragonAnimations リソースに置き換える。
        // 以降は dragon_animation が状態に応じてノードを切り替える。
        let mut graph = AnimationGraph::new();
        let specs = clip_specs();
        let mut nodes = Vec::with_capacity(specs.len());
        for spec in &specs {
            let handle = build_procedural_clip(spec, &groups, &mut clips);
            nodes.push(graph.add_clip(handle, 1.0, graph.root));
        }
        // clip_specs の並びと一致させること。
        let [
            idle,
            telegraph,
            telegraph_breath,
            telegraph_charge,
            telegraph_bite,
            telegraph_swoop,
            telegraph_tail,
            breath,
            charge,
            tail_sweep,
            bite,
            swoop,
            recover,
            stagger,
        ] = nodes
            .try_into()
            .unwrap_or_else(|_| unreachable!("clip_specs と nodes の長さは一致する"));

        commands.insert_resource(DragonAnimations {
            graph: AnimationGraphHandle(graphs.add(graph)),
            idle: Some(idle),
            telegraph: Some(telegraph),
            telegraph_breath: Some(telegraph_breath),
            telegraph_charge: Some(telegraph_charge),
            telegraph_bite: Some(telegraph_bite),
            telegraph_swoop: Some(telegraph_swoop),
            telegraph_tail: Some(telegraph_tail),
            breath: Some(breath),
            charge: Some(charge),
            tail_sweep: Some(tail_sweep),
            bite: Some(bite),
            swoop: Some(swoop),
            recover: Some(recover),
            stagger: Some(stagger),
            procedural: true,
        });
        commands.entity(dragon_entity).insert(DragonBoneRig);

        info!(
            "[DragonRig] プロシージャルアニメーション有効化: {bone_count}ボーン / {}グループ",
            groups.len()
        );
    }
}

// ============================================================================
// テスト
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bone_group_classification() {
        assert_eq!(bone_group("neck.003"), Some(BoneGroup::Neck));
        assert_eq!(bone_group("head.002"), Some(BoneGroup::Head));
        assert_eq!(bone_group("tongue.001"), Some(BoneGroup::Head));
        assert_eq!(bone_group("spine.001"), Some(BoneGroup::Body));
        assert_eq!(bone_group("chest.001"), Some(BoneGroup::Body));
        assert_eq!(bone_group("hip"), Some(BoneGroup::Body));
        assert_eq!(bone_group("tail.007"), Some(BoneGroup::Tail));
        assert_eq!(bone_group("wing.010.L"), Some(BoneGroup::Wing));
        assert_eq!(bone_group("shoulder.R"), Some(BoneGroup::LegForeR));
        assert_eq!(bone_group("shoulder.L"), Some(BoneGroup::LegForeL));
        assert_eq!(bone_group("UpperLeg.001.L"), Some(BoneGroup::LegForeL));
        assert_eq!(bone_group("UpperLeg.003.R"), Some(BoneGroup::LegForeR));
        assert_eq!(bone_group("Root.001.L"), Some(BoneGroup::LegHindL));
        assert_eq!(bone_group("Root.001.R"), Some(BoneGroup::LegHindR));
        assert_eq!(bone_group("LowerLeg.002.L"), Some(BoneGroup::LegHindL));
        assert_eq!(bone_group("LowerLeg.004.R"), Some(BoneGroup::LegHindR));
        assert_eq!(bone_group("Root"), None);
        assert_eq!(bone_group("UpperFinger.003.R"), None);
        assert_eq!(bone_group("LowerFinger.001.L"), None);
    }

    #[test]
    fn sample_track_interpolates_and_clamps() {
        let track: &[(f32, Vec3)] = &[(0.0, v(0.0, 0.0, 0.0)), (1.0, v(10.0, 0.0, 0.0))];
        assert_eq!(sample_track(track, 0.5, 1.0, false), v(5.0, 0.0, 0.0));
        assert_eq!(sample_track(track, -1.0, 1.0, false), ZERO);
        assert_eq!(sample_track(track, 2.0, 1.0, false), v(10.0, 0.0, 0.0));
        // ループ時は duration で折り返す。
        assert_eq!(sample_track(track, 1.5, 1.0, true), v(5.0, 0.0, 0.0));
    }

    #[test]
    fn clip_specs_cover_all_clip_names() {
        let specs = clip_specs();
        // 実GLB規約の7本は先頭7つに対応する。
        assert!(specs.len() >= DRAGON_CLIP_NAMES.len());
        // 全スペックが少なくとも1グループのトラックを持つ。
        for spec in &specs {
            assert!(!spec.tracks.is_empty());
            assert!(spec.duration > 0.0);
        }
    }

    /// ボーン名を模した子を持つ疑似ドラゴンでリグ構築を検証する。
    /// GLBの非同期ロードを待たずに ECS の配線だけを確認する統合テスト。
    #[test]
    fn rig_builds_targets_player_and_procedural_graph() {
        use bevy::asset::{AssetApp, AssetPlugin};

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .init_asset::<AnimationClip>()
            .init_asset::<AnimationGraph>()
            .insert_resource(PauseMenuState::default())
            .add_systems(Update, ensure_dragon_procedural_rig);

        let dragon = {
            let world = app.world_mut();
            let graph = world
                .resource_mut::<Assets<AnimationGraph>>()
                .add(AnimationGraph::new());
            world.insert_resource(DragonAnimations {
                graph: AnimationGraphHandle(graph),
                idle: None,
                telegraph: None,
                telegraph_breath: None,
                telegraph_charge: None,
                telegraph_bite: None,
                telegraph_swoop: None,
                telegraph_tail: None,
                breath: None,
                charge: None,
                tail_sweep: None,
                bite: None,
                swoop: None,
                recover: None,
                stagger: None,
                procedural: false,
            });
            world
                .spawn((
                    Dragon,
                    Name::new("dragon"),
                    Transform::default(),
                    GlobalTransform::default(),
                ))
                .id()
        };

        // 実際の dragon.glb に近い名前の子ボーンを並べる。
        // "armature" は AnimationPlayer のホスト選定テスト用。
        let bone_names = [
            "armature",
            "spine.001",
            "neck.001",
            "head",
            "wing.001.L",
            "wing.001.R",
            "tail.001",
            "tail.002",
            "shoulder.L",
            "UpperLeg.001.L",
            "Root.001.L",
            "LowerLeg.001.L",
            "Root",
        ];
        {
            let world = app.world_mut();
            for name in bone_names {
                world.spawn((
                    Name::new(name),
                    Transform::default(),
                    GlobalTransform::default(),
                    ChildOf(dragon),
                ));
            }
        }

        app.update();

        let world = app.world_mut();

        // リグ構築マーカーとリソース置き換え。
        assert!(world.get::<DragonBoneRig>(dragon).is_some());
        let animations = world.resource::<DragonAnimations>();
        assert!(animations.procedural);
        assert!(animations.has_any());

        // 名前→エンティティの対応表を先に作り、以降の検証で world を
        // 何度も借用しなくて済むようにする。
        let mut by_name = std::collections::HashMap::new();
        {
            let mut name_query = world.query::<(Entity, &Name)>();
            for (entity, name) in name_query.iter(world) {
                by_name.insert(name.as_str().to_owned(), entity);
            }
        }
        let find_by_name = |name: &str| {
            *by_name
                .get(name)
                .unwrap_or_else(|| panic!("{name} が見つからない"))
        };

        // armature に AnimationPlayer、ボーンに TargetId+AnimatedBy。
        let armature = find_by_name("armature");
        assert!(world.get::<AnimationPlayer>(armature).is_some());
        let neck = find_by_name("neck.001");
        assert!(world.get::<AnimationTargetId>(neck).is_some());
        let animated_by = world.get::<AnimatedBy>(neck).unwrap();
        assert_eq!(animated_by.0, armature);

        // "Root" のような非ボーンの名前付きノードにも TargetId は付く
        // （glTFローダと同じく全ノードを対象化する設計）。
        // ただしクリップのカーブは bone_group が Some のボーンにしか
        // 向けないため、実際に動くのはボーンだけ。
        let root = find_by_name("Root");
        assert!(world.get::<AnimationTargetId>(root).is_some());

        // プロシージャルクリップが生成された。
        assert_eq!(
            world.resource::<Assets<AnimationClip>>().len(),
            clip_specs().len()
        );

        // 2回目の update で二重構築されない（DragonBoneRig で除外）。
        let clip_count = world.resource::<Assets<AnimationClip>>().len();
        app.update();
        assert_eq!(
            app.world().resource::<Assets<AnimationClip>>().len(),
            clip_count
        );
    }
}
