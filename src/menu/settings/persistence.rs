use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

pub const SETTINGS_FILE_NAME: &str = "settings.dat";
pub const SETTINGS_RON_FILE_NAME: &str = "settings.ron";
const MAGIC: &[u8; 4] = b"KAKN";
const FORMAT_VERSION: u32 = 25;

pub const FOV_MIN: f32 = 30.0;
pub const FOV_MAX: f32 = 120.0;
pub const DEFAULT_FOV_DEGREES: f32 = 75.0;
pub const DEFAULT_MOUSE_SENSITIVITY: f32 = 0.002;
pub const MOUSE_SENSITIVITY_MIN: f32 = 0.0001;
const MOUSE_SENSITIVITY_STEP: f32 = 0.0001;
const MOUSE_SENSITIVITY_DISPLAY_SCALE: f32 = 10_000.0;
pub const VOLUME_MIN: f32 = 0.0;
pub const VOLUME_MAX: f32 = 1.0;

#[derive(Clone, Debug, PartialEq, Reflect)]
pub struct KeyBindings {
    pub forward: KeyCode,
    pub backward: KeyCode,
    pub left: KeyCode,
    pub right: KeyCode,
    pub jump: KeyCode,
    pub dash: KeyCode,
    pub skill_primary: KeyCode,
    pub skill_secondary: KeyCode,
}

impl Default for KeyBindings {
    fn default() -> Self {
        Self {
            forward: KeyCode::KeyW,
            backward: KeyCode::KeyS,
            left: KeyCode::KeyA,
            right: KeyCode::KeyD,
            jump: KeyCode::Space,
            dash: KeyCode::ShiftLeft,
            skill_primary: KeyCode::KeyQ,
            skill_secondary: KeyCode::KeyE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Reflect)]
pub enum GraphicsQuality {
    Low,
    Medium,
    High,
}

impl GraphicsQuality {
    pub fn next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Low,
        }
    }

    /// 永続化・シリアライズ用の英語ラベル。
    /// `quality_from_label` がこの文字列をパースするため、
    /// 表示用の日本語ラベルとは分離する（`display_label` 参照）。
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }

    /// 設定画面表示用の日本語ラベル。
    pub fn display_label(self) -> &'static str {
        match self {
            Self::Low => "低",
            Self::Medium => "中",
            Self::High => "高",
        }
    }

    /// すべてのカメラに適用するMSAAサンプル数。
    pub fn msaa(self) -> Msaa {
        match self {
            Self::Low => Msaa::Off,
            Self::Medium => Msaa::Sample2,
            Self::High => Msaa::Sample4,
        }
    }

    /// 各平行光源シャドウマップの解像度。
    pub fn shadow_map_size(self) -> usize {
        match self {
            Self::Low => 512,
            Self::Medium => 1024,
            Self::High => 2048,
        }
    }

    /// 平行光源ごとのカスケードシャドウマップパス数。
    pub fn cascade_count(self) -> usize {
        match self {
            Self::Low => 1,
            Self::Medium => 2,
            Self::High => 4,
        }
    }

    /// 平行光源がシャドウマップを描画するかどうか。
    pub fn shadows_enabled(self) -> bool {
        !matches!(self, Self::Low)
    }

    /// 画質に応じたアンビエント光の明るさ。
    /// 低/中/高で発色が大きく変わらないよう全プリセットで同値にする
    /// （シャドウ有無やMSAAの差は残るが、色味・明るさは揃う）。
    /// 値の微調整は Dev タブの ambient_brightness ステッパーで可能。
    pub fn ambient_brightness(self) -> f32 {
        let _ = self;
        600.0
    }

    /// 2カスケード以上のときの先頭カスケード遠端。
    /// Low(1カスケード)ではboundsに残らず復元できないため、
    /// 画質側で既定値を持つ。
    pub fn first_cascade_far_bound(self) -> f32 {
        10.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect, Serialize, Deserialize)]
pub enum DragonFlameMethod {
    #[default]
    LayeredShader,
    HanabiParticles,
    HybridCards,
    BakedGlb,
    Flipbook,
    PackedTexture,
    VolumeRaymarch,
    /// New Hero Core fire: procedural/VAT WGSL fire cards
    /// (`src/vfx`, attached to the moving fire blast).
    StylizedVat,
}

impl DragonFlameMethod {
    pub fn next(self) -> Self {
        match self {
            Self::LayeredShader => Self::HanabiParticles,
            Self::HanabiParticles => Self::HybridCards,
            Self::HybridCards => Self::BakedGlb,
            Self::BakedGlb => Self::Flipbook,
            Self::Flipbook => Self::PackedTexture,
            Self::PackedTexture => Self::VolumeRaymarch,
            Self::VolumeRaymarch => Self::StylizedVat,
            Self::StylizedVat => Self::LayeredShader,
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::LayeredShader => "レイヤーシェーダー",
            Self::HanabiParticles => "Hanabiパーティクル",
            Self::HybridCards => "ハイブリッド・カード",
            Self::BakedGlb => "ベイク済みGLB",
            Self::Flipbook => "Blenderフリップブック",
            Self::PackedTexture => "パックドテクスチャ",
            Self::VolumeRaymarch => "ボリュームレイマーチ",
            Self::StylizedVat => "スタイライズドVAT炎",
        }
    }

    /// 全方式の一覧（インデックス = serialize byte value と一致）。
    pub const ALL: [Self; 8] = [
        Self::LayeredShader,
        Self::HanabiParticles,
        Self::HybridCards,
        Self::BakedGlb,
        Self::Flipbook,
        Self::PackedTexture,
        Self::VolumeRaymarch,
        Self::StylizedVat,
    ];

    /// `KAKEN_FLAME_METHOD` 用の名前またはインデックスから復元する。
    /// 受け付ける名前は小文字化した英字の連結（例: `stylizedvat`,
    /// `volume-raymarch`, `volume_raymarch`）。
    pub fn from_env_name(value: &str) -> Option<Self> {
        let normalized = value
            .trim()
            .to_ascii_lowercase()
            .replace(['-', '_', ' '], "");
        if normalized.is_empty() {
            return None;
        }
        if let Ok(index) = normalized.parse::<usize>() {
            return Self::ALL.get(index).copied();
        }
        Self::ALL
            .iter()
            .copied()
            .find(|method| format!("{:?}", method).to_ascii_lowercase() == normalized)
    }
}

/// `KAKEN_FLAME_METHOD` 環境変数で `dragon_flame_method` を上書きする。
/// 炎方式の比較キャプチャ（`KAKEN_DRAGON_CAPTURE` 併用）や検証用。
/// 未設定・不正値のときは settings.ron/dat の値をそのまま使う。
pub fn apply_flame_method_env_override(settings: &mut GameSettings) {
    let Some(raw) = std::env::var_os("KAKEN_FLAME_METHOD") else {
        return;
    };
    let value = raw.to_string_lossy();
    match DragonFlameMethod::from_env_name(&value) {
        Some(method) => {
            info!(
                "KAKEN_FLAME_METHOD={} → {}",
                value.trim(),
                method.display_label()
            );
            settings.dragon_flame_method = method;
        }
        None => {
            warn!(
                "KAKEN_FLAME_METHOD={} は不正な値です（0-7 または方式名を指定）",
                value.trim()
            );
        }
    }
}

