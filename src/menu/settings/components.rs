use bevy::prelude::*;

#[derive(Component)]
pub struct SettingsPanel;

#[derive(Component)]
pub struct SettingsReturnMenu;

#[derive(Component)]
pub struct SettingsBackButton;

#[derive(Component)]
pub struct SettingsResetButton;

#[derive(Component)]
pub struct SettingsSaveButton;

#[derive(Component)]
pub struct SettingsTabContent(pub super::SettingsTab);

/// 左ナビゲーション項目のラベル文字。
#[derive(Component)]
pub struct SettingsNavLabel;

/// 左ナビゲーション項目の選択インジケーター（左の小さな矢印バー）。
#[derive(Component)]
pub struct SettingsNavArrow;

#[derive(Component)]
pub struct VideoTab;

#[derive(Component)]
pub struct AudioTab;

#[derive(Component)]
pub struct KeybindTab;

#[derive(Component)]
pub struct DeveloperTab;

#[derive(Component)]
pub struct CreditTab;

#[derive(Component)]
pub struct CreditReadmeButton;

#[derive(Component)]
pub struct ReadmePanel;

#[derive(Component)]
pub struct ReadmeCloseButton;

#[derive(Component)]
pub struct FpsToggleButton;

#[derive(Component)]
pub struct FpsToggleValueText;

#[derive(Component)]
pub struct CooldownDebugToggleButton;

#[derive(Component)]
pub struct CooldownDebugToggleValueText;

#[derive(Component)]
pub struct PlayerPositionToggleButton;

#[derive(Component)]
pub struct PlayerPositionToggleValueText;

#[derive(Component)]
pub struct TerrainColorsToggleButton;

#[derive(Component)]
pub struct TerrainColorsToggleValueText;

#[derive(Component)]
pub struct IkDebugToggleButton;

#[derive(Component)]
pub struct IkDebugToggleValueText;

#[derive(Component)]
pub struct RayDebugToggleButton;

#[derive(Component)]
pub struct RayDebugToggleValueText;

#[derive(Component)]
pub struct ColliderDebugToggleButton;

#[derive(Component)]
pub struct ColliderDebugToggleValueText;

/// 設定トグルの対象フィールド。汎用トグル機構で
/// GameSettings の bool フィールドを切り替える。
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum SettingsToggleTarget {
    DebugMoveLog,
    DebugStepUpLog,
    ShowInspector,
    ShowContactDebug,
    ShowVelocityDebug,
    ShowFpsGraph,
    ShowPerfOverlay,
    ShowDragonDebug,
    ShowDateTimeDebug,
    ShowCombatDebug,
    AttackCancelOnRelease,
    ShowHpNumbers,
    BloomEnabled,
    SsaoEnabled,
    VignetteEnabled,
    ChromaticAberrationEnabled,
    MotionBlurEnabled,
    DepthOfFieldEnabled,
    FxHitstopEnabled,
    FxScreenShakeEnabled,
    FxHitFlashEnabled,
    FxHitParticlesEnabled,
    FxParryEffectEnabled,
    FxLandingEnabled,
    FxMeshParticlesEnabled,
    BgmPauseEnabled,
    SwordBackSheath,
    PlayerColorfulMeshes,
}

