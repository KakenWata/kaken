use bevy::prelude::*;

// ============================================================================
// ゲームプレイ用コンポーネント
// ============================================================================

#[derive(Component)]
pub(crate) struct GameplayEntity;

#[derive(Component)]
pub struct Player;

#[derive(Component)]
pub struct LocalPlayer;

/// プレイヤーの「意図した」水平方向の移動速度（物理衝突前の入力由来）。
/// 壁に押し付けられるとソルバーが LinearVelocity を殺すため、
/// ステップアップ等の前方プローブはこちらから移動方向を取る。
#[derive(Component, Default)]
pub struct PlayerMoveIntent(pub Vec2);

/// ジャンプ入力のコヨーテタイムと入力バッファ。
/// 段差の縁や段差降りの段境界で接地レイが一瞬外れても
/// ジャンプが途切れないようにする。
#[derive(Component, Default)]
pub struct PlayerJumpState {
    /// 最後に接地を確認した時点からの猶予残り時間（秒）。
    pub coyote: f32,
    /// ジャンプ入力のバッファ残り時間（秒）。
    pub buffer: f32,
}

/// ステップアップ登り中の目標高さ（カプセル中心のY座標）。
/// 登り中は `stabilize_grounded_vertical_motion` の接地スナップを止める。
#[derive(Component)]
pub struct PlayerStepClimb {
    pub target_y: f32,
    /// 登り開始からの経過秒。物理的に届かない目標を掴んだ場合に
    /// 永遠に登り続けて動けなくなるのを防ぐタイムアウト用。
    pub elapsed: f32,
    /// 登り開始時の水平移動意図方向。登り中に大きく方向転換したら中断する。
    pub start_dir: Vec2,
}

#[derive(Component)]
pub struct ThirdPersonCamera;

/// 空のドーム（GLBスカイボックスまたはパノラマテクスチャ球体）。
/// `follow_sky_dome` がカメラ位置に追従させる。
#[derive(Component)]
pub struct SkyDome;

#[derive(Component)]
pub struct Dragon;

#[derive(Component)]
pub struct LookAngles {
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Resource, Default)]
pub struct PauseMenuState {
    pub open: bool,
}

/// キャプチャシーケンス中にプレイヤー操作（カメラ・移動・攻撃・ガード）を
/// 無効化するロック。auto_capture / dragon_capture がアクティブな間だけ
/// 各プラグインの同期システムがフラグを立てる。スキル発動など
/// 注入されたキー入力は ButtonInput 経由なので影響を受けない。
#[derive(Resource, Default)]
pub struct CaptureInputLock {
    pub auto_capture: bool,
    pub dragon_capture: bool,
    pub parry_capture: bool,
}

impl CaptureInputLock {
    pub fn is_locked(&self) -> bool {
        self.auto_capture || self.dragon_capture || self.parry_capture
    }
}

/// キャプチャシーケンス中の移動入力ドライブ。
/// `CaptureInputLock` で通常のキー入力が無効化されている間、
/// auto_capture が歩行/走行/ジャンプの検証用入力を `player_move` へ
/// 直接供給するために使う。`active` が false の間は何も影響しない。
#[derive(Resource, Default)]
pub struct CaptureMoveDrive {
    pub active: bool,
    pub forward: bool,
    pub backward: bool,
    pub left: bool,
    pub right: bool,
    pub dash: bool,
    /// 1フレームだけ立つジャンプ入力（just_pressed 相当）。
    /// `inject_move_drive` が毎フレーム pending フラグから再構成する。
    pub jump: bool,
    /// 移動速度の上書き（None なら通常の MOVE_SPEED）。
    pub speed: Option<f32>,
}

/// ポーズ時のブラー背景に使うスクリーンショットテクスチャ。
#[derive(Resource, Default)]
pub struct PauseBlurState {
    pub handle: Option<bevy::prelude::Handle<bevy::prelude::Image>>,
}

#[derive(Component)]
pub struct PauseMenuRoot;

#[derive(Component)]
pub struct PauseResumeButton;

#[derive(Component)]
pub struct PauseQuitButton;

#[derive(Component)]
pub struct PauseHomeButton;

#[derive(Component)]
pub struct PauseSettingsButton;

/// ポーズ時に表示するブラー済み背景画像レイヤー。
#[derive(Component)]
pub struct PauseBlurImage;
