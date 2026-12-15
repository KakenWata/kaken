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

use super::animation::{DRAGON_CLIP_NAMES, DragonAnimations};
use super::super::player::animation::collect_descendants;
use crate::gameplay::{DRAGON_PROCEDURAL_ANIMATION, Dragon, PauseMenuState};
use bevy::animation::animation_curves::{AnimatableCurve, AnimatableKeyframeCurve};
use bevy::animation::graph::{AnimationGraph, AnimationGraphHandle};
use bevy::animation::{
    AnimationClip, AnimationPlayer, AnimationTargetId, AnimatedBy, animated_field,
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
    /// 翼・肩（wing.*/shoulder.*）。溜めで掲げ、攻撃で広げる/たたむ。
    Wing,
    /// 尾（tail/tail.001-007）。うねり・薙ぎ払いの主役。先端ほど位相が遅れる。
    Tail,
}

/// ボーン名から役割グループを判定する。対象外（Root/アーマチュア/
/// 指のボーン等）は `None` を返し、アニメーションしない。
fn bone_group(name: &str) -> Option<BoneGroup> {
    if name.starts_with("neck") {
        Some(BoneGroup::Neck)
    } else if name.starts_with("head") || name.starts_with("tongue") {
        Some(BoneGroup::Head)
    } else if name.starts_with("spine") || name.starts_with("chest") || name == "hip" {
        Some(BoneGroup::Body)
    } else if name.starts_with("tail") {
        Some(BoneGroup::Tail)
    } else if name.starts_with("wing") || name.starts_with("shoulder") {
        Some(BoneGroup::Wing)
    } else {
        // Root / アーマチュア / UpperLeg / LowerLeg / Finger 等は静止。
        None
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

fn group_phase_step(group: BoneGroup) -> f32 {
    match group {
        BoneGroup::Tail => TAIL_PHASE_STEP,
        BoneGroup::Neck => NECK_PHASE_STEP,
        BoneGroup::Head => HEAD_PHASE_STEP,
        BoneGroup::Wing => WING_PHASE_STEP,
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

/// 右側翼（`.R`）に掛けるオイラー角デルタのミラー係数。
/// ボーンのローカル軸が左右でミラー済みなら `1.0` のままで対称に動く。
/// 実機で翼が非対称に見えたら `-1.0` にする（x/z成分の符号が反転する）。
const WING_R_MIRROR: f32 = 1.0;

// ============================================================================
// クリップスペック（トラック表）
// ============================================================================

/// キートラック。`(時間[秒], オイラー角デルタ[度])` の昇順列。
/// Vec3 = (x, y, z) で、各成分はボーンのローカル空間での回転角[度]。
///
/// 軸の意味はモデルの骨軸に依存するため暫定的な対応付け:
///   x … おおむね上下の屈伸（前傾/反り）
///   y … おおむね首振り・体のひねり
///   z … おおむね横倒れ・尾のうねり・翼の開閉
/// 実機で方向が逆・弱い場合はこの表の数値の符号や大きさを調整する。
type Track = &'static [(f32, Vec3)];

const ZERO: Vec3 = Vec3::ZERO;
const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// 1クリップ分の定義。`tracks` は「グループ → そのグループ全ボーンが
/// 位相遅れつきでサンプルする共通トラック」の対応表。
struct ClipSpec {
    /// クリップ長[秒]。
    duration: f32,
    /// ループ再生するか。idle/telegraph/breath はループ、
    /// charge/tail_sweep/recover/stagger は1回再生して末尾ポーズを保持
    /// （`dragon_animation` 側の RepeatAnimation と対応）。
    looped: bool,
    tracks: &'static [(BoneGroup, Track)],
}

// ---- idle: 呼吸と尾のうねり（ループ 2.4s）----
// 体がゆっくり上下し、首・頭が遅れて揺れ、尾に位相遅れの波が走る。
const IDLE_CLIP: ClipSpec = ClipSpec {
    duration: 2.4,
    looped: true,
    tracks: &[
        (
            BoneGroup::Body,
            &[
                (0.0, ZERO),
                (0.6, v(1.5, 0.0, 0.0)),
                (1.2, ZERO),
                (1.8, v(-1.5, 0.0, 0.0)),
                (2.4, ZERO),
            ],
        ),
        (
            BoneGroup::Neck,
            &[(0.0, ZERO), (1.2, v(-1.0, 0.0, 0.0)), (2.4, ZERO)],
        ),
        (
            BoneGroup::Head,
            &[
                (0.0, ZERO),
                (0.6, v(1.0, 0.0, 0.0)),
                (1.8, v(-1.0, 0.0, 0.0)),
                (2.4, ZERO),
            ],
        ),
        (
            BoneGroup::Wing,
            // 浮遊中（Idle/Recover）の羽ばたき。周期約0.6秒で
            // z（開閉）を大きく往復させ、x（前後の捩り）を位相差で
            // 重ねて羽全体がはためく見た目にする。
            &[
                (0.0, v(0.0, 0.0, 0.0)),
                (0.3, v(5.0, 0.0, 8.0)),
                (0.6, v(-4.0, 0.0, -6.0)),
                (0.9, v(5.0, 0.0, 8.0)),
                (1.2, v(-4.0, 0.0, -6.0)),
                (1.5, v(5.0, 0.0, 8.0)),
                (1.8, v(-4.0, 0.0, -6.0)),
                (2.1, v(5.0, 0.0, 8.0)),
                (2.4, v(0.0, 0.0, 0.0)),
            ],
        ),
        (
            BoneGroup::Tail,
            &[
                (0.0, ZERO),
                (0.6, v(0.0, 0.0, 4.0)),
                (1.2, ZERO),
                (1.8, v(0.0, 0.0, -4.0)),
                (2.4, ZERO),
            ],
        ),
    ],
};

// ---- telegraph: 溜め（ループ 1.2s）----
// 体を反らせ（x負）、首を引き、翼を掲げ、尾を反らせて「今にも出そう」
// な緊張感を出す。テレグラフ時間は行動ごとに異なるためループ再生。
const TELEGRAPH_CLIP: ClipSpec = ClipSpec {
    duration: 1.2,
    looped: true,
    tracks: &[
        (
            BoneGroup::Body,
            &[
                (0.0, v(-3.0, 0.0, 0.0)),
                (0.3, v(-6.0, 0.0, 0.0)),
                (0.6, v(-5.0, 0.0, 0.0)),
                (0.9, v(-6.0, 0.0, 0.0)),
                (1.2, v(-3.0, 0.0, 0.0)),
            ],
        ),
        (
            BoneGroup::Neck,
            &[(0.0, v(-2.0, 0.0, 0.0)), (0.6, v(-7.0, 0.0, 0.0)), (1.2, v(-2.0, 0.0, 0.0))],
        ),
        // 威嚇の小刻みな首振り。
        (
            BoneGroup::Head,
            &[
                (0.0, ZERO),
                (0.15, v(0.0, 4.0, 0.0)),
                (0.30, v(0.0, -4.0, 0.0)),
                (0.45, v(0.0, 4.0, 0.0)),
                (0.60, v(0.0, -4.0, 0.0)),
                (0.75, v(0.0, 4.0, 0.0)),
                (0.90, v(0.0, -4.0, 0.0)),
                (1.05, v(0.0, 4.0, 0.0)),
                (1.20, ZERO),
            ],
        ),
        (
            BoneGroup::Wing,
            &[(0.0, v(0.0, 0.0, 5.0)), (0.6, v(0.0, 0.0, 9.0)), (1.2, v(0.0, 0.0, 5.0))],
        ),
        (
            BoneGroup::Tail,
            &[(0.0, v(-3.0, 0.0, 0.0)), (0.6, v(-7.0, 0.0, 0.0)), (1.2, v(-3.0, 0.0, 0.0))],
        ),
    ],
};

// ---- breath: 吐息の構え（ループ 1.6s）----
// 首を前に突き出し（照準）、翼を広げ、全身を小刻みに震わせる。
// ブレス攻撃の持続時間中ループする。
const BREATH_CLIP: ClipSpec = ClipSpec {
    duration: 1.6,
    looped: true,
    tracks: &[
        (
            BoneGroup::Body,
            &[(0.0, v(3.0, 0.0, 0.0)), (0.8, v(4.0, 0.0, 0.0)), (1.6, v(3.0, 0.0, 0.0))],
        ),
        (
            BoneGroup::Neck,
            &[
                (0.0, v(6.0, 0.0, 0.0)),
                (0.4, v(9.0, 0.0, 0.0)),
                (0.8, v(8.0, 0.0, 0.0)),
                (1.2, v(10.0, 0.0, 0.0)),
                (1.6, v(6.0, 0.0, 0.0)),
            ],
        ),
        // 吐息の震え（高頻度の小振幅）。
        (
            BoneGroup::Head,
            &[
                (0.0, v(4.0, 0.0, 0.0)),
                (0.2, v(4.5, 2.0, 0.0)),
                (0.4, v(4.0, -2.0, 0.0)),
                (0.6, v(4.5, 2.0, 0.0)),
                (0.8, v(4.0, -2.0, 0.0)),
                (1.0, v(4.5, 2.0, 0.0)),
                (1.2, v(4.0, -2.0, 0.0)),
                (1.4, v(4.5, 2.0, 0.0)),
                (1.6, v(4.0, 0.0, 0.0)),
            ],
        ),
        (
            BoneGroup::Wing,
            &[(0.0, v(0.0, 0.0, 10.0)), (0.8, v(0.0, 0.0, 13.0)), (1.6, v(0.0, 0.0, 10.0))],
        ),
        (
            BoneGroup::Tail,
            &[(0.0, v(2.0, 0.0, 0.0)), (0.8, v(5.0, 0.0, 0.0)), (1.6, v(2.0, 0.0, 0.0))],
        ),
    ],
};

// ---- charge: 突進（単発 1.1s）----
// 0-0.25s: 深く縮こまって翼をたたむ（溜め）
// 0.25-0.45s: 一気に前へ伸びる（打ち込み）
// 0.45s以降: 突進の伸びを保持（RepeatAnimation::Never で末尾ポーズ）
// 注意: このクリップは Charge/Bite/Swoop の3技で共用。接地したまま
// 大きく前傾すると頭ボーンが地面へめり込むため、x（前傾）は控えめにし、
// 頭は打撃後に反らせて（x負）常に地面より上に保つ。
const CHARGE_CLIP: ClipSpec = ClipSpec {
    duration: 1.1,
    looped: false,
    tracks: &[
        (
            BoneGroup::Body,
            &[
                (0.0, ZERO),
                (0.25, v(-9.0, 0.0, 0.0)),
                (0.45, v(7.0, 0.0, 0.0)),
                (0.6, v(7.0, 0.0, 0.0)),
                (1.1, v(7.0, 0.0, 0.0)),
            ],
        ),
        (
            BoneGroup::Neck,
            &[(0.0, ZERO), (0.25, v(-6.0, 0.0, 0.0)), (0.45, v(7.0, 0.0, 0.0)), (1.1, v(7.0, 0.0, 0.0))],
        ),
        // 頭は打撃の瞬間だけ軽く前に出し、保持中は反らせて地面を割らない。
        (
            BoneGroup::Head,
            &[
                (0.0, ZERO),
                (0.25, v(-4.0, 0.0, 0.0)),
                (0.45, v(2.0, 0.0, 0.0)),
                (0.7, v(-3.0, 0.0, 0.0)),
                (1.1, v(-3.0, 0.0, 0.0)),
            ],
        ),
        // 翼は溜めで大きく畳み、発勁で一気に広げる（突進の読みやすさ用）。
        (
            BoneGroup::Wing,
            &[
                (0.0, ZERO),
                (0.25, v(0.0, 0.0, -8.0)),
                (0.45, v(0.0, 0.0, 12.0)),
                (1.1, v(0.0, 0.0, 12.0)),
            ],
        ),
        (
            BoneGroup::Tail,
            &[(0.0, ZERO), (0.25, v(6.0, 0.0, 0.0)), (0.45, v(-11.0, 0.0, 0.0)), (1.1, v(-11.0, 0.0, 0.0))],
        ),
    ],
};

// ---- tail_sweep: 尻尾払い（単発 1.0s）----
// 体を片側にひねって溜め（0.25s）→ 尻尾を激しく振り回して薙ぐ（0.4s）
// → オーバーシュートで跳ね返って戻る。尻尾は3軸とも大きく振り、
// 溜め→打撃→戻りの緩急をはっきり付ける。
const TAIL_SWEEP_CLIP: ClipSpec = ClipSpec {
    duration: 1.0,
    looped: false,
    tracks: &[
        (
            BoneGroup::Body,
            &[
                (0.0, ZERO),
                (0.25, v(0.0, 14.0, 0.0)),
                (0.4, v(0.0, -20.0, 0.0)),
                (0.65, v(0.0, -10.0, 0.0)),
                (1.0, ZERO),
            ],
        ),
        (
            BoneGroup::Neck,
            &[(0.0, ZERO), (0.25, v(0.0, -7.0, 0.0)), (0.4, v(0.0, 12.0, 0.0)), (0.65, v(0.0, 5.0, 0.0)), (1.0, ZERO)],
        ),
        (
            BoneGroup::Head,
            &[(0.0, ZERO), (0.4, v(0.0, 14.0, 0.0)), (0.7, v(0.0, 6.0, 0.0)), (1.0, ZERO)],
        ),
        (
            BoneGroup::Wing,
            &[(0.0, ZERO), (0.25, v(0.0, 0.0, -6.0)), (0.4, v(0.0, 0.0, 14.0)), (0.65, v(0.0, 0.0, 9.0)), (1.0, ZERO)],
        ),
        // 尻尾：溜めで大きくねじり（x負/y正/z負）、打撃で一気に
        // 反対へ振り抜き（x正/y負/z大）、跳ね返りを挟んで収める。
        (
            BoneGroup::Tail,
            &[
                (0.0, ZERO),
                (0.25, v(-12.0, 14.0, -10.0)),
                (0.4, v(10.0, -18.0, 20.0)),
                (0.55, v(-10.0, 10.0, -14.0)),
                (0.75, v(4.0, -4.0, 6.0)),
                (1.0, ZERO),
            ],
        ),
    ],
};

// ---- recover: 隙・硬直（単発 1.2s）----
// 攻撃直後の「疲れた姿勢」（体が沈み首が垂れ翼がだらん）から
// スムーズにニュートラルへ戻る。末尾で微小なオーバーシュートを入れ、
// 「ふっ」と戻る感じを出す。
const RECOVER_CLIP: ClipSpec = ClipSpec {
    duration: 1.2,
    looped: false,
    tracks: &[
        (
            BoneGroup::Body,
            &[
                (0.0, v(-5.0, 0.0, 0.0)),
                (0.4, v(-2.0, 0.0, 0.0)),
                (0.8, v(1.0, 0.0, 0.0)),
                (1.0, ZERO),
                (1.1, v(0.5, 0.0, 0.0)),
                (1.2, ZERO),
            ],
        ),
        (
            BoneGroup::Neck,
            &[(0.0, v(5.0, 0.0, 0.0)), (0.5, v(1.0, 0.0, 0.0)), (0.9, ZERO), (1.2, ZERO)],
        ),
        (
            BoneGroup::Head,
            &[(0.0, v(-4.0, 0.0, 0.0)), (0.6, ZERO), (1.2, ZERO)],
        ),
        (
            BoneGroup::Wing,
            &[(0.0, v(0.0, 0.0, -4.0)), (0.5, v(0.0, 0.0, 2.0)), (0.9, ZERO), (1.2, ZERO)],
        ),
        (
            BoneGroup::Tail,
            &[(0.0, v(-6.0, 0.0, 0.0)), (0.5, v(-2.0, 0.0, 0.0)), (0.9, ZERO), (1.2, ZERO)],
        ),
    ],
};

// ---- stagger: 怯み（単発 0.9s）----
// 被弾などで一瞬びくんと跳ね、頭を振ってから復帰する。
const STAGGER_CLIP: ClipSpec = ClipSpec {
    duration: 0.9,
    looped: false,
    tracks: &[
        (
            BoneGroup::Body,
            &[
                (0.0, ZERO),
                (0.12, v(-9.0, 0.0, 0.0)),
                (0.3, v(-4.0, 0.0, 0.0)),
                (0.6, v(2.0, 0.0, 0.0)),
                (0.9, ZERO),
            ],
        ),
        (
            BoneGroup::Neck,
            &[(0.0, ZERO), (0.12, v(-7.0, 0.0, 0.0)), (0.3, v(-3.0, 0.0, 0.0)), (0.6, ZERO), (0.9, ZERO)],
        ),
        (
            BoneGroup::Head,
            &[
                (0.0, ZERO),
                (0.12, v(0.0, 8.0, 0.0)),
                (0.24, v(0.0, -8.0, 0.0)),
                (0.36, v(0.0, 5.0, 0.0)),
                (0.6, ZERO),
                (0.9, ZERO),
            ],
        ),
        (
            BoneGroup::Wing,
            &[(0.0, ZERO), (0.15, v(0.0, 0.0, -8.0)), (0.5, v(0.0, 0.0, 2.0)), (0.9, ZERO)],
        ),
        (
            BoneGroup::Tail,
            &[(0.0, ZERO), (0.12, v(0.0, 0.0, 8.0)), (0.4, v(0.0, 0.0, -5.0)), (0.9, ZERO)],
        ),
    ],
};

/// `DRAGON_CLIP_NAMES`（idle/telegraph/breath/charge/tail_sweep/recover/
/// stagger）と同じ順序のクリップ定義。実GLBが無い場合の代替として
/// この順でグラフノードを作る。
const CLIP_SPECS: [ClipSpec; 7] = [
    IDLE_CLIP,
    TELEGRAPH_CLIP,
    BREATH_CLIP,
    CHARGE_CLIP,
    TAIL_SWEEP_CLIP,
    RECOVER_CLIP,
    STAGGER_CLIP,
];

const _: () = assert!(
    DRAGON_CLIP_NAMES.len() == CLIP_SPECS.len(),
    "DRAGON_CLIP_NAMES と CLIP_SPECS の数が一致していること"
);

// ============================================================================
// クリップ生成（純粋ロジック）
// ============================================================================

/// ボーン1本分のバインド情報。リグ構築時に1回だけ集める。
struct BoneBinding {
    /// ソート用の名前（グループ内チェーン順の決定に使う）。
    name: Name,
    target_id: AnimationTargetId,
    /// バインドポーズのローカル回転。全キーフレームは
    /// `rest * delta` で合成するため、静止時は必ずバインド姿勢に戻る。
    rest: Quat,
    /// `.R` の翼に掛けるミラー係数（WING_R_MIRROR）。
    mirror_xz: f32,
}

/// トラックを時刻 `t` でサンプリングする（線形補間・度数）。
/// `t` はループ時は `[0, duration)` に折り返し、単発時は両端にクランプする。
fn sample_track(track: Track, t: f32, duration: f32, looped: bool) -> Vec3 {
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
    track: Track,
    spec: &ClipSpec,
    t: f32,
    chain_index: usize,
    chain_len: usize,
) -> Quat {
    let phase = chain_index as f32 * group_phase_step(group);
    let amp = chain_amplitude(group, chain_index, chain_len);
    let shifted = t - phase;
    let mut euler = sample_track(track, shifted, spec.duration, spec.looped) * amp;
    // 右側翼は x/z 成分を反転して左右対称にする（WING_R_MIRROR で調整可）。
    euler.x *= bone.mirror_xz;
    euler.z *= bone.mirror_xz;
    let delta = Quat::from_euler(
        EulerRot::XYZ,
        euler.x.to_radians(),
        euler.y.to_radians(),
        euler.z.to_radians(),
    );
    // ローカル空間でのデルタをバインド姿勢に後乗算する。
    bone.rest * delta
}

/// 1クリップ分の AnimationClip を生成して Assets に登録する。
fn build_procedural_clip(
    spec: &ClipSpec,
    groups: &HashMap<BoneGroup, Vec<BoneBinding>>,
    clips: &mut Assets<AnimationClip>,
) -> Handle<AnimationClip> {
    let mut clip = AnimationClip::default();
    clip.set_duration(spec.duration);

    for &(group, track) in spec.tracks {
        let Some(bones) = groups.get(&group) else {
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
                        bone_rotation(bone, group, track, spec, t, chain_index, bones.len()),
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
            commands.entity(player_entity).insert(AnimationPlayer::default());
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
            groups.entry(group).or_default().push(BoneBinding {
                name: name.clone(),
                target_id: AnimationTargetId::from_name(name),
                rest: transform.rotation,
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
        let mut nodes = Vec::with_capacity(CLIP_SPECS.len());
        for spec in CLIP_SPECS {
            let handle = build_procedural_clip(&spec, &groups, &mut clips);
            nodes.push(graph.add_clip(handle, 1.0, graph.root));
        }
        let [idle, telegraph, breath, charge, tail_sweep, recover, stagger] = nodes
            .try_into()
            .unwrap_or_else(|_| unreachable!("CLIP_SPECS と nodes の長さは一致する"));

        commands.insert_resource(DragonAnimations {
            graph: AnimationGraphHandle(graphs.add(graph)),
            idle: Some(idle),
            telegraph: Some(telegraph),
            breath: Some(breath),
            charge: Some(charge),
            tail_sweep: Some(tail_sweep),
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
        assert_eq!(bone_group("shoulder.R"), Some(BoneGroup::Wing));
        assert_eq!(bone_group("Root"), None);
        assert_eq!(bone_group("UpperLeg.001.L"), None);
        assert_eq!(bone_group("UpperFinger.003.R"), None);
    }

    #[test]
    fn sample_track_interpolates_and_clamps() {
        const TRACK: Track = &[(0.0, v(0.0, 0.0, 0.0)), (1.0, v(10.0, 0.0, 0.0))];
        let track = TRACK;
        assert_eq!(sample_track(track, 0.5, 1.0, false), v(5.0, 0.0, 0.0));
        assert_eq!(sample_track(track, -1.0, 1.0, false), ZERO);
        assert_eq!(sample_track(track, 2.0, 1.0, false), v(10.0, 0.0, 0.0));
        // ループ時は duration で折り返す。
        assert_eq!(sample_track(track, 1.5, 1.0, true), v(5.0, 0.0, 0.0));
    }

    #[test]
    fn clip_specs_cover_all_clip_names() {
        assert_eq!(CLIP_SPECS.len(), DRAGON_CLIP_NAMES.len());
        // 全スペックが少なくとも1グループのトラックを持つ。
        for spec in CLIP_SPECS {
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
                breath: None,
                charge: None,
                tail_sweep: None,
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

        // 7本のプロシージャルクリップが生成された。
        assert_eq!(world.resource::<Assets<AnimationClip>>().len(), 7);

        // 2回目の update で二重構築されない（DragonBoneRig で除外）。
        let clip_count = world.resource::<Assets<AnimationClip>>().len();
        app.update();
        assert_eq!(
            app.world().resource::<Assets<AnimationClip>>().len(),
            clip_count
        );
    }
}
