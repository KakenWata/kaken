use super::super::persistence::sanitize_color_strength;
use super::super::{DebugAmbientBrightness, GameSettings};
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowMode};

pub fn apply_initial_window_mode(
    settings: Res<GameSettings>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if let Ok(mut window) = windows.single_mut() {
        window.mode = if settings.fullscreen {
            WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
        } else {
            WindowMode::Windowed
        };
    }
}

pub fn apply_window_mode(
    settings: Res<GameSettings>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if !settings.is_changed() {
        return;
    }
    if let Ok(mut window) = windows.single_mut() {
        let desired = if settings.fullscreen {
            WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
        } else {
            WindowMode::Windowed
        };
        if window.mode != desired {
            window.mode = desired;
        }
    }
}

pub fn apply_camera_fov(
    settings: Res<GameSettings>,
    mut cameras: Query<&mut Projection, With<crate::gameplay::ThirdPersonCamera>>,
) {
    let fov = settings.sanitized_fov_radians();
    for mut projection in &mut cameras {
        if let Projection::Perspective(perspective) = &mut *projection {
            perspective.fov = fov;
        }
    }
}

/// 画質プリセットをレンダーリソースとエンティティごとの
/// コンポーネントへ適用する。すべての書き込みは等値チェックで
/// ガードし、すでに一致しているエンティティをdirtyにしない
/// （dirtyになると抽出処理が再実行される）。
pub fn apply_graphics_quality(
    settings: Res<GameSettings>,
    mut shadow_map: ResMut<DirectionalLightShadowMap>,
    mut cascades: Query<&mut CascadeShadowConfig>,
    // スタートメニューのライトは影なし固定のため品質設定の対象外にする
    // （ここで shadow_maps_enabled を上書きすると時計まわりに影が出る）。
    mut lights: Query<&mut DirectionalLight, Without<crate::menu::start::StartMenuRoot>>,
    mut cameras: Query<&mut Msaa>,
    mut ambient_light: ResMut<GlobalAmbientLight>,
    debug_ambient: Res<DebugAmbientBrightness>,
) {
    let quality = settings.graphics_quality;

    let shadow_map_size = quality.shadow_map_size();
    if shadow_map.size != shadow_map_size {
        shadow_map.size = shadow_map_size;
    }

    let cascade_count = quality.cascade_count();
    for mut config in &mut cascades {
        if config.bounds.len() == cascade_count {
            continue;
        }
        // CascadeShadowConfig は計算済みのboundsを保持するため、
        // 既存の距離とオーバーラップを保ったままビルダーで再構築する。
        // 先頭カスケード遠端は1カスケード(=Low)を経由するとboundsから
        // 復元できないため、画質側の既定値を使う。
        let Some(&max_distance) = config.bounds.last() else {
            continue;
        };
        let minimum_distance = config.minimum_distance;
        let overlap_proportion = config.overlap_proportion;
        *config = CascadeShadowConfigBuilder {
            num_cascades: cascade_count,
            minimum_distance,
            maximum_distance: max_distance,
            first_cascade_far_bound: quality.first_cascade_far_bound(),
            overlap_proportion,
        }
        .build();
    }

    let shadows_enabled = quality.shadows_enabled();
    for mut light in &mut lights {
        if light.shadow_maps_enabled != shadows_enabled {
            light.shadow_maps_enabled = shadows_enabled;
        }
    }

    let msaa = if settings.ssao_enabled {
        // SSAO は Msaa::Off が必須（Msaa 有効時はパスがエラーでスキップされる）。
        Msaa::Off
    } else {
        quality.msaa()
    };
    for mut camera_msaa in &mut cameras {
        if *camera_msaa != msaa {
            *camera_msaa = msaa;
        }
    }

    // シャドウが有効な画質では影の中が暗くなりすぎるため、
    // 画質に応じてアンビエント光を強める。
    // Dev タブのデバッグ上書きがあればそちらを優先する。
    let ambient_brightness = debug_ambient
        .0
        .unwrap_or_else(|| quality.ambient_brightness());
    if ambient_light.brightness != ambient_brightness {
        ambient_light.brightness = ambient_brightness;
    }
}

/// Bloom/SSAO を使う HDR カメラと LDR カメラが同じウィンドウを
/// 共有すると 3D 出力が真っ黒になる Bevy の既知問題への対策
/// (bevyengine/bevy#22000)。全カメラに Hdr を保証する。
pub fn ensure_hdr_on_all_cameras(
    mut commands: Commands,
    cameras: Query<Entity, (With<Camera>, Without<bevy::camera::Hdr>)>,
) {
    for entity in &cameras {
        commands.entity(entity).insert(bevy::camera::Hdr);
    }
}

