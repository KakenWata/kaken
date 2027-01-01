use super::super::GameSettings;
use super::super::components::*;
use super::super::panel::{SLIDER_THUMB_SIZE, SLIDER_TRAVEL};
use super::super::persistence::sanitize_volume;
use bevy::prelude::*;
use bevy::ui_widgets::{SliderThumb, SliderValue};

fn volume_percent(value: f32) -> String {
    format!("{}%", (sanitize_volume(value) * 100.0).round() as i32)
}

fn volume_slider_target_value(settings: &GameSettings, target: VolumeSliderTarget) -> f32 {
    match target {
        VolumeSliderTarget::Master => settings.master_volume,
        VolumeSliderTarget::Bgm => settings.bgm_volume,
        VolumeSliderTarget::Sfx => settings.sfx_volume,
        VolumeSliderTarget::Ambience => settings.ambient_volume,
    }
}

fn set_volume_slider_target_value(
    settings: &mut GameSettings,
    target: VolumeSliderTarget,
    value: f32,
) {
    let value = sanitize_volume(value);
    match target {
        VolumeSliderTarget::Master => settings.master_volume = value,
        VolumeSliderTarget::Bgm => settings.bgm_volume = value,
        VolumeSliderTarget::Sfx => settings.sfx_volume = value,
        VolumeSliderTarget::Ambience => settings.ambient_volume = value,
    }
}

/// スライダーのドラッグ/トラッククリックで変化した SliderValue を
/// GameSettings へ書き戻し、つまみとフィルの見た目を更新する。
/// GameSettings→スライダー方向は sync_volume_sliders が担当し、
/// 値が同じ場合は書き戻さないため変更検知ループにはならない。
pub fn volume_slider_interaction(
    mut settings: ResMut<GameSettings>,
    sliders: Query<(&VolumeSlider, Ref<SliderValue>, &Children), Changed<SliderValue>>,
    mut parts: Query<(&mut Node, Has<VolumeSliderFill>, Has<SliderThumb>)>,
    mut texts: Query<(&VolumeSliderValueText, &mut Text)>,
) {
    for (slider, value, children) in &sliders {
        // 初期追加時の SliderValue は設定同期前なので、ユーザー操作として扱わない。
        if value.is_added() {
            continue;
        }
        let target = slider.0;
        let value = sanitize_volume(value.0);
        if (volume_slider_target_value(&settings, target) - value).abs() > f32::EPSILON {
            set_volume_slider_target_value(&mut settings, target, value);
        }

        // フィルはつまみ中心まで、つまみはトラック左端基準でトラベル位置。
        let fill_width = value * SLIDER_TRAVEL + SLIDER_THUMB_SIZE * 0.5;
        let thumb_left = value * SLIDER_TRAVEL;
        for child in children.iter() {
            if let Ok((mut node, is_fill, is_thumb)) = parts.get_mut(child) {
                if is_fill {
                    node.width = Val::Px(fill_width);
                } else if is_thumb {
                    node.left = Val::Px(thumb_left);
                }
            }
        }
    }

    // 値テキストはスライダー変化時にまとめて更新する。
    for (marker, mut text) in &mut texts {
        **text = volume_percent(volume_slider_target_value(&settings, marker.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adding_a_volume_slider_does_not_overwrite_loaded_settings() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(GameSettings {
                master_volume: 0.6,
                ..default()
            })
            .add_systems(Update, volume_slider_interaction);

        let slider = app
            .world_mut()
            .spawn((VolumeSlider(VolumeSliderTarget::Master), SliderValue(0.0)))
            .id();
        app.world_mut().spawn((Node::default(), ChildOf(slider)));

        app.update();
        assert_eq!(app.world().resource::<GameSettings>().master_volume, 0.6);

        app.world_mut().entity_mut(slider).insert(SliderValue(0.25));
        app.update();
        assert_eq!(app.world().resource::<GameSettings>().master_volume, 0.25);
    }
}

/// GameSettings が外部要因(ron ホットリロード・Inspector・リセット・
/// パネル再表示)で変わったとき、スライダーの値と表示テキストへ反映する。
/// SliderValue は immutable コンポーネントなので Commands で置き換える。
pub fn sync_volume_sliders(
    settings: Res<GameSettings>,
    panel_visibility: Query<&Visibility, (With<SettingsPanel>, Changed<Visibility>)>,
    added_sliders: Query<(), Added<VolumeSlider>>,
    sliders: Query<(Entity, &VolumeSlider, &SliderValue)>,
    mut texts: Query<(&VolumeSliderValueText, &mut Text)>,
    mut commands: Commands,
) {
    if !settings.is_changed() && panel_visibility.is_empty() && added_sliders.is_empty() {
        return;
    }

    for (entity, slider, value) in &sliders {
        let target_value = sanitize_volume(volume_slider_target_value(&settings, slider.0));
        if (value.0 - target_value).abs() > f32::EPSILON {
            commands.entity(entity).insert(SliderValue(target_value));
        }
    }
    for (marker, mut text) in &mut texts {
        **text = volume_percent(volume_slider_target_value(&settings, marker.0));
    }
}