/// `KAKEN_FX_PARTICLES` 環境変数で `fx_hit_particles_enabled` を上書きする。
/// settings.ron でパーティクルを切っていても比較キャプチャで
/// 火の粉レイヤーを確認できるようにするための検証用スイッチ。
/// `1`/`on`/`true` で有効、`0`/`off`/`false` で無効。未設定・不正値はそのまま。
pub fn apply_fx_particles_env_override(settings: &mut GameSettings) {
    let Some(raw) = std::env::var_os("KAKEN_FX_PARTICLES") else {
        return;
    };
    let value = raw.to_string_lossy().trim().to_ascii_lowercase();
    let enabled = match value.as_str() {
        "1" | "on" | "true" | "yes" => Some(true),
        "0" | "off" | "false" | "no" => Some(false),
        _ => None,
    };
    match enabled {
        Some(enabled) => {
            info!("KAKEN_FX_PARTICLES={} → {}", value, enabled);
            settings.fx_hit_particles_enabled = enabled;
        }
        None => warn!("KAKEN_FX_PARTICLES={} は不正な値です（1/0 を指定）", value),
    }
}

/// `KAKEN_FX_PARRY` 環境変数で `fx_parry_effect_enabled` を上書きする。
/// settings.ron でパリィ演出を切っていても検証キャプチャで
/// パリィVFXを確認できるようにするための検証用スイッチ。
/// `1`/`on`/`true` で有効、`0`/`off`/`false` で無効。未設定・不正値はそのまま。
pub fn apply_fx_parry_env_override(settings: &mut GameSettings) {
    let Some(raw) = std::env::var_os("KAKEN_FX_PARRY") else {
        return;
    };
    let value = raw.to_string_lossy().trim().to_ascii_lowercase();
    let enabled = match value.as_str() {
        "1" | "on" | "true" | "yes" => Some(true),
        "0" | "off" | "false" | "no" => Some(false),
        _ => None,
    };
    match enabled {
        Some(enabled) => {
            info!("KAKEN_FX_PARRY={} → {}", value, enabled);
            settings.fx_parry_effect_enabled = enabled;
        }
        None => warn!("KAKEN_FX_PARRY={} は不正な値です（1/0 を指定）", value),
    }
}

#[derive(Resource, Clone, Debug, PartialEq, Reflect)]
pub struct GameSettings {
    pub show_fps: bool,
    pub show_cooldown_debug: bool,
    pub show_player_position: bool,
    pub show_terrain_colors: bool,
    pub show_ik_debug: bool,
    pub show_ray_debug: bool,
    pub show_collider_debug: bool,
    pub fov_degrees: f32,
    pub fullscreen: bool,
    pub mouse_sensitivity: f32,
    pub master_volume: f32,
    pub bgm_volume: f32,
    pub sfx_volume: f32,
    pub sound_enabled: bool,
    pub graphics_quality: GraphicsQuality,
    pub dragon_flame_method: DragonFlameMethod,
    pub key_bindings: KeyBindings,
    /// KAKEN_DEBUG_MOVE=1 相当の移動デバッグログ。
    pub debug_move_log: bool,
    /// KAKEN_DEBUG_STEP_UP=1 相当のステップ登り/接地安定化ログ。
    pub debug_step_up_log: bool,
    /// bevy-inspector-egui のワールドインスペクタ表示。
    pub show_inspector: bool,
    /// move_and_slide の接触点・法線ギズモ。
    pub show_contact_debug: bool,
    /// プレイヤー速度ベクトルのギズモ表示。
    pub show_velocity_debug: bool,
    /// FPS オーバーレイに直近フレームレートのグラフを表示。
    pub show_fps_graph: bool,
    /// CPU/FPS/GPU/メモリのパフォーマンスオーバーレイを表示。
    pub show_perf_overlay: bool,
    /// ドラゴンの現在の行動（状態・技・タイマー）を右上に表示するデバッグ。
    pub show_dragon_debug: bool,
    /// 現在の日時を右上に表示するデバッグ。
    pub show_datetime_debug: bool,
    /// HPバーに現在値/最大値の数値を表示する。
    pub show_hp_numbers: bool,
    /// カメラの Bloom ポストプロセス。
    pub bloom_enabled: bool,
    /// カメラの SSAO (ScreenSpaceAmbientOcclusion)。
    pub ssao_enabled: bool,
    /// ColorGrading のポスト彩度。1.0 が標準、>1 で色が濃くなる。
    pub color_strength: f32,
    /// 環境音(草原の環境音など)の音量。
    pub ambient_volume: f32,
    /// 画面端を暗くするヴィネット。
    pub vignette_enabled: bool,
    /// 被弾・高速移動時の色収差。
    pub chromatic_aberration_enabled: bool,
    /// MotionVectorPrepass を使うモーションブラー。
    pub motion_blur_enabled: bool,
    /// 被写界深度(前後のぼかし)。
    pub depth_of_field_enabled: bool,
    /// ヒット時のヒットストップ（一瞬の時間停止）。
    pub fx_hitstop_enabled: bool,
    /// 画面シェイク。
    pub fx_screen_shake_enabled: bool,
    /// 被弾時のフラッシュ/スケールパルス。
    pub fx_hit_flash_enabled: bool,
    /// ヒットパーティクル。
    pub fx_hit_particles_enabled: bool,
    /// パリィ成功時の専用演出強化。
    pub fx_parry_effect_enabled: bool,
    /// 着地時のリング状砂煙エフェクト。
    pub fx_landing_enabled: bool,
    /// メッシュパーティクル（破片バースト等）。
    pub fx_mesh_particles_enabled: bool,
    /// ポーズメニュー表示中にBGMをミュートする。
    pub bgm_pause_enabled: bool,
    /// コンバット状態・アニメーション・入力バッファの診断HUDを右上に表示。
    pub show_combat_debug: bool,
    /// 通常移動中に剣を背中へ収納する。攻撃・詠唱・パリィ中は抜刀する。
    pub sword_back_sheath: bool,
    /// 通常攻撃アニメーション中に左クリックを離すと攻撃をキャンセルする（開発設定・既定ON）
    pub attack_cancel_on_release: bool,
    /// プレイヤーのメッシュごとに固有色を割り当てるデバッグ表示（既定OFF）
    pub player_colorful_meshes: bool,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            show_fps: false,
            show_cooldown_debug: false,
            show_player_position: false,
            show_terrain_colors: false,
            show_ik_debug: false,
            show_ray_debug: false,
            show_collider_debug: false,
            fov_degrees: DEFAULT_FOV_DEGREES,
            fullscreen: false,
            mouse_sensitivity: DEFAULT_MOUSE_SENSITIVITY,
            master_volume: 1.0,
            bgm_volume: 1.0,
            sfx_volume: 1.0,
            sound_enabled: true,
            graphics_quality: GraphicsQuality::High,
            dragon_flame_method: DragonFlameMethod::default(),
            key_bindings: KeyBindings::default(),
            debug_move_log: false,
            debug_step_up_log: false,
            show_inspector: false,
            show_contact_debug: false,
            show_velocity_debug: false,
            show_fps_graph: false,
            show_perf_overlay: false,
            show_dragon_debug: false,
            show_datetime_debug: false,
            show_hp_numbers: true,
            bloom_enabled: true,
            ssao_enabled: false,
            color_strength: 1.0,
            ambient_volume: 1.0,
            vignette_enabled: true,
            chromatic_aberration_enabled: false,
            motion_blur_enabled: false,
            depth_of_field_enabled: false,
            fx_hitstop_enabled: true,
            fx_screen_shake_enabled: true,
            fx_hit_flash_enabled: true,
            fx_hit_particles_enabled: true,
            fx_parry_effect_enabled: true,
            fx_landing_enabled: true,
            fx_mesh_particles_enabled: true,
            bgm_pause_enabled: true,
            show_combat_debug: false,
            sword_back_sheath: true,
            attack_cancel_on_release: true,
            player_colorful_meshes: false,
        }
    }
}