impl SettingsToggleTarget {
    pub fn label(self, settings: &super::persistence::GameSettings) -> &'static str {
        let on = match self {
            Self::DebugMoveLog => settings.debug_move_log,
            Self::DebugStepUpLog => settings.debug_step_up_log,
            Self::ShowInspector => settings.show_inspector,
            Self::ShowContactDebug => settings.show_contact_debug,
            Self::ShowVelocityDebug => settings.show_velocity_debug,
            Self::ShowFpsGraph => settings.show_fps_graph,
            Self::ShowPerfOverlay => settings.show_perf_overlay,
            Self::ShowDragonDebug => settings.show_dragon_debug,
            Self::ShowDateTimeDebug => settings.show_datetime_debug,
            Self::ShowCombatDebug => settings.show_combat_debug,
            Self::AttackCancelOnRelease => settings.attack_cancel_on_release,
            Self::ShowHpNumbers => settings.show_hp_numbers,
            Self::BloomEnabled => settings.bloom_enabled,
            Self::SsaoEnabled => settings.ssao_enabled,
            Self::VignetteEnabled => settings.vignette_enabled,
            Self::ChromaticAberrationEnabled => settings.chromatic_aberration_enabled,
            Self::MotionBlurEnabled => settings.motion_blur_enabled,
            Self::DepthOfFieldEnabled => settings.depth_of_field_enabled,
            Self::FxHitstopEnabled => settings.fx_hitstop_enabled,
            Self::FxScreenShakeEnabled => settings.fx_screen_shake_enabled,
            Self::FxHitFlashEnabled => settings.fx_hit_flash_enabled,
            Self::FxHitParticlesEnabled => settings.fx_hit_particles_enabled,
            Self::FxParryEffectEnabled => settings.fx_parry_effect_enabled,
            Self::FxLandingEnabled => settings.fx_landing_enabled,
            Self::FxMeshParticlesEnabled => settings.fx_mesh_particles_enabled,
            Self::BgmPauseEnabled => settings.bgm_pause_enabled,
            Self::SwordBackSheath => settings.sword_back_sheath,
            Self::PlayerColorfulMeshes => settings.player_colorful_meshes,
        };
        if on { "オン" } else { "オフ" }
    }

    pub fn toggle(self, settings: &mut super::persistence::GameSettings) {
        match self {
            Self::DebugMoveLog => settings.debug_move_log = !settings.debug_move_log,
            Self::DebugStepUpLog => settings.debug_step_up_log = !settings.debug_step_up_log,
            Self::ShowInspector => settings.show_inspector = !settings.show_inspector,
            Self::ShowContactDebug => settings.show_contact_debug = !settings.show_contact_debug,
            Self::ShowVelocityDebug => settings.show_velocity_debug = !settings.show_velocity_debug,
            Self::ShowFpsGraph => settings.show_fps_graph = !settings.show_fps_graph,
            Self::ShowPerfOverlay => {
                settings.show_perf_overlay = !settings.show_perf_overlay;
            }
            Self::ShowDragonDebug => {
                settings.show_dragon_debug = !settings.show_dragon_debug;
            }
            Self::ShowDateTimeDebug => {
                settings.show_datetime_debug = !settings.show_datetime_debug;
            }
            Self::ShowCombatDebug => {
                settings.show_combat_debug = !settings.show_combat_debug;
            }
            Self::AttackCancelOnRelease => {
                settings.attack_cancel_on_release = !settings.attack_cancel_on_release;
            }
            Self::ShowHpNumbers => {
                settings.show_hp_numbers = !settings.show_hp_numbers;
            }
            Self::BloomEnabled => settings.bloom_enabled = !settings.bloom_enabled,
            Self::SsaoEnabled => settings.ssao_enabled = !settings.ssao_enabled,
            Self::VignetteEnabled => settings.vignette_enabled = !settings.vignette_enabled,
            Self::ChromaticAberrationEnabled => {
                settings.chromatic_aberration_enabled = !settings.chromatic_aberration_enabled;
            }
            Self::MotionBlurEnabled => settings.motion_blur_enabled = !settings.motion_blur_enabled,
            Self::DepthOfFieldEnabled => {
                settings.depth_of_field_enabled = !settings.depth_of_field_enabled;
            }
            Self::FxHitstopEnabled => settings.fx_hitstop_enabled = !settings.fx_hitstop_enabled,
            Self::FxScreenShakeEnabled => {
                settings.fx_screen_shake_enabled = !settings.fx_screen_shake_enabled;
            }
            Self::FxHitFlashEnabled => {
                settings.fx_hit_flash_enabled = !settings.fx_hit_flash_enabled
            }
            Self::FxHitParticlesEnabled => {
                settings.fx_hit_particles_enabled = !settings.fx_hit_particles_enabled;
            }
            Self::FxParryEffectEnabled => {
                settings.fx_parry_effect_enabled = !settings.fx_parry_effect_enabled;
            }
            Self::FxLandingEnabled => {
                settings.fx_landing_enabled = !settings.fx_landing_enabled;
            }
            Self::FxMeshParticlesEnabled => {
                settings.fx_mesh_particles_enabled = !settings.fx_mesh_particles_enabled;
            }
            Self::BgmPauseEnabled => settings.bgm_pause_enabled = !settings.bgm_pause_enabled,
            Self::SwordBackSheath => {
                settings.sword_back_sheath = !settings.sword_back_sheath;
            }
            Self::PlayerColorfulMeshes => {
                settings.player_colorful_meshes = !settings.player_colorful_meshes;
            }
        }
    }
}

