use super::KeyBindingAction;
use super::SettingsTab;
use super::components::*;
use crate::UiFont;
use bevy::prelude::*;
use bevy::ui::{Overflow, OverflowAxis, RelativeCursorPosition};
use bevy::ui_widgets::{
    Slider, SliderOrientation, SliderPrecision, SliderStep, SliderThumb, TrackClick,
};

const README_MARKDOWN: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"));

fn text_font(font_size: f32, ui_font: &UiFont) -> TextFont {
    TextFont {
        font: FontSource::Handle(ui_font.0.clone()),
        font_size: FontSize::Px(font_size),
        ..default()
    }
}

pub fn create_settings_panel(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
    let f = |s| text_font(s, ui_font);
    parent
        .spawn((
            SettingsPanel,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
        ))
        .with_children(|overlay| {
            overlay
                .spawn((
                    Node {
                        width: Val::Px(640.0),
                        height: Val::Px(520.0),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::FlexStart,
                        align_items: AlignItems::Stretch,
                        padding: UiRect::all(Val::Px(16.0)),
                        row_gap: Val::Px(12.0),
                        border: UiRect::all(Val::Px(2.0)),
                        ..default()
                    },
                    BorderColor::all(Color::srgb(0.45, 0.45, 0.6)),
                    BackgroundColor(Color::srgba(0.05, 0.05, 0.08, 0.95)),
                ))
                .with_children(|panel| {
                    panel.spawn((
                        Text::new("Settings"),
                        f(32.0),
                        TextColor(Color::WHITE),
                        Node {
                            align_self: AlignSelf::Center,
                            margin: UiRect::bottom(Val::Px(4.0)),
                            ..default()
                        },
                    ));

                    panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(48.0),
                            justify_content: JustifyContent::SpaceEvenly,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn(tab_button::<VideoTab>("Video", ui_font));
                            row.spawn(tab_button::<AudioTab>("Audio", ui_font));
                            row.spawn(tab_button::<KeybindTab>("Keybind", ui_font));
                            row.spawn(tab_button::<DeveloperTab>("Dev", ui_font));
                            row.spawn(tab_button::<CreditTab>("Credit", ui_font));
                        });

                    panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            flex_grow: 1.0,
                            position_type: PositionType::Relative,
                            ..default()
                        })
                        .with_children(|content_area| {
                            spawn_video_tab(content_area, ui_font);
                            spawn_audio_tab(content_area, ui_font);
                            spawn_keybind_tab(content_area, ui_font);
                            spawn_developer_tab(content_area, ui_font);
                            spawn_credit_tab(content_area, ui_font);
                        });

                    panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            justify_content: JustifyContent::SpaceEvenly,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn(menu_button::<SettingsResetButton>("Reset", ui_font));
                            row.spawn(menu_button::<SettingsSaveButton>("Save", ui_font));
                            row.spawn(menu_button::<SettingsBackButton>("Back", ui_font));
                        });

                    spawn_readme_panel(panel, ui_font);
                });
        });
}