impl GameSettings {
    pub fn reset_to_defaults(&mut self) {
        *self = Self::default();
    }

    pub fn sanitized_mouse_sensitivity(&self) -> f32 {
        sanitize_mouse_sensitivity(self.mouse_sensitivity)
    }

    pub fn mouse_sensitivity_display_value(&self) -> u32 {
        (self.sanitized_mouse_sensitivity() * MOUSE_SENSITIVITY_DISPLAY_SCALE).round() as u32
    }

    pub fn sanitized_fov_radians(&self) -> f32 {
        sanitize_fov_degrees(self.fov_degrees).to_radians()
    }
}

pub fn sanitize_mouse_sensitivity(value: f32) -> f32 {
    if value.is_finite() && value >= MOUSE_SENSITIVITY_MIN {
        value
    } else {
        DEFAULT_MOUSE_SENSITIVITY
    }
}

pub fn adjust_mouse_sensitivity(value: f32, increase: bool) -> f32 {
    let value = sanitize_mouse_sensitivity(value);
    if increase {
        value + MOUSE_SENSITIVITY_STEP
    } else {
        (value - MOUSE_SENSITIVITY_STEP).max(MOUSE_SENSITIVITY_MIN)
    }
}

pub fn sanitize_fov_degrees(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(FOV_MIN, FOV_MAX)
    } else {
        DEFAULT_FOV_DEGREES
    }
}

pub fn sanitize_volume(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(VOLUME_MIN, VOLUME_MAX)
    } else {
        1.0
    }
}

/// 色の濃さ(ColorGrading post_saturation)の有効範囲。
pub const COLOR_STRENGTH_MIN: f32 = 0.0;
pub const COLOR_STRENGTH_MAX: f32 = 2.0;

pub fn sanitize_color_strength(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(COLOR_STRENGTH_MIN, COLOR_STRENGTH_MAX)
    } else {
        1.0
    }
}

pub fn settings_file_path() -> PathBuf {
    PathBuf::from(SETTINGS_FILE_NAME)
}

pub fn settings_ron_file_path() -> PathBuf {
    PathBuf::from(SETTINGS_RON_FILE_NAME)
}

pub fn default_true() -> bool {
    true
}

fn load_settings_from_path(path: &Path) -> GameSettings {
    match fs::File::open(path) {
        Ok(mut file) => {
            let mut bytes = Vec::new();
            if file.read_to_end(&mut bytes).is_err() {
                return GameSettings::default();
            }
            deserialize_settings(&bytes).unwrap_or_default()
        }
        Err(_) => GameSettings::default(),
    }
}

/// settings.ron(人間が編集できるテキスト形式)を優先し、
/// 無い/壊れている場合はバイナリ settings.dat にフォールバックする。
pub fn load_settings() -> GameSettings {
    if let Ok(text) = fs::read_to_string(settings_ron_file_path()) {
        if let Some(settings) = settings_from_ron(&text) {
            return settings;
        }
    }
    load_settings_from_path(&settings_file_path())
}

