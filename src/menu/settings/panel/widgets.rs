use super::super::KeyBindingAction;
use super::super::components::*;
use crate::UiFont;
use bevy::prelude::*;
use bevy::ui_widgets::{
    Slider, SliderOrientation, SliderPrecision, SliderStep, SliderThumb, TrackClick,
};

pub(super) fn text_font(font_size: f32, ui_font: &UiFont) -> TextFont {
    TextFont {
        font: FontSource::Handle(ui_font.0.clone()),
        font_size: FontSize::Px(font_size),
        ..default()
    }
}

pub(super) fn setting_row(label: &str, value: &str, ui_font: &UiFont) -> impl Bundle {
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

pub(super) fn toggle_row<B: Component + DefaultMarker, V: Component + DefaultMarker>(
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

pub(super) fn generic_toggle_row(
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
                Text::new("オフ"),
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

pub(super) fn volume_slider_row(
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

pub(super) fn stepper_row<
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

pub(super) fn keybind_row(action: KeyBindingAction, label: &str, ui_font: &UiFont) -> impl Bundle {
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

pub(super) fn menu_button<T: DefaultMarker>(label: &str, ui_font: &UiFont) -> impl Bundle {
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

pub(super) fn tab_button<T: Component + DefaultMarker>(
    label: &str,
    ui_font: &UiFont,
) -> impl Bundle {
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