/// Bloom / SSAO / 色の濃さを TPS カメラへ適用する。
/// コンポーネントの付け外しは Commands 経由で行い、
/// 既存コンポーネントの値更新は等値チェックでガードする。
pub fn apply_post_process_settings(
    settings: Res<GameSettings>,
    mut commands: Commands,
    mut cameras: Query<
        (
            Entity,
            Option<&mut bevy::post_process::bloom::Bloom>,
            Option<&mut bevy::pbr::ScreenSpaceAmbientOcclusion>,
            Option<&mut bevy::render::view::ColorGrading>,
            Option<&mut bevy::post_process::effect_stack::Vignette>,
            Option<&mut bevy::post_process::effect_stack::ChromaticAberration>,
            Option<&mut bevy::post_process::motion_blur::MotionBlur>,
            Option<&mut bevy::post_process::dof::DepthOfField>,
        ),
        With<crate::gameplay::camera::TpsCamera>,
    >,
) {
    let color_strength = sanitize_color_strength(settings.color_strength);
    for (entity, bloom, ssao, grading, vignette, chromatic, motion_blur, dof) in &mut cameras {
        match (settings.bloom_enabled, bloom) {
            (true, None) => {
                // Hdr は #[require] で自動追加されるはずだが、
                // コマンド経由の挿入で漏れると抽出クエリ(With<Hdr>)が
                // スキップされて画面が真っ黒になるため明示的に付ける。
                commands
                    .entity(entity)
                    .insert((bevy::camera::Hdr, bevy::post_process::bloom::Bloom::NATURAL));
            }
            (false, Some(_)) => {
                commands
                    .entity(entity)
                    .remove::<bevy::post_process::bloom::Bloom>();
            }
            _ => {}
        }
        match (settings.ssao_enabled, ssao) {
            (true, None) => {
                commands
                    .entity(entity)
                    .insert(bevy::pbr::ScreenSpaceAmbientOcclusion::default());
            }
            (false, Some(_)) => {
                commands
                    .entity(entity)
                    .remove::<bevy::pbr::ScreenSpaceAmbientOcclusion>();
            }
            _ => {}
        }
        match grading {
            Some(mut grading) => {
                if grading.global.post_saturation != color_strength {
                    grading.global.post_saturation = color_strength;
                }
            }
            None => {
                commands
                    .entity(entity)
                    .insert(bevy::render::view::ColorGrading {
                        global: bevy::render::view::ColorGradingGlobal {
                            post_saturation: color_strength,
                            ..default()
                        },
                        ..default()
                    });
            }
        }
        match (settings.vignette_enabled, vignette) {
            (true, None) => {
                commands
                    .entity(entity)
                    .insert(bevy::post_process::effect_stack::Vignette {
                        intensity: 0.35,
                        radius: 0.75,
                        smoothness: 0.6,
                        ..default()
                    });
            }
            (false, Some(_)) => {
                commands
                    .entity(entity)
                    .remove::<bevy::post_process::effect_stack::Vignette>();
            }
            _ => {}
        }
        match (settings.chromatic_aberration_enabled, chromatic) {
            (true, None) => {
                commands.entity(entity).insert(
                    bevy::post_process::effect_stack::ChromaticAberration {
                        intensity: 0.012,
                        max_samples: 4,
                        ..default()
                    },
                );
            }
            (false, Some(_)) => {
                commands
                    .entity(entity)
                    .remove::<bevy::post_process::effect_stack::ChromaticAberration>();
            }
            _ => {}
        }
        match (settings.motion_blur_enabled, motion_blur) {
            (true, None) => {
                commands
                    .entity(entity)
                    .insert(bevy::post_process::motion_blur::MotionBlur {
                        shutter_angle: 0.5,
                        samples: 1,
                    });
            }
            (false, Some(_)) => {
                commands
                    .entity(entity)
                    .remove::<bevy::post_process::motion_blur::MotionBlur>();
            }
            _ => {}
        }
        match (settings.depth_of_field_enabled, dof) {
            (true, None) => {
                commands
                    .entity(entity)
                    .insert(bevy::post_process::dof::DepthOfField {
                        mode: bevy::post_process::dof::DepthOfFieldMode::Gaussian,
                        focal_distance: 7.0,
                        aperture_f_stops: 2.8,
                        ..default()
                    });
            }
            (false, Some(_)) => {
                commands
                    .entity(entity)
                    .remove::<bevy::post_process::dof::DepthOfField>();
            }
            _ => {}
        }
    }
}