pub fn save_settings(settings: &GameSettings) -> io::Result<()> {
    let bytes = serialize_settings(settings);
    let mut file = fs::File::create(settings_file_path())?;
    file.write_all(&bytes)?;
    // テキスト版はベストエフォート。失敗してもバイナリ保存は成功扱い。
    if let Ok(text) = settings_to_ron(settings) {
        let _ = fs::write(settings_ron_file_path(), text);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// settings.ron(テキスト形式)
//
// GameSettings を人間が編集できる RON 形式で読み書きする。
// 全フィールドに serde(default) を付けているため、将来フィールドが
// 増えても古いファイルは不足分がデフォルト値で読み込める。
// KeyCode は名前文字列、GraphicsQuality は "Low"/"Medium"/"High"。
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct SettingsFileRepr {
    show_fps: bool,
    show_cooldown_debug: bool,
    show_player_position: bool,
    show_terrain_colors: bool,
    show_ik_debug: bool,
    show_ray_debug: bool,
    show_collider_debug: bool,
    fov_degrees: f32,
    fullscreen: bool,
    mouse_sensitivity: f32,
    master_volume: f32,
    bgm_volume: f32,
    sfx_volume: f32,
    ambient_volume: f32,
    sound_enabled: bool,
    graphics_quality: String,
    dragon_flame_method: DragonFlameMethod,
    key_bindings: KeyBindingsRepr,
    debug_move_log: bool,
    debug_step_up_log: bool,
    show_inspector: bool,
    show_contact_debug: bool,
    show_velocity_debug: bool,
    show_fps_graph: bool,
    show_perf_overlay: bool,
    show_dragon_debug: bool,
    show_datetime_debug: bool,
    show_hp_numbers: bool,
    bloom_enabled: bool,
    ssao_enabled: bool,
    color_strength: f32,
    vignette_enabled: bool,
    chromatic_aberration_enabled: bool,
    motion_blur_enabled: bool,
    depth_of_field_enabled: bool,
    fx_hitstop_enabled: bool,
    fx_screen_shake_enabled: bool,
    fx_hit_flash_enabled: bool,
    fx_hit_particles_enabled: bool,
    fx_parry_effect_enabled: bool,
    fx_landing_enabled: bool,
    fx_mesh_particles_enabled: bool,
    bgm_pause_enabled: bool,
    show_combat_debug: bool,
    sword_back_sheath: bool,
    #[serde(default = "default_true")]
    attack_cancel_on_release: bool,
    player_colorful_meshes: bool,
}

impl Default for SettingsFileRepr {
    fn default() -> Self {
        let settings = GameSettings::default();
        Self {
            show_fps: settings.show_fps,
            show_cooldown_debug: settings.show_cooldown_debug,
            show_player_position: settings.show_player_position,
            show_terrain_colors: settings.show_terrain_colors,
            show_ik_debug: settings.show_ik_debug,
            show_ray_debug: settings.show_ray_debug,
            show_collider_debug: settings.show_collider_debug,
            fov_degrees: settings.fov_degrees,
            fullscreen: settings.fullscreen,
            mouse_sensitivity: settings.mouse_sensitivity,
            master_volume: settings.master_volume,
            bgm_volume: settings.bgm_volume,
            sfx_volume: settings.sfx_volume,
            ambient_volume: settings.ambient_volume,
            sound_enabled: settings.sound_enabled,
            graphics_quality: settings.graphics_quality.label().to_string(),
            dragon_flame_method: settings.dragon_flame_method,
            key_bindings: KeyBindingsRepr::from(&settings.key_bindings),
            debug_move_log: settings.debug_move_log,
            debug_step_up_log: settings.debug_step_up_log,
            show_inspector: settings.show_inspector,
            show_contact_debug: settings.show_contact_debug,
            show_velocity_debug: settings.show_velocity_debug,
            show_fps_graph: settings.show_fps_graph,
            show_perf_overlay: settings.show_perf_overlay,
            show_dragon_debug: settings.show_dragon_debug,
            show_datetime_debug: settings.show_datetime_debug,
            bloom_enabled: settings.bloom_enabled,
            ssao_enabled: settings.ssao_enabled,
            color_strength: settings.color_strength,
            vignette_enabled: settings.vignette_enabled,
            chromatic_aberration_enabled: settings.chromatic_aberration_enabled,
            motion_blur_enabled: settings.motion_blur_enabled,
            depth_of_field_enabled: settings.depth_of_field_enabled,
            fx_hitstop_enabled: settings.fx_hitstop_enabled,
            fx_screen_shake_enabled: settings.fx_screen_shake_enabled,
            fx_hit_flash_enabled: settings.fx_hit_flash_enabled,
            fx_hit_particles_enabled: settings.fx_hit_particles_enabled,
            fx_parry_effect_enabled: settings.fx_parry_effect_enabled,
            fx_landing_enabled: settings.fx_landing_enabled,
            fx_mesh_particles_enabled: settings.fx_mesh_particles_enabled,
            bgm_pause_enabled: settings.bgm_pause_enabled,
            show_hp_numbers: settings.show_hp_numbers,
            show_combat_debug: settings.show_combat_debug,
            sword_back_sheath: settings.sword_back_sheath,
            attack_cancel_on_release: settings.attack_cancel_on_release,
            player_colorful_meshes: settings.player_colorful_meshes,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct KeyBindingsRepr {
    forward: String,
    backward: String,
    left: String,
    right: String,
    jump: String,
    dash: String,
    skill_primary: String,
    skill_secondary: String,
}

impl Default for KeyBindingsRepr {
    fn default() -> Self {
        Self::from(&KeyBindings::default())
    }
}

impl From<&KeyBindings> for KeyBindingsRepr {
    fn from(bindings: &KeyBindings) -> Self {
        Self {
            forward: key_code_to_name(bindings.forward).to_string(),
            backward: key_code_to_name(bindings.backward).to_string(),
            left: key_code_to_name(bindings.left).to_string(),
            right: key_code_to_name(bindings.right).to_string(),
            jump: key_code_to_name(bindings.jump).to_string(),
            dash: key_code_to_name(bindings.dash).to_string(),
            skill_primary: key_code_to_name(bindings.skill_primary).to_string(),
            skill_secondary: key_code_to_name(bindings.skill_secondary).to_string(),
        }
    }
}

fn quality_from_label(label: &str, fallback: GraphicsQuality) -> GraphicsQuality {
    match label {
        "Low" | "低" => GraphicsQuality::Low,
        "Medium" | "中" => GraphicsQuality::Medium,
        "High" | "高" => GraphicsQuality::High,
        _ => fallback,
    }
}

fn key_from_name(name: &str, fallback: KeyCode) -> KeyCode {
    name_to_key_code(name).unwrap_or(fallback)
}

impl From<SettingsFileRepr> for GameSettings {
    fn from(repr: SettingsFileRepr) -> Self {
        let defaults = GameSettings::default();
        let bindings = repr.key_bindings;
        let default_bindings = KeyBindings::default();
        GameSettings {
            show_fps: repr.show_fps,
            show_cooldown_debug: repr.show_cooldown_debug,
            show_player_position: repr.show_player_position,
            show_terrain_colors: repr.show_terrain_colors,
            show_ik_debug: repr.show_ik_debug,
            show_ray_debug: repr.show_ray_debug,
            show_collider_debug: repr.show_collider_debug,
            fov_degrees: sanitize_fov_degrees(repr.fov_degrees),
            fullscreen: repr.fullscreen,
            mouse_sensitivity: sanitize_mouse_sensitivity(repr.mouse_sensitivity),
            master_volume: sanitize_volume(repr.master_volume),
            bgm_volume: sanitize_volume(repr.bgm_volume),
            sfx_volume: sanitize_volume(repr.sfx_volume),
            ambient_volume: sanitize_volume(repr.ambient_volume),
            sound_enabled: repr.sound_enabled,
            graphics_quality: quality_from_label(&repr.graphics_quality, defaults.graphics_quality),
            dragon_flame_method: repr.dragon_flame_method,
            key_bindings: KeyBindings {
                forward: key_from_name(&bindings.forward, default_bindings.forward),
                backward: key_from_name(&bindings.backward, default_bindings.backward),
                left: key_from_name(&bindings.left, default_bindings.left),
                right: key_from_name(&bindings.right, default_bindings.right),
                jump: key_from_name(&bindings.jump, default_bindings.jump),
                dash: key_from_name(&bindings.dash, default_bindings.dash),
                skill_primary: key_from_name(
                    &bindings.skill_primary,
                    default_bindings.skill_primary,
                ),
                skill_secondary: key_from_name(
                    &bindings.skill_secondary,
                    default_bindings.skill_secondary,
                ),
            },
            debug_move_log: repr.debug_move_log,
            debug_step_up_log: repr.debug_step_up_log,
            show_inspector: repr.show_inspector,
            show_contact_debug: repr.show_contact_debug,
            show_velocity_debug: repr.show_velocity_debug,
            show_fps_graph: repr.show_fps_graph,
            show_perf_overlay: repr.show_perf_overlay,
            show_dragon_debug: repr.show_dragon_debug,
            show_datetime_debug: repr.show_datetime_debug,
            show_hp_numbers: repr.show_hp_numbers,
            bloom_enabled: repr.bloom_enabled,
            ssao_enabled: repr.ssao_enabled,
            color_strength: sanitize_color_strength(repr.color_strength),
            vignette_enabled: repr.vignette_enabled,
            chromatic_aberration_enabled: repr.chromatic_aberration_enabled,
            motion_blur_enabled: repr.motion_blur_enabled,
            depth_of_field_enabled: repr.depth_of_field_enabled,
            fx_hitstop_enabled: repr.fx_hitstop_enabled,
            fx_screen_shake_enabled: repr.fx_screen_shake_enabled,
            fx_hit_flash_enabled: repr.fx_hit_flash_enabled,
            fx_hit_particles_enabled: repr.fx_hit_particles_enabled,
            fx_parry_effect_enabled: repr.fx_parry_effect_enabled,
            fx_landing_enabled: repr.fx_landing_enabled,
            fx_mesh_particles_enabled: repr.fx_mesh_particles_enabled,
            bgm_pause_enabled: repr.bgm_pause_enabled,
            show_combat_debug: repr.show_combat_debug,
            sword_back_sheath: repr.sword_back_sheath,
            attack_cancel_on_release: repr.attack_cancel_on_release,
            player_colorful_meshes: repr.player_colorful_meshes,
        }
    }
}

impl From<&GameSettings> for SettingsFileRepr {
    fn from(settings: &GameSettings) -> Self {
        Self {
            show_fps: settings.show_fps,
            show_cooldown_debug: settings.show_cooldown_debug,
            show_player_position: settings.show_player_position,
            show_terrain_colors: settings.show_terrain_colors,
            show_ik_debug: settings.show_ik_debug,
            show_ray_debug: settings.show_ray_debug,
            show_collider_debug: settings.show_collider_debug,
            fov_degrees: sanitize_fov_degrees(settings.fov_degrees),
            fullscreen: settings.fullscreen,
            mouse_sensitivity: sanitize_mouse_sensitivity(settings.mouse_sensitivity),
            master_volume: sanitize_volume(settings.master_volume),
            bgm_volume: sanitize_volume(settings.bgm_volume),
            sfx_volume: sanitize_volume(settings.sfx_volume),
            ambient_volume: sanitize_volume(settings.ambient_volume),
            sound_enabled: settings.sound_enabled,
            graphics_quality: settings.graphics_quality.label().to_string(),
            dragon_flame_method: settings.dragon_flame_method,
            key_bindings: KeyBindingsRepr::from(&settings.key_bindings),
            debug_move_log: settings.debug_move_log,
            debug_step_up_log: settings.debug_step_up_log,
            show_inspector: settings.show_inspector,
            show_contact_debug: settings.show_contact_debug,
            show_velocity_debug: settings.show_velocity_debug,
            show_fps_graph: settings.show_fps_graph,
            show_perf_overlay: settings.show_perf_overlay,
            show_dragon_debug: settings.show_dragon_debug,
            show_datetime_debug: settings.show_datetime_debug,
            bloom_enabled: settings.bloom_enabled,
            ssao_enabled: settings.ssao_enabled,
            color_strength: sanitize_color_strength(settings.color_strength),
            vignette_enabled: settings.vignette_enabled,
            chromatic_aberration_enabled: settings.chromatic_aberration_enabled,
            motion_blur_enabled: settings.motion_blur_enabled,
            depth_of_field_enabled: settings.depth_of_field_enabled,
            fx_hitstop_enabled: settings.fx_hitstop_enabled,
            fx_screen_shake_enabled: settings.fx_screen_shake_enabled,
            fx_hit_flash_enabled: settings.fx_hit_flash_enabled,
            fx_hit_particles_enabled: settings.fx_hit_particles_enabled,
            fx_parry_effect_enabled: settings.fx_parry_effect_enabled,
            fx_landing_enabled: settings.fx_landing_enabled,
            fx_mesh_particles_enabled: settings.fx_mesh_particles_enabled,
            bgm_pause_enabled: settings.bgm_pause_enabled,
            show_hp_numbers: settings.show_hp_numbers,
            show_combat_debug: settings.show_combat_debug,
            sword_back_sheath: settings.sword_back_sheath,
            attack_cancel_on_release: settings.attack_cancel_on_release,
            player_colorful_meshes: settings.player_colorful_meshes,
        }
    }
}

/// GameSettings を RON テキストにシリアライズする。
pub fn settings_to_ron(settings: &GameSettings) -> Result<String, ron::Error> {
    let repr = SettingsFileRepr::from(settings);
    ron::ser::to_string_pretty(&repr, ron::ser::PrettyConfig::default())
}

/// RON テキストを GameSettings にデシリアライズする。
/// パース失敗時は None。数値はサニタイズ済みの値になる。
pub fn settings_from_ron(text: &str) -> Option<GameSettings> {
    let repr: SettingsFileRepr = ron::de::from_str(text).ok()?;
    Some(GameSettings::from(repr))
}

pub fn serialize_settings(settings: &GameSettings) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(MAGIC);
    write_u32(&mut bytes, FORMAT_VERSION);
    bytes.push(u8::from(settings.show_fps));
    bytes.push(u8::from(settings.show_cooldown_debug));
    bytes.push(u8::from(settings.show_player_position));
    bytes.push(u8::from(settings.show_terrain_colors));
    write_f32(&mut bytes, sanitize_fov_degrees(settings.fov_degrees));
    bytes.push(u8::from(settings.fullscreen));
    write_f32(
        &mut bytes,
        sanitize_mouse_sensitivity(settings.mouse_sensitivity),
    );
    write_f32(&mut bytes, sanitize_volume(settings.master_volume));
    write_f32(&mut bytes, sanitize_volume(settings.bgm_volume));
    write_f32(&mut bytes, sanitize_volume(settings.sfx_volume));
    bytes.push(u8::from(settings.sound_enabled));
    write_key_binding(&mut bytes, settings.key_bindings.forward);
    write_key_binding(&mut bytes, settings.key_bindings.backward);
    write_key_binding(&mut bytes, settings.key_bindings.left);
    write_key_binding(&mut bytes, settings.key_bindings.right);
    write_key_binding(&mut bytes, settings.key_bindings.jump);
    write_key_binding(&mut bytes, settings.key_bindings.dash);
    write_key_binding(&mut bytes, settings.key_bindings.skill_primary);
    write_key_binding(&mut bytes, settings.key_bindings.skill_secondary);
    bytes.push(u8::from(settings.show_ik_debug));
    bytes.push(u8::from(settings.show_ray_debug));
    bytes.push(settings.graphics_quality as u8);
    bytes.push(u8::from(settings.show_collider_debug));
    bytes.push(u8::from(settings.debug_move_log));
    bytes.push(u8::from(settings.debug_step_up_log));
    bytes.push(u8::from(settings.show_inspector));
    bytes.push(u8::from(settings.show_contact_debug));
    bytes.push(u8::from(settings.show_velocity_debug));
    bytes.push(u8::from(settings.show_fps_graph));
    bytes.push(u8::from(settings.bloom_enabled));
    bytes.push(u8::from(settings.ssao_enabled));
    write_f32(&mut bytes, sanitize_color_strength(settings.color_strength));
    write_f32(&mut bytes, sanitize_volume(settings.ambient_volume));
    bytes.push(u8::from(settings.vignette_enabled));
    bytes.push(u8::from(settings.chromatic_aberration_enabled));
    bytes.push(u8::from(settings.motion_blur_enabled));
    bytes.push(u8::from(settings.depth_of_field_enabled));
    bytes.push(u8::from(settings.show_perf_overlay));
    bytes.push(u8::from(settings.fx_hitstop_enabled));
    bytes.push(u8::from(settings.fx_screen_shake_enabled));
    bytes.push(u8::from(settings.fx_hit_flash_enabled));
    bytes.push(u8::from(settings.fx_hit_particles_enabled));
    bytes.push(u8::from(settings.fx_parry_effect_enabled));
    bytes.push(u8::from(settings.bgm_pause_enabled));
    bytes.push(u8::from(settings.fx_landing_enabled));
    bytes.push(u8::from(settings.fx_mesh_particles_enabled));
    // v16: ドラゴン行動デバッグ表示。末尾に追加して旧版との互換を保つ。
    bytes.push(u8::from(settings.show_dragon_debug));
    // v17: HP数値表示。末尾に追加して旧版との互換を保つ。
    bytes.push(u8::from(settings.show_hp_numbers));
    // v18: 日時デバッグ表示。末尾に追加して旧版との互換を保つ。
    bytes.push(u8::from(settings.show_datetime_debug));
    // v19: ドラゴン炎の実装方式。末尾に追加して旧版との互換を保つ。
    // v20-v22: 炎方式の選択肢を追加。
    bytes.push(match settings.dragon_flame_method {
        DragonFlameMethod::LayeredShader => 0,
        DragonFlameMethod::HanabiParticles => 1,
        DragonFlameMethod::BakedGlb => 2,
        DragonFlameMethod::HybridCards => 3,
        DragonFlameMethod::Flipbook => 4,
        DragonFlameMethod::PackedTexture => 5,
        DragonFlameMethod::VolumeRaymarch => 6,
        DragonFlameMethod::StylizedVat => 7,
    });
    // v23: コンバットデバッグHUD。末尾に追加して旧版との互換を保つ。
    bytes.push(u8::from(settings.show_combat_debug));
    // v24: 移動中の背中収納。末尾に追加して旧版との互換を保つ。
    bytes.push(u8::from(settings.sword_back_sheath));
    // v25: プレイヤーメッシュのカラフル表示。末尾に追加して旧版との互換を保つ。
    bytes.push(u8::from(settings.player_colorful_meshes));
    bytes
}

pub fn deserialize_settings(bytes: &[u8]) -> Option<GameSettings> {
    let mut cursor = 0usize;
    let magic = read_exact(bytes, &mut cursor, 4)?;
    if magic != MAGIC {
        return None;
    }

    let version = read_u32(bytes, &mut cursor)?;
    if version > FORMAT_VERSION {
        return None;
    }

    let defaults = GameSettings::default();
    let show_fps = read_u8(bytes, &mut cursor).map(|v| v != 0)?;
    let show_cooldown_debug = if version >= 2 {
        read_u8(bytes, &mut cursor)
            .map(|v| v != 0)
            .unwrap_or(defaults.show_cooldown_debug)
    } else {
        defaults.show_cooldown_debug
    };
    let show_player_position = if version >= 3 {
        read_u8(bytes, &mut cursor)
            .map(|v| v != 0)
            .unwrap_or(defaults.show_player_position)
    } else {
        defaults.show_player_position
    };
    let show_terrain_colors = if version >= 4 {
        read_u8(bytes, &mut cursor)
            .map(|v| v != 0)
            .unwrap_or(defaults.show_terrain_colors)
    } else {
        defaults.show_terrain_colors
    };
    let fov_degrees = read_f32(bytes, &mut cursor)
        .map(sanitize_fov_degrees)
        .unwrap_or(defaults.fov_degrees);
    let fullscreen = read_u8(bytes, &mut cursor).map(|v| v != 0)?;
    let mouse_sensitivity = read_f32(bytes, &mut cursor)
        .map(sanitize_mouse_sensitivity)
        .unwrap_or(defaults.mouse_sensitivity);
    let master_volume = read_f32(bytes, &mut cursor)
        .map(sanitize_volume)
        .unwrap_or(defaults.master_volume);
    let bgm_volume = read_f32(bytes, &mut cursor)
        .map(sanitize_volume)
        .unwrap_or(defaults.bgm_volume);
    let sfx_volume = read_f32(bytes, &mut cursor)
        .map(sanitize_volume)
        .unwrap_or(defaults.sfx_volume);
    let sound_enabled = read_u8(bytes, &mut cursor)
        .map(|v| v != 0)
        .unwrap_or(defaults.sound_enabled);
    let key_bindings = KeyBindings {
        forward: read_key_binding(bytes, &mut cursor).unwrap_or(defaults.key_bindings.forward),
        backward: read_key_binding(bytes, &mut cursor).unwrap_or(defaults.key_bindings.backward),
        left: read_key_binding(bytes, &mut cursor).unwrap_or(defaults.key_bindings.left),
        right: read_key_binding(bytes, &mut cursor).unwrap_or(defaults.key_bindings.right),
        jump: read_key_binding(bytes, &mut cursor).unwrap_or(defaults.key_bindings.jump),
        dash: read_key_binding(bytes, &mut cursor).unwrap_or(defaults.key_bindings.dash),
        skill_primary: read_key_binding(bytes, &mut cursor)
            .unwrap_or(defaults.key_bindings.skill_primary),
        skill_secondary: read_key_binding(bytes, &mut cursor)
            .unwrap_or(defaults.key_bindings.skill_secondary),
    };
    let show_ik_debug = if version >= 5 {
        read_u8(bytes, &mut cursor)
            .map(|v| v != 0)
            .unwrap_or(defaults.show_ik_debug)
    } else {
        defaults.show_ik_debug
    };
    let show_ray_debug = if version >= 6 {
        read_u8(bytes, &mut cursor)
            .map(|v| v != 0)
            .unwrap_or(defaults.show_ray_debug)
    } else {
        defaults.show_ray_debug
    };
    let graphics_quality = if version >= 7 {
        match read_u8(bytes, &mut cursor) {
            Some(0) => GraphicsQuality::Low,
            Some(1) => GraphicsQuality::Medium,
            Some(2) => GraphicsQuality::High,
            _ => defaults.graphics_quality,
        }
    } else {
        defaults.graphics_quality
    };
    let show_collider_debug = if version >= 8 {
        read_u8(bytes, &mut cursor)
            .map(|v| v != 0)
            .unwrap_or(defaults.show_collider_debug)
    } else {
        defaults.show_collider_debug
    };
    let read_flag = |cursor: &mut usize, default: bool| {
        if version >= 9 {
            read_u8(bytes, cursor).map(|v| v != 0).unwrap_or(default)
        } else {
            default
        }
    };
    let debug_move_log = read_flag(&mut cursor, defaults.debug_move_log);
    let debug_step_up_log = read_flag(&mut cursor, defaults.debug_step_up_log);
    let show_inspector = read_flag(&mut cursor, defaults.show_inspector);
    let show_contact_debug = read_flag(&mut cursor, defaults.show_contact_debug);
    let show_velocity_debug = read_flag(&mut cursor, defaults.show_velocity_debug);
    let show_fps_graph = read_flag(&mut cursor, defaults.show_fps_graph);
    let bloom_enabled = read_flag(&mut cursor, defaults.bloom_enabled);
    let ssao_enabled = read_flag(&mut cursor, defaults.ssao_enabled);
    let color_strength = if version >= 9 {
        read_f32(bytes, &mut cursor)
            .map(sanitize_color_strength)
            .unwrap_or(defaults.color_strength)
    } else {
        defaults.color_strength
    };
    let ambient_volume = if version >= 10 {
        read_f32(bytes, &mut cursor)
            .map(sanitize_volume)
            .unwrap_or(defaults.ambient_volume)
    } else {
        defaults.ambient_volume
    };
    let read_v11_flag = |cursor: &mut usize, default: bool| {
        if version >= 11 {
            read_u8(bytes, cursor).map(|v| v != 0).unwrap_or(default)
        } else {
            default
        }
    };
    let vignette_enabled = read_v11_flag(&mut cursor, defaults.vignette_enabled);
    let chromatic_aberration_enabled =
        read_v11_flag(&mut cursor, defaults.chromatic_aberration_enabled);
    let motion_blur_enabled = read_v11_flag(&mut cursor, defaults.motion_blur_enabled);
    let depth_of_field_enabled = read_v11_flag(&mut cursor, defaults.depth_of_field_enabled);
    let show_perf_overlay = if version >= 12 {
        read_u8(bytes, &mut cursor)
            .map(|v| v != 0)
            .unwrap_or(defaults.show_perf_overlay)
    } else {
        defaults.show_perf_overlay
    };
    let read_v13_flag = |cursor: &mut usize, default: bool| {
        if version >= 13 {
            read_u8(bytes, cursor).map(|v| v != 0).unwrap_or(default)
        } else {
            default
        }
    };
    let fx_hitstop_enabled = read_v13_flag(&mut cursor, defaults.fx_hitstop_enabled);
    let fx_screen_shake_enabled = read_v13_flag(&mut cursor, defaults.fx_screen_shake_enabled);
    let fx_hit_flash_enabled = read_v13_flag(&mut cursor, defaults.fx_hit_flash_enabled);
    let fx_hit_particles_enabled = read_v13_flag(&mut cursor, defaults.fx_hit_particles_enabled);
    let fx_parry_effect_enabled = read_v13_flag(&mut cursor, defaults.fx_parry_effect_enabled);
    let bgm_pause_enabled = if version >= 14 {
        read_u8(bytes, &mut cursor)
            .map(|v| v != 0)
            .unwrap_or(defaults.bgm_pause_enabled)
    } else {
        defaults.bgm_pause_enabled
    };
    let read_v15_flag = |cursor: &mut usize, default: bool| {
        if version >= 15 {
            read_u8(bytes, cursor).map(|v| v != 0).unwrap_or(default)
        } else {
            default
        }
    };
    let fx_landing_enabled = read_v15_flag(&mut cursor, defaults.fx_landing_enabled);
    let fx_mesh_particles_enabled = read_v15_flag(&mut cursor, defaults.fx_mesh_particles_enabled);
    let show_dragon_debug = if version >= 16 {
        read_u8(bytes, &mut cursor)
            .map(|v| v != 0)
            .unwrap_or(defaults.show_dragon_debug)
    } else {
        defaults.show_dragon_debug
    };
    let show_hp_numbers = if version >= 17 {
        read_u8(bytes, &mut cursor)
            .map(|v| v != 0)
            .unwrap_or(defaults.show_hp_numbers)
    } else {
        defaults.show_hp_numbers
    };
    let show_datetime_debug = if version >= 18 {
        read_u8(bytes, &mut cursor)
            .map(|v| v != 0)
            .unwrap_or(defaults.show_datetime_debug)
    } else {
        defaults.show_datetime_debug
    };
    let dragon_flame_method = if version >= 19 {
        match read_u8(bytes, &mut cursor) {
            Some(1) => DragonFlameMethod::HanabiParticles,
            Some(2) => DragonFlameMethod::BakedGlb,
            Some(3) => DragonFlameMethod::HybridCards,
            Some(4) => DragonFlameMethod::Flipbook,
            Some(5) => DragonFlameMethod::PackedTexture,
            Some(6) => DragonFlameMethod::VolumeRaymarch,
            Some(7) => DragonFlameMethod::StylizedVat,
            _ => defaults.dragon_flame_method,
        }
    } else {
        defaults.dragon_flame_method
    };
    let show_combat_debug = if version >= 23 {
        read_u8(bytes, &mut cursor)
            .map(|v| v != 0)
            .unwrap_or(defaults.show_combat_debug)
    } else {
        defaults.show_combat_debug
    };
    let sword_back_sheath = if version >= 24 {
        read_u8(bytes, &mut cursor)
            .map(|v| v != 0)
            .unwrap_or(defaults.sword_back_sheath)
    } else {
        defaults.sword_back_sheath
    };
    let player_colorful_meshes = if version >= 25 {
        read_u8(bytes, &mut cursor)
            .map(|v| v != 0)
            .unwrap_or(defaults.player_colorful_meshes)
    } else {
        defaults.player_colorful_meshes
    };

    Some(GameSettings {
        show_fps,
        show_cooldown_debug,
        show_player_position,
        show_terrain_colors,
        show_ik_debug,
        show_ray_debug,
        show_collider_debug,
        fov_degrees,
        fullscreen,
        mouse_sensitivity,
        master_volume,
        bgm_volume,
        sfx_volume,
        sound_enabled,
        graphics_quality,
        dragon_flame_method,
        key_bindings,
        debug_move_log,
        debug_step_up_log,
        show_inspector,
        show_contact_debug,
        show_velocity_debug,
        show_fps_graph,
        bloom_enabled,
        ssao_enabled,
        color_strength,
        ambient_volume,
        vignette_enabled,
        chromatic_aberration_enabled,
        motion_blur_enabled,
        depth_of_field_enabled,
        show_perf_overlay,
        show_dragon_debug,
        show_datetime_debug,
        show_hp_numbers,
        fx_hitstop_enabled,
        fx_screen_shake_enabled,
        fx_hit_flash_enabled,
        fx_hit_particles_enabled,
        fx_parry_effect_enabled,
        fx_landing_enabled,
        fx_mesh_particles_enabled,
        bgm_pause_enabled,
        show_combat_debug,
        sword_back_sheath,
        attack_cancel_on_release: true,
        player_colorful_meshes,
    })
}
pub fn key_code_to_name(key: KeyCode) -> &'static str {
    match key {
        KeyCode::KeyA => "KeyA",
        KeyCode::KeyB => "KeyB",
        KeyCode::KeyC => "KeyC",
        KeyCode::KeyD => "KeyD",
        KeyCode::KeyE => "KeyE",
        KeyCode::KeyF => "KeyF",
        KeyCode::KeyG => "KeyG",
        KeyCode::KeyH => "KeyH",
        KeyCode::KeyI => "KeyI",
        KeyCode::KeyJ => "KeyJ",
        KeyCode::KeyK => "KeyK",
        KeyCode::KeyL => "KeyL",
        KeyCode::KeyM => "KeyM",
        KeyCode::KeyN => "KeyN",
        KeyCode::KeyO => "KeyO",
        KeyCode::KeyP => "KeyP",
        KeyCode::KeyQ => "KeyQ",
        KeyCode::KeyR => "KeyR",
        KeyCode::KeyS => "KeyS",
        KeyCode::KeyT => "KeyT",
        KeyCode::KeyU => "KeyU",
        KeyCode::KeyV => "KeyV",
        KeyCode::KeyW => "KeyW",
        KeyCode::KeyX => "KeyX",
        KeyCode::KeyY => "KeyY",
        KeyCode::KeyZ => "KeyZ",
        KeyCode::Digit0 => "Digit0",
        KeyCode::Digit1 => "Digit1",
        KeyCode::Digit2 => "Digit2",
        KeyCode::Digit3 => "Digit3",
        KeyCode::Digit4 => "Digit4",
        KeyCode::Digit5 => "Digit5",
        KeyCode::Digit6 => "Digit6",
        KeyCode::Digit7 => "Digit7",
        KeyCode::Digit8 => "Digit8",
        KeyCode::Digit9 => "Digit9",
        KeyCode::Space => "Space",
        KeyCode::ShiftLeft => "ShiftLeft",
        KeyCode::ShiftRight => "ShiftRight",
        KeyCode::ControlLeft => "ControlLeft",
        KeyCode::ControlRight => "ControlRight",
        KeyCode::AltLeft => "AltLeft",
        KeyCode::AltRight => "AltRight",
        KeyCode::Tab => "Tab",
        KeyCode::Enter => "Enter",
        KeyCode::Escape => "Escape",
        _ => "Unknown",
    }
}

pub fn key_code_display_name(key: KeyCode) -> String {
    match key {
        KeyCode::KeyA
        | KeyCode::KeyB
        | KeyCode::KeyC
        | KeyCode::KeyD
        | KeyCode::KeyE
        | KeyCode::KeyF
        | KeyCode::KeyG
        | KeyCode::KeyH
        | KeyCode::KeyI
        | KeyCode::KeyJ
        | KeyCode::KeyK
        | KeyCode::KeyL
        | KeyCode::KeyM
        | KeyCode::KeyN
        | KeyCode::KeyO
        | KeyCode::KeyP
        | KeyCode::KeyQ
        | KeyCode::KeyR
        | KeyCode::KeyS
        | KeyCode::KeyT
        | KeyCode::KeyU
        | KeyCode::KeyV
        | KeyCode::KeyW
        | KeyCode::KeyX
        | KeyCode::KeyY
        | KeyCode::KeyZ => key_code_to_name(key)[3..].to_string(),
        KeyCode::Digit0
        | KeyCode::Digit1
        | KeyCode::Digit2
        | KeyCode::Digit3
        | KeyCode::Digit4
        | KeyCode::Digit5
        | KeyCode::Digit6
        | KeyCode::Digit7
        | KeyCode::Digit8
        | KeyCode::Digit9 => key_code_to_name(key)[5..].to_string(),
        KeyCode::Space => "Space".to_string(),
        KeyCode::ShiftLeft | KeyCode::ShiftRight => "Shift".to_string(),
        KeyCode::ControlLeft | KeyCode::ControlRight => "Ctrl".to_string(),
        KeyCode::AltLeft | KeyCode::AltRight => "Alt".to_string(),
        KeyCode::Tab => "Tab".to_string(),
        KeyCode::Enter => "Enter".to_string(),
        KeyCode::Escape => "Esc".to_string(),
        _ => key_code_to_name(key).to_string(),
    }
}

pub fn name_to_key_code(name: &str) -> Option<KeyCode> {
    match name {
        "KeyA" => Some(KeyCode::KeyA),
        "KeyB" => Some(KeyCode::KeyB),
        "KeyC" => Some(KeyCode::KeyC),
        "KeyD" => Some(KeyCode::KeyD),
        "KeyE" => Some(KeyCode::KeyE),
        "KeyF" => Some(KeyCode::KeyF),
        "KeyG" => Some(KeyCode::KeyG),
        "KeyH" => Some(KeyCode::KeyH),
        "KeyI" => Some(KeyCode::KeyI),
        "KeyJ" => Some(KeyCode::KeyJ),
        "KeyK" => Some(KeyCode::KeyK),
        "KeyL" => Some(KeyCode::KeyL),
        "KeyM" => Some(KeyCode::KeyM),
        "KeyN" => Some(KeyCode::KeyN),
        "KeyO" => Some(KeyCode::KeyO),
        "KeyP" => Some(KeyCode::KeyP),
        "KeyQ" => Some(KeyCode::KeyQ),
        "KeyR" => Some(KeyCode::KeyR),
        "KeyS" => Some(KeyCode::KeyS),
        "KeyT" => Some(KeyCode::KeyT),
        "KeyU" => Some(KeyCode::KeyU),
        "KeyV" => Some(KeyCode::KeyV),
        "KeyW" => Some(KeyCode::KeyW),
        "KeyX" => Some(KeyCode::KeyX),
        "KeyY" => Some(KeyCode::KeyY),
        "KeyZ" => Some(KeyCode::KeyZ),
        "Digit0" => Some(KeyCode::Digit0),
        "Digit1" => Some(KeyCode::Digit1),
        "Digit2" => Some(KeyCode::Digit2),
        "Digit3" => Some(KeyCode::Digit3),
        "Digit4" => Some(KeyCode::Digit4),
        "Digit5" => Some(KeyCode::Digit5),
        "Digit6" => Some(KeyCode::Digit6),
        "Digit7" => Some(KeyCode::Digit7),
        "Digit8" => Some(KeyCode::Digit8),
        "Digit9" => Some(KeyCode::Digit9),
        "Space" => Some(KeyCode::Space),
        "ShiftLeft" => Some(KeyCode::ShiftLeft),
        "ShiftRight" => Some(KeyCode::ShiftRight),
        "ControlLeft" => Some(KeyCode::ControlLeft),
        "ControlRight" => Some(KeyCode::ControlRight),
        "AltLeft" => Some(KeyCode::AltLeft),
        "AltRight" => Some(KeyCode::AltRight),
        "Tab" => Some(KeyCode::Tab),
        "Enter" => Some(KeyCode::Enter),
        "Escape" => Some(KeyCode::Escape),
        _ => None,
    }
}

pub fn is_rebindable_key(key: KeyCode) -> bool {
    name_to_key_code(key_code_to_name(key)).is_some()
}

fn write_u32(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

fn write_f32(bytes: &mut Vec<u8>, value: f32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

fn write_key_binding(bytes: &mut Vec<u8>, key: KeyCode) {
    let name = key_code_to_name(key);
    let name_bytes = name.as_bytes();
    bytes.push(name_bytes.len() as u8);
    bytes.extend_from_slice(name_bytes);
}

fn read_exact<'a>(bytes: &'a [u8], cursor: &mut usize, len: usize) -> Option<&'a [u8]> {
    if *cursor + len > bytes.len() {
        return None;
    }
    let slice = &bytes[*cursor..*cursor + len];
    *cursor += len;
    Some(slice)
}

fn read_u8(bytes: &[u8], cursor: &mut usize) -> Option<u8> {
    let slice = read_exact(bytes, cursor, 1)?;
    Some(slice[0])
}

fn read_u32(bytes: &[u8], cursor: &mut usize) -> Option<u32> {
    let slice = read_exact(bytes, cursor, 4)?;
    Some(u32::from_le_bytes(slice.try_into().ok()?))
}

fn read_f32(bytes: &[u8], cursor: &mut usize) -> Option<f32> {
    let slice = read_exact(bytes, cursor, 4)?;
    Some(f32::from_le_bytes(slice.try_into().ok()?))
}

fn read_key_binding(bytes: &[u8], cursor: &mut usize) -> Option<KeyCode> {
    let len = read_u8(bytes, cursor)? as usize;
    if len == 0 || len > 32 {
        return None;
    }
    let name_bytes = read_exact(bytes, cursor, len)?;
    let name = std::str::from_utf8(name_bytes).ok()?;
    name_to_key_code(name)
}

#[cfg(test)]
mod tests;