fn spawn_video_tab(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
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

fn spawn_audio_tab(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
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

fn spawn_keybind_tab(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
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

fn spawn_developer_tab(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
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

fn spawn_credit_tab(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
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

fn spawn_readme_panel(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
    let f = |s| text_font(s, ui_font);
    parent
        .spawn((
            ReadmePanel,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(16.0)),
                row_gap: Val::Px(8.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BorderColor::all(Color::srgb(0.45, 0.45, 0.6)),
            BackgroundColor(Color::srgba(0.05, 0.05, 0.08, 0.98)),
        ))
        .with_children(|panel| {
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(40.0),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|header| {
                    header.spawn((
                        Text::new("README"),
                        f(28.0),
                        TextColor(Color::WHITE),
                    ));
                    header.spawn((
                        ReadmeCloseButton,
                        Button,
                        Node {
                            width: Val::Px(90.0),
                            height: Val::Px(32.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
                        children![(
                            Text::new("Close"),
                            f(18.0),
                            TextColor(Color::WHITE),
                        )],
                    ));
                });

            panel
                .spawn((
                    SettingsScrollArea,
                    RelativeCursorPosition::default(),
                    Node {
                        width: Val::Percent(100.0),
                        flex_grow: 1.0,
                        overflow: Overflow {
                            y: OverflowAxis::Scroll,
                            ..Overflow::DEFAULT
                        },
                        ..default()
                    },
                ))
                .with_children(|scroll| {
                    scroll.spawn((
                        Text::new(readme_plain_text()),
                        f(15.0),
                        TextColor(Color::srgb(0.82, 0.82, 0.88)),
                        Node {
                            width: Val::Percent(100.0),
                            ..default()
                        },
                    ));
                });
        });
}

/// README のマークダウン装飾（見出し・強調・コード・リンク）を除去した
/// プレーンテキストを返す。
fn readme_plain_text() -> String {
    README_MARKDOWN
        .lines()
        .map(|line| {
            let mut s = line.trim();
            while let Some(rest) = s.strip_prefix('#') {
                s = rest.trim_start();
            }
            let linked = strip_md_links(s);
            let cleaned = linked
                .replace("**", "")
                .replace('`', "")
                .replace('*', "")
                .replace('|', " ");
            cleaned
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn strip_md_links(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(open) = rest.find('[') {
        result.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        if let Some(close) = after.find("](") {
            let text = &after[..close];
            let url_start = close + 2;
            if let Some(paren) = after[url_start..].find(')') {
                let url = &after[url_start..url_start + paren];
                result.push_str(text);
                result.push_str(" (");
                result.push_str(url);
                result.push(')');
                rest = &after[url_start + paren + 1..];
                continue;
            }
        }
        result.push('[');
        rest = after;
    }
    result.push_str(rest);
    result
}

fn setting_row(label: &str, value: &str, ui_font: &UiFont) -> impl Bundle {
    let f = |s| text_font(s, ui_font);
    (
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
                Text::new(label),
                f(20.0),
                TextColor(Color::srgb(0.85, 0.85, 0.9)),
            ),
            (
                Text::new(value),
                f(20.0),
                TextColor(Color::srgb(0.65, 0.75, 0.95)),
            ),
        ],
    )
}

fn toggle_row<B: Component + DefaultMarker, V: Component + DefaultMarker>(
    label: &str,
    value: &str,
    ui_font: &UiFont,
) -> impl Bundle {
    let f = |s| text_font(s, ui_font);
    (
        B::default_marker(),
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
                Text::new(label),
                f(20.0),
                TextColor(Color::srgb(0.85, 0.85, 0.9)),
            ),
            (
                V::default_marker(),
                Text::new(value),
                f(20.0),
                TextColor(Color::srgb(0.65, 0.75, 0.95)),
            ),
        ],
    )
}

fn generic_toggle_row(
    target: SettingsToggleTarget,
    label: &str,
    ui_font: &UiFont,
) -> impl Bundle {
    let f = |s| text_font(s, ui_font);
    (
        SettingsToggleButton(target),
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
                Text::new(label),
                f(20.0),
                TextColor(Color::srgb(0.85, 0.85, 0.9)),
            ),
            (
                SettingsToggleValueText(target),
                Text::new("Off"),
                f(20.0),
                TextColor(Color::srgb(0.65, 0.75, 0.95)),
            ),
        ],
    )
}

/// 音量スライダーのトラック幅・つまみサイズ。
/// handlers.rs の同期システムと共有するため pub。
pub const SLIDER_TRACK_WIDTH: f32 = 160.0;
pub const SLIDER_TRACK_HEIGHT: f32 = 14.0;
pub const SLIDER_THUMB_SIZE: f32 = 16.0;
/// つまみがトラック内を動ける距離(トラック幅 - つまみ幅)。
pub const SLIDER_TRAVEL: f32 = SLIDER_TRACK_WIDTH - SLIDER_THUMB_SIZE;

fn volume_slider_row(
    target: VolumeSliderTarget,
    label: &str,
    ui_font: &UiFont,
) -> impl Bundle {
    let f = |s| text_font(s, ui_font);
    (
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
                Text::new(label),
                f(20.0),
                TextColor(Color::srgb(0.85, 0.85, 0.9)),
            ),
            (
                Node {
                    column_gap: Val::Px(10.0),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![
                    (
                        VolumeSlider(target),
                        Slider {
                            track_click: TrackClick::Snap,
                            orientation: SliderOrientation::Horizontal,
                        },
                        SliderStep(0.01),
                        SliderPrecision(3),
                        Node {
                            width: Val::Px(SLIDER_TRACK_WIDTH),
                            height: Val::Px(SLIDER_TRACK_HEIGHT),
                            position_type: PositionType::Relative,
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BorderColor::all(Color::srgb(0.3, 0.3, 0.38)),
                        BackgroundColor(Color::srgb(0.08, 0.08, 0.12)),
                        children![
                            (
                                VolumeSliderFill,
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(0.0),
                                    top: Val::Px(1.0),
                                    bottom: Val::Px(1.0),
                                    width: Val::Px(0.0),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.3, 0.5, 0.9)),
                            ),
                            (
                                SliderThumb,
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(0.0),
                                    top: Val::Px(-1.0),
                                    width: Val::Px(SLIDER_THUMB_SIZE),
                                    height: Val::Px(SLIDER_THUMB_SIZE),
                                    border: UiRect::all(Val::Px(1.0)),
                                    ..default()
                                },
                                BorderColor::all(Color::srgb(0.5, 0.55, 0.7)),
                                BackgroundColor(Color::srgb(0.88, 0.88, 0.94)),
                            ),
                        ],
                    ),
                    (
                        VolumeSliderValueText(target),
                        Text::new("100%"),
                        f(18.0),
                        TextColor(Color::srgb(0.65, 0.75, 0.95)),
                        Node {
                            min_width: Val::Px(48.0),
                            ..default()
                        },
                    ),
                ],
            ),
        ],
    )
}

