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
            >("フルスクリーン", "オフ", ui_font));
            content.spawn(stepper_row::<
                FovDecreaseButton,
                FovIncreaseButton,
                FovValueText,
            >("視野角", "75", ui_font));
            content.spawn(stepper_row::<
                MouseSensDecreaseButton,
                MouseSensIncreaseButton,
                MouseSensValueText,
            >("マウス感度", "20", ui_font));
            content.spawn(setting_row("垂直同期", "オン", ui_font));
            content.spawn(toggle_row::<QualityCycleButton, QualityValueText>(
                "画質", "高", ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::SwordBackSheath,
                "移動中の背中収納",
                ui_font,
            ));
            content.spawn((
                Text::new("通常移動中は剣を背中に収納します。攻撃中は抜刀状態になります。"),
                text_font(14.0, ui_font),
                TextColor(Color::srgb(0.6, 0.6, 0.68)),
                Node {
                    width: Val::Percent(100.0),
                    padding: UiRect::horizontal(Val::Px(12.0)),
                    ..default()
                },
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::ShowHpNumbers,
                "ダメージ数値",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::BloomEnabled,
                "ブルーム",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::SsaoEnabled,
                "SSAO",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::VignetteEnabled,
                "ビネット",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::ChromaticAberrationEnabled,
                "色収差",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::MotionBlurEnabled,
                "モーションブラー",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::DepthOfFieldEnabled,
                "被写界深度",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::FxHitstopEnabled,
                "ヒットストップ",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::FxScreenShakeEnabled,
                "画面シェイク",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::FxHitFlashEnabled,
                "ヒットフラッシュ",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::FxHitParticlesEnabled,
                "ヒットパーティクル",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::FxParryEffectEnabled,
                "パリィエフェクト",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::FxLandingEnabled,
                "着地エフェクト",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::FxMeshParticlesEnabled,
                "メッシュパーティクル",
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
                "マスター音量",
                ui_font,
            ));
            content.spawn(volume_slider_row(
                VolumeSliderTarget::Bgm,
                "BGM音量",
                ui_font,
            ));
            content.spawn(volume_slider_row(
                VolumeSliderTarget::Sfx,
                "効果音量",
                ui_font,
            ));
            content.spawn(volume_slider_row(
                VolumeSliderTarget::Ambience,
                "環境音量",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::BgmPauseEnabled,
                "ポーズ時BGM停止",
                ui_font,
            ));
        });
}

pub(super) fn spawn_keybind_tab(parent: &mut ChildSpawnerCommands, ui_font: &UiFont) {
    let rows = [
        (KeyBindingAction::Forward, "前進"),
        (KeyBindingAction::Backward, "後退"),
        (KeyBindingAction::Left, "左移動"),
        (KeyBindingAction::Right, "右移動"),
        (KeyBindingAction::Jump, "ジャンプ"),
        (KeyBindingAction::Dash, "ダッシュ"),
        (KeyBindingAction::SkillPrimary, "スキルQ"),
        (KeyBindingAction::SkillSecondary, "スキルE"),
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
                        Text::new("FPS表示"),
                        f(20.0),
                        TextColor(Color::srgb(0.85, 0.85, 0.9)),
                    ),
                    (
                        FpsToggleValueText,
                        Text::new("オフ"),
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
                        Text::new("クールダウンデバッグ"),
                        f(20.0),
                        TextColor(Color::srgb(0.85, 0.85, 0.9)),
                    ),
                    (
                        CooldownDebugToggleValueText,
                        Text::new("オフ"),
                        f(20.0),
                        TextColor(Color::srgb(0.65, 0.75, 0.95)),
                    ),
                ],
            ));
            content.spawn(toggle_row::<
                PlayerPositionToggleButton,
                PlayerPositionToggleValueText,
            >("プレイヤー座標", "オフ", ui_font));
            content.spawn(toggle_row::<IkDebugToggleButton, IkDebugToggleValueText>(
                "IK接地デバッグ",
                "オフ",
                ui_font,
            ));
            content.spawn(toggle_row::<RayDebugToggleButton, RayDebugToggleValueText>(
                "レイキャストデバッグ",
                "オフ",
                ui_font,
            ));
            content.spawn(toggle_row::<
                ColliderDebugToggleButton,
                ColliderDebugToggleValueText,
            >("コライダーデバッグ", "オフ", ui_font));
            content.spawn(toggle_row::<
                TerrainColorsToggleButton,
                TerrainColorsToggleValueText,
            >("地形カラー", "オフ", ui_font));
            content.spawn(setting_row("デバッグログ", "オフ", ui_font));
            content.spawn(setting_row("ログレベル", "情報", ui_font));
            content.spawn(stepper_row::<
                AmbientBrightnessDecreaseButton,
                AmbientBrightnessIncreaseButton,
                AmbientBrightnessValueText,
            >("環境光の明るさ", "自動", ui_font));
            content.spawn(stepper_row::<
                ColorStrengthDecreaseButton,
                ColorStrengthIncreaseButton,
                ColorStrengthValueText,
            >("色の強さ", "1.0", ui_font));
            content.spawn(toggle_row::<FlameMethodCycleButton, FlameMethodValueText>(
                "ドラゴン炎の方式",
                "レイヤーシェーダー",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::ShowInspector,
                "ワールドインスペクター",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::ShowContactDebug,
                "接触デバッグ",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::ShowVelocityDebug,
                "速度デバッグ",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::ShowFpsGraph,
                "FPSグラフ",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::ShowPerfOverlay,
                "パフォーマンス表示",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::ShowDragonDebug,
                "ドラゴン攻撃デバッグ",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::ShowDateTimeDebug,
                "日時表示",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::ShowCombatDebug,
                "コンバットデバッグ",
                ui_font,
            ));

            content.spawn(generic_toggle_row(
                SettingsToggleTarget::AttackCancelOnRelease,
                "???????(???????)",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::PlayerColorfulMeshes,
                "カラフルメッシュ",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::DebugMoveLog,
                "移動ログ",
                ui_font,
            ));
            content.spawn(generic_toggle_row(
                SettingsToggleTarget::DebugStepUpLog,
                "段差昇段ログ",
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
                ("ゲーム", "Cold Colosseum"),
                ("エンジン", "Bevy"),
                ("作者", "kaken_I3"),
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
                children![(
                    Text::new("README を開く"),
                    f(20.0),
                    TextColor(Color::srgb(0.65, 0.75, 0.95)),
                )],
            ));
        });
}
