use super::super::components::*;
use super::super::{KeyBindingAction, SettingsTab};
use super::widgets::*;
use crate::UiFont;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

pub(super) fn spawn_video_tab(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
    parent
        .spawn((
            SettingsTabContent(SettingsTab::VideoSettings),
            SettingsScrollArea,
            RelativeCursorPosition::default(),
            Visibility::Inherited,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                overflow: Overflow {
                    y: OverflowAxis::Scroll,
                    ..Overflow::DEFAULT
                },
                ..default()
            },
        ))
        .with_children(|content| {
            content.spawn(toggle_row::<
                FullscreenToggleButton,
                FullscreenToggleValueText,
            >("Fullscreen", "Off", ui_font));
            content.spawn(stepper_row::<
                FovDecreaseButton,
                FovIncreaseButton,
                FovValueText,
            >("FOV", "75", ui_font));
            content.spawn(stepper_row::<
                MouseSensDecreaseButton,
                MouseSensIncreaseButton,
                MouseSensValueText,
            >("Mouse Sensitivity", "20", ui_font));
            content.spawn(setting_row("V-Sync", "On", ui_font));
            content.spawn(toggle_row::<QualityCycleButton, QualityValueText>(
                "Quality",
                "High",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::ShowHpNumbers,
                "HP Numbers",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::BloomEnabled,
                "Bloom",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::SsaoEnabled,
                "SSAO",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::VignetteEnabled,
                "Vignette",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::ChromaticAberrationEnabled,
                "Chromatic Aberration",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::MotionBlurEnabled,
                "Motion Blur",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::DepthOfFieldEnabled,
                "Depth of Field",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::FxHitstopEnabled,
                "Hit Stop",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::FxScreenShakeEnabled,
                "Screen Shake",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::FxHitFlashEnabled,
                "Hit Flash",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::FxHitParticlesEnabled,
                "Hit Particles",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::FxParryEffectEnabled,
                "Parry Effect",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::FxLandingEnabled,
                "Landing FX",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::FxMeshParticlesEnabled,
                "Mesh Particles",
                ui_font,
            ));
        });
}

pub(super) fn spawn_audio_tab(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
    parent
        .spawn((
            SettingsTabContent(SettingsTab::AudioSettings),
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                ..default()
            },
        ))
        .with_children(|content| {
            content.spawn(volume_slider_row(
                VolumeSliderTarget::Master,
                "Master Volume",
                ui_font,
            ));
            content.spawn(volume_slider_row(
                VolumeSliderTarget::Bgm,
                "BGM Volume",
                ui_font,
            ));
            content.spawn(volume_slider_row(
                VolumeSliderTarget::Sfx,
                "SFX Volume",
                ui_font,
            ));
            content.spawn(volume_slider_row(
                VolumeSliderTarget::Ambience,
                "Ambience Volume",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::BgmPauseEnabled,
                "Pause BGM",
                ui_font,
            ));
        });
}

pub(super) fn spawn_keybind_tab(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
    let rows = [
        (KeyBindingAction::Forward, "Forward"),
        (KeyBindingAction::Backward, "Backward"),
        (KeyBindingAction::Left, "Move Left"),
        (KeyBindingAction::Right, "Move Right"),
        (KeyBindingAction::Jump, "Jump"),
        (KeyBindingAction::Dash, "Dash"),
        (KeyBindingAction::SkillPrimary, "Skill Q"),
        (KeyBindingAction::SkillSecondary, "Skill E"),
    ];

    parent
        .spawn((
            SettingsTabContent(SettingsTab::Keybind),
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                ..default()
            },
        ))
        .with_children(|content| {
            for (action, label) in rows {
                content.spawn(keybind_row(action, label, ui_font));
            }
        });
}

