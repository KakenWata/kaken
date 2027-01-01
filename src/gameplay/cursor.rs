use crate::AppState;
use crate::gameplay::components::PauseMenuState;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::{CursorGrabMode, CursorIcon, CursorOptions, CustomCursor, CustomCursorImage};

pub struct CursorPlugin;
impl Plugin for CursorPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_black_cursor)
            .add_systems(OnEnter(AppState::StartMenu), cursor_show)
            .add_systems(OnEnter(AppState::InGame), cursor_hide)
            .add_systems(OnExit(AppState::InGame), cursor_show)
            .add_systems(
                Update,
                update_cursor_visible.run_if(in_state(AppState::InGame)),
            );
    }
}

fn setup_black_cursor(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    window: Single<Entity, With<Window>>,
) {
    let handle = images.add(black_cursor_image());
    commands
        .entity(*window)
        .insert(CursorIcon::Custom(CustomCursor::Image(CustomCursorImage {
            handle,
            hotspot: (0, 0),
            ..default()
        })));
}

fn black_cursor_image() -> Image {
    const WIDTH: u32 = 16;
    const HEIGHT: u32 = 22;

    let mut image = Image::new_fill(
        Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 0],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    let mut pixels = vec![0; WIDTH as usize * HEIGHT as usize * 4];

    for y in 0..HEIGHT as i32 {
        for x in 0..WIDTH as i32 {
            let inside = cursor_shape_contains(x, y);
            let outline = !inside
                && (-1..=1).any(|dy| (-1..=1).any(|dx| cursor_shape_contains(x + dx, y + dy)));
            let color = if inside {
                [0, 0, 0, 255]
            } else if outline {
                [255, 255, 255, 255]
            } else {
                [0, 0, 0, 0]
            };
            let offset = ((y as u32 * WIDTH + x as u32) * 4) as usize;
            pixels[offset..offset + 4].copy_from_slice(&color);
        }
    }

    image.data = Some(pixels);
    image
}

fn cursor_shape_contains(x: i32, y: i32) -> bool {
    let head = (0..=14).contains(&y) && (0..=(y + 1) / 2).contains(&x);
    let shaft = (10..22).contains(&y) && (4 + (y - 10) / 2..=6 + (y - 10) / 2).contains(&x);
    head || shaft
}

fn cursor_hide(mut cursor_options: Query<&mut CursorOptions>) {
    if let Ok(mut cursor_option) = cursor_options.single_mut() {
        set_gameplay_cursor_mode(&mut cursor_option, false);
    }
}

fn cursor_show(mut cursor_options: Query<&mut CursorOptions>) {
    if let Ok(mut cursor_option) = cursor_options.single_mut() {
        set_menu_cursor_mode(&mut cursor_option);
    }
}

fn update_cursor_visible(
    mut cursor_options: Query<&mut CursorOptions>,
    pause: Res<PauseMenuState>,
) {
    if let Ok(mut cursor_option) = cursor_options.single_mut() {
        set_gameplay_cursor_mode(&mut cursor_option, pause.open);
    }
}

fn set_gameplay_cursor_mode(cursor_options: &mut CursorOptions, pause_open: bool) {
    cursor_options.visible = pause_open;
    cursor_options.grab_mode = if pause_open {
        CursorGrabMode::None
    } else {
        CursorGrabMode::Locked
    };
}

fn set_menu_cursor_mode(cursor_options: &mut CursorOptions) {
    cursor_options.visible = true;
    cursor_options.grab_mode = CursorGrabMode::None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gameplay_cursor_stays_in_window_and_restores_menu_behavior() {
        let mut cursor_options = CursorOptions::default();

        set_gameplay_cursor_mode(&mut cursor_options, false);
        assert!(!cursor_options.visible);
        assert_eq!(cursor_options.grab_mode, CursorGrabMode::Locked);

        set_gameplay_cursor_mode(&mut cursor_options, true);
        assert!(cursor_options.visible);
        assert_eq!(cursor_options.grab_mode, CursorGrabMode::None);

        set_menu_cursor_mode(&mut cursor_options);
        assert!(cursor_options.visible);
        assert_eq!(cursor_options.grab_mode, CursorGrabMode::None);
    }

    #[test]
    fn black_cursor_has_a_dark_tip_and_transparent_canvas() {
        let image = black_cursor_image();
        let pixels = image.data.as_ref().expect("cursor pixels are generated");

        assert_eq!(image.texture_descriptor.size.width, 16);
        assert_eq!(image.texture_descriptor.size.height, 22);
        assert_eq!(&pixels[..4], &[0, 0, 0, 255]);
        let transparent_pixel = ((21 * 16 + 15) * 4) as usize;
        assert_eq!(
            &pixels[transparent_pixel..transparent_pixel + 4],
            &[0, 0, 0, 0]
        );
    }
}