fn stepper_row<
    D: Component + DefaultMarker,
    I: Component + DefaultMarker,
    V: Component + DefaultMarker,
>(
    label: &str,
    value: &str,
    ui_font: &UiFont,
) -> impl Bundle {
    let f = |s| text_font(s, ui_font);
    (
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
                Text::new(label),
                f(20.0),
                TextColor(Color::srgb(0.85, 0.85, 0.9)),
            ),
            (
                Node {
                    column_gap: Val::Px(8.0),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![
                    (
                        D::default_marker(),
                        Button,
                        Node {
                            width: Val::Px(28.0),
                            height: Val::Px(28.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
                        children![(Text::new("-"), f(18.0), TextColor(Color::WHITE),)],
                    ),
                    (
                        V::default_marker(),
                        Text::new(value),
                        f(20.0),
                        TextColor(Color::srgb(0.65, 0.75, 0.95)),
                        Node {
                            min_width: Val::Px(72.0),
                            ..default()
                        },
                    ),
                    (
                        I::default_marker(),
                        Button,
                        Node {
                            width: Val::Px(28.0),
                            height: Val::Px(28.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
                        children![(Text::new("+"), f(18.0), TextColor(Color::WHITE),)],
                    ),
                ],
            ),
        ],
    )
}

fn keybind_row(action: KeyBindingAction, label: &str, ui_font: &UiFont) -> impl Bundle {
    let f = |s| text_font(s, ui_font);
    (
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
                Text::new(label),
                f(20.0),
                TextColor(Color::srgb(0.85, 0.85, 0.9)),
            ),
            (
                KeybindButton(action),
                Button,
                Node {
                    min_width: Val::Px(96.0),
                    height: Val::Px(28.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    padding: UiRect::horizontal(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
                children![(
                    KeybindValueText(action),
                    Text::new("..."),
                    f(18.0),
                    TextColor(Color::srgb(0.65, 0.75, 0.95)),
                )],
            ),
        ],
    )
}

fn menu_button<T: DefaultMarker>(label: &str, ui_font: &UiFont) -> impl Bundle {
    (
        T::default_marker(),
        Button,
        Node {
            width: Val::Px(140.0),
            height: Val::Px(44.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
        children![(
            Text::new(label),
            text_font(22.0, ui_font),
            TextColor(Color::WHITE),
        )],
    )
}

fn tab_button<T: Component + DefaultMarker>(label: &str, ui_font: &UiFont) -> impl Bundle {
    (
        T::default_marker(),
        Button,
        Node {
            width: Val::Px(108.0),
            height: Val::Px(40.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgb(0.2, 0.2, 0.3)),
        children![(
            Text::new(label),
            text_font(18.0, ui_font),
            TextColor(Color::WHITE),
        )],
    )
}
