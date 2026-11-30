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
    BloomEnabled,
    SsaoEnabled,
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
            Self::BloomEnabled => settings.bloom_enabled,
            Self::SsaoEnabled => settings.ssao_enabled,
        };
        if on { "On" } else { "Off" }
    }

    pub fn toggle(self, settings: &mut super::persistence::GameSettings) {
        match self {
            Self::DebugMoveLog => settings.debug_move_log = !settings.debug_move_log,
            Self::DebugStepUpLog => settings.debug_step_up_log = !settings.debug_step_up_log,
            Self::ShowInspector => settings.show_inspector = !settings.show_inspector,
            Self::ShowContactDebug => settings.show_contact_debug = !settings.show_contact_debug,
            Self::ShowVelocityDebug => settings.show_velocity_debug = !settings.show_velocity_debug,
            Self::ShowFpsGraph => settings.show_fps_graph = !settings.show_fps_graph,
            Self::BloomEnabled => settings.bloom_enabled = !settings.bloom_enabled,
            Self::SsaoEnabled => settings.ssao_enabled = !settings.ssao_enabled,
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

/// Dev タブのスクロール領域。ホイール入力で ScrollPosition を更新する。
#[derive(Component)]
pub struct DevScrollArea;

#[derive(Component)]
pub struct AmbientBrightnessDecreaseButton;

#[derive(Component)]
pub struct AmbientBrightnessIncreaseButton;

#[derive(Component)]
pub struct AmbientBrightnessValueText;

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

#[derive(Component)]
pub struct MasterVolumeDecreaseButton;

#[derive(Component)]
pub struct MasterVolumeIncreaseButton;

#[derive(Component)]
pub struct MasterVolumeValueText;

#[derive(Component)]
pub struct BgmVolumeDecreaseButton;

#[derive(Component)]
pub struct BgmVolumeIncreaseButton;

#[derive(Component)]
pub struct BgmVolumeValueText;

#[derive(Component)]
pub struct SfxVolumeDecreaseButton;

#[derive(Component)]
pub struct SfxVolumeIncreaseButton;

#[derive(Component)]
pub struct SfxVolumeValueText;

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
    MasterVolumeDecreaseButton,
    MasterVolumeIncreaseButton,
    MasterVolumeValueText,
    BgmVolumeDecreaseButton,
    BgmVolumeIncreaseButton,
    BgmVolumeValueText,
    SfxVolumeDecreaseButton,
    SfxVolumeIncreaseButton,
    SfxVolumeValueText,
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
    ColorStrengthDecreaseButton,
    ColorStrengthIncreaseButton,
    ColorStrengthValueText,
);