#[derive(Component, Clone, Copy)]
pub struct SettingsToggleButton(pub SettingsToggleTarget);

#[derive(Component, Clone, Copy)]
pub struct SettingsToggleValueText(pub SettingsToggleTarget);

#[derive(Component)]
pub struct ColorStrengthDecreaseButton;

#[derive(Component)]
pub struct ColorStrengthIncreaseButton;

#[derive(Component)]
pub struct ColorStrengthValueText;

/// 設定タブのスクロール領域。ホイール入力で ScrollPosition を更新する。
#[derive(Component)]
pub struct SettingsScrollArea;

#[derive(Component)]
pub struct AmbientBrightnessDecreaseButton;

#[derive(Component)]
pub struct AmbientBrightnessIncreaseButton;

#[derive(Component)]
pub struct AmbientBrightnessValueText;

#[derive(Component)]
pub struct FlameMethodCycleButton;

#[derive(Component)]
pub struct FlameMethodValueText;

#[derive(Component)]
pub struct QualityCycleButton;

#[derive(Component)]
pub struct QualityValueText;

#[derive(Component)]
pub struct FullscreenToggleButton;

#[derive(Component)]
pub struct FullscreenToggleValueText;

#[derive(Component)]
pub struct FovDecreaseButton;

#[derive(Component)]
pub struct FovIncreaseButton;

#[derive(Component)]
pub struct FovValueText;

#[derive(Component)]
pub struct MouseSensDecreaseButton;

#[derive(Component)]
pub struct MouseSensIncreaseButton;

#[derive(Component)]
pub struct MouseSensValueText;

/// 音量スライダーが制御する対象。
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeSliderTarget {
    Master,
    Bgm,
    Sfx,
    Ambience,
}

/// bevy_ui_widgets::Slider を持つトラック要素。
#[derive(Component)]
pub struct VolumeSlider(pub VolumeSliderTarget);

/// スライダーの塗りつぶし部分。
#[derive(Component)]
pub struct VolumeSliderFill;

/// スライダー横に表示する現在値テキスト。
#[derive(Component)]
pub struct VolumeSliderValueText(pub VolumeSliderTarget);

#[derive(Component)]
pub struct KeybindButton(pub super::KeyBindingAction);

#[derive(Component)]
pub struct KeybindValueText(pub super::KeyBindingAction);

pub trait DefaultMarker: Component {
    fn default_marker() -> Self;
}

impl DefaultMarker for VideoTab {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for AudioTab {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for KeybindTab {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for DeveloperTab {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for CreditTab {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for CreditReadmeButton {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for ReadmeCloseButton {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for SettingsBackButton {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for SettingsResetButton {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for SettingsSaveButton {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for CooldownDebugToggleButton {
    fn default_marker() -> Self {
        Self
    }
}

impl DefaultMarker for CooldownDebugToggleValueText {
    fn default_marker() -> Self {
        Self
    }
}

macro_rules! impl_default_marker {
    ($($t:ty),+ $(,)?) => {
        $(impl DefaultMarker for $t {
            fn default_marker() -> Self {
                Self
            }
        })+
    };
}

impl_default_marker!(
    FpsToggleButton,
    FpsToggleValueText,
    QualityCycleButton,
    QualityValueText,
    FullscreenToggleButton,
    FullscreenToggleValueText,
    FovDecreaseButton,
    FovIncreaseButton,
    FovValueText,
    MouseSensDecreaseButton,
    MouseSensIncreaseButton,
    MouseSensValueText,
    PlayerPositionToggleButton,
    PlayerPositionToggleValueText,
    TerrainColorsToggleButton,
    TerrainColorsToggleValueText,
    IkDebugToggleButton,
    IkDebugToggleValueText,
    RayDebugToggleButton,
    RayDebugToggleValueText,
    ColliderDebugToggleButton,
    ColliderDebugToggleValueText,
    AmbientBrightnessDecreaseButton,
    AmbientBrightnessIncreaseButton,
    AmbientBrightnessValueText,
    FlameMethodCycleButton,
    FlameMethodValueText,
    ColorStrengthDecreaseButton,
    ColorStrengthIncreaseButton,
    ColorStrengthValueText,
);