pub(super) fn spawn_developer_tab(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
    let f = |s| text_font(s, ui_font);
    parent
        .spawn((
            SettingsTabContent(SettingsTab::Developer),
            SettingsScrollArea,
            RelativeCursorPosition::default(),
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                overflow: Overflow {
                    y: OverflowAxis::Scroll,
                    ..Overflow::DEFAULT
                },
                ..default()
            },
        ))
        .with_children(|content| {
            content.spawn((
                FpsToggleButton,
                Button,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(36.0),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    padding: UiRect::horizontal(Val::Px(12.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BorderColor::all(Color::srgb(0.3, 0.3, 0.38)),
                BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
                children![
                    (
                        Text::new("FPS Indicates"),
                        f(20.0),
                        TextColor(Color::srgb(0.85, 0.85, 0.9)),
                    ),
                    (
                        FpsToggleValueText,
                        Text::new("Off"),
                        f(20.0),
                        TextColor(Color::srgb(0.65, 0.75, 0.95)),
                    ),
                ],
            ));
            content.spawn((
                CooldownDebugToggleButton,
                Button,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(36.0),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    padding: UiRect::horizontal(Val::Px(12.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BorderColor::all(Color::srgb(0.3, 0.3, 0.38)),
                BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
                children![
                    (
                        Text::new("Cooldown Debug"),
                        f(20.0),
                        TextColor(Color::srgb(0.85, 0.85, 0.9)),
                    ),
                    (
                        CooldownDebugToggleValueText,
                        Text::new("Off"),
                        f(20.0),
                        TextColor(Color::srgb(0.65, 0.75, 0.95)),
                    ),
                ],
            ));
            content.spawn(toggle_row::<
                PlayerPositionToggleButton,
                PlayerPositionToggleValueText,
            >("Player Position", "Off", ui_font));
            content.spawn(toggle_row::<IkDebugToggleButton, IkDebugToggleValueText>(
                "IK Ground Debug",
                "Off",
                ui_font,
            ));
            content.spawn(toggle_row::<RayDebugToggleButton, RayDebugToggleValueText>(
                "Raycast Debug",
                "Off",
                ui_font,
            ));
            content.spawn(toggle_row::<
                ColliderDebugToggleButton,
                ColliderDebugToggleValueText,
            >("Collider Debug", "Off", ui_font));
            content.spawn(toggle_row::<
                TerrainColorsToggleButton,
                TerrainColorsToggleValueText,
            >("Terrain Colors", "Off", ui_font));
            content.spawn(setting_row("DebugLog", "Off", ui_font));
            content.spawn(setting_row("LogLevel", "Info", ui_font));
            content.spawn(stepper_row::<
                AmbientBrightnessDecreaseButton,
                AmbientBrightnessIncreaseButton,
                AmbientBrightnessValueText,
            >("Ambient Brightness", "Auto", ui_font));
            content.spawn(stepper_row::<
                ColorStrengthDecreaseButton,
                ColorStrengthIncreaseButton,
                ColorStrengthValueText,
            >("Color Strength", "1.0", ui_font));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::ShowInspector,
                "World Inspector",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::ShowContactDebug,
                "Contact Debug",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::ShowVelocityDebug,
                "Velocity Debug",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::ShowFpsGraph,
                "FPS Graph",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::ShowPerfOverlay,
                "Perf Overlay (CPU/FPS/GPU/RAM)",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::ShowDragonDebug,
                "Dragon Attack Debug",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::DebugMoveLog,
                "Move Log",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::DebugStepUpLog,
                "Step-Up Log",
                ui_font,
            ));
        });
}

pub(super) fn spawn_credit_tab(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
    let f = |s| text_font(s, ui_font);
    parent
        .spawn((
            SettingsTabContent(SettingsTab::Credit),
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                ..default()
            },
        ))
        .with_children(|content| {
            for (label, value) in [
                ("Game", "Cold Colosseum"),
                ("Engine", "Bevy"),
                ("Author", "kaken_I3"),
            ] {
                content.spawn(setting_row(label, value, ui_font));
            }
            content.spawn((
                CreditReadmeButton,
                Button,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(36.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    padding: UiRect::horizontal(Val::Px(12.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.12, 0.12, 0.16, 0.9)),
                children![
                    (
                        Text::new("README を開く"),
                        f(20.0),
                        TextColor(Color::srgb(0.65, 0.75, 0.95)),
                    )
                ],
            ));
        });
}

