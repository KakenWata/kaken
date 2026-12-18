use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Component)]
pub enum SkillType {
    Attack,
    Guard,
    MagicA,
    MagicB,
}

impl SkillType {
    fn button_image_path(&self) -> &'static str {
        match self {
            SkillType::Attack => "hud/buttons/L_CLICK_BUTTON.png",
            SkillType::Guard => "hud/buttons/R_CLICK_BUTTON.png",
            SkillType::MagicA => "hud/buttons/Q_KEY_BUTTON.png",
            SkillType::MagicB => "hud/buttons/E_KEY_BUTTON.png",
        }
    }

    fn label_image_path(&self) -> &'static str {
        match self {
            SkillType::Attack => "hud/buttons/L_CLICK.png",
            SkillType::Guard => "hud/buttons/R_CLICK.png",
            SkillType::MagicA => "hud/buttons/Q_KEY.png",
            SkillType::MagicB => "hud/buttons/E_KEY.png",
        }
    }
}

#[derive(Component)]
pub struct SkillButton {
    pub skill_type: SkillType,
}

#[derive(Component)]
pub(crate) struct SkillHudRoot;

#[derive(Component)]
pub(crate) struct SkillHudCamera;

#[derive(Component)]
pub(crate) struct SkillButtonIcon;

#[derive(Component)]
struct SkillButtonLabel;

#[derive(Component)]
pub struct SkillCooldownText;

/// コンボ数表示のラッパー（画面上部中央）。
#[derive(Component)]
pub(crate) struct ComboDisplayRoot;

/// コンボ段数の大きな数字（"x3"）。
#[derive(Component)]
pub(crate) struct ComboDisplayText;

/// コンボの内訳テキスト（"COMBO  DMG 45"）。
#[derive(Component)]
pub(crate) struct ComboDisplaySub;

/// コンボ残り時間バーの背景。
#[derive(Component)]
pub(crate) struct ComboTimerBg;

/// コンボ残り時間バーの塗り（幅が残り時間に比例）。
#[derive(Component)]
pub(crate) struct ComboTimerFill;

/// スキルボタン下部のクールダウン残量バー。
#[derive(Component)]
pub(crate) struct SkillCooldownFill;

/// スキルアイコンを覆う円形クールダウンスイープ。
/// テクスチャは残量割合ごとのセルを横に並べたもので、
/// `ImageNode::rect` でセルを切り替えて表示する。
#[derive(Component)]
pub(crate) struct SkillCooldownSweep;

/// ガードのクールダウン時間 [s]（player/skill.rs の代入値と一致させる）。
const GUARD_COOLDOWN_SECS: f32 = 0.25;

/// 円形クールダウンの分割数（セル数）。
/// 残量1.0→0.0をこの数だけの段階で表現する。
const COOLDOWN_SWEEP_STEPS: u32 = 32;
/// 各セルの一辺[px]。
const COOLDOWN_SWEEP_CELL: u32 = 32;

/// スキルごとのクールダウンスイープ色（基本攻撃は対象外）。
fn skill_cooldown_color(skill_type: SkillType) -> Color {
    match skill_type {
        SkillType::Guard => Color::srgba(0.35, 0.62, 1.0, 0.62),
        SkillType::MagicA => Color::srgba(0.66, 0.42, 1.0, 0.62),
        SkillType::MagicB => Color::srgba(1.0, 0.62, 0.25, 0.62),
        SkillType::Attack => Color::NONE,
    }
}

/// 残量 `remaining`（0.0=使用可能、1.0=フルクールダウン）に対応する
/// スイープテクスチャのセルindexを返す。
fn cooldown_sweep_cell(remaining: f32) -> Option<u32> {
    if !(remaining > 0.0) {
        return None;
    }
    let cell = (remaining.clamp(0.0, 1.0) * (COOLDOWN_SWEEP_STEPS - 1) as f32).round() as u32;
    Some(cell.min(COOLDOWN_SWEEP_STEPS - 1))
}

/// 円形クールダウンのスプライトシートを生成する。
/// 横に COOLDOWN_SWEEP_STEPS 個のセルを並べ、セル k は
/// 「残量 k/(STEPS-1)」を表す：中心から時計回りに残量分だけ
/// 塗りつぶした暗転マスク（外側は透明）。
fn cooldown_sweep_image() -> Image {
    let width = COOLDOWN_SWEEP_STEPS * COOLDOWN_SWEEP_CELL;
    let height = COOLDOWN_SWEEP_CELL;
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let c = COOLDOWN_SWEEP_CELL as f32;
    let steps = COOLDOWN_SWEEP_STEPS as f32;

    for step in 0..COOLDOWN_SWEEP_STEPS {
        // このセルが表す残量割合（0=空、1=全面暗転）。
        let coverage = step as f32 / (steps - 1.0);
        for y in 0..COOLDOWN_SWEEP_CELL {
            for x in 0..COOLDOWN_SWEEP_CELL {
                let nx = (x as f32 + 0.5) / c * 2.0 - 1.0;
                let ny = 1.0 - (y as f32 + 0.5) / c * 2.0;
                let r = (nx * nx + ny * ny).sqrt();
                if r > 1.0 {
                    continue;
                }
                // 上を0として時計回りの角度割合（0.0-1.0）。
                let angle = ny.atan2(nx); // -π(左)..π(右)、上=0付近ではなく右=0
                // atan2 の基準を「上・時計回り」へ変換する。
                let mut frac =
                    (-angle + std::f32::consts::FRAC_PI_2) / (2.0 * std::f32::consts::PI);
                frac = frac.rem_euclid(1.0);
                // 残量 coverage 分だけ暗転させる。境界は1セル分の
                // ソフトなグラデーションで滑らかにする。
                let covered = (coverage - frac) * steps;
                // 円周方向の縁も少しぼかす。
                let edge = (1.0 - r) * steps * 0.5;
                let alpha = covered.min(edge).clamp(0.0, 1.0);
                if alpha <= 0.0 {
                    continue;
                }
                let px = (step * COOLDOWN_SWEEP_CELL + x) as usize * 4;
                let py = y as usize * width as usize * 4;
                let idx = py + px;
                pixels[idx] = 255;
                pixels[idx + 1] = 255;
                pixels[idx + 2] = 255;
                pixels[idx + 3] = (alpha * 255.0) as u8;
            }
        }
    }

    Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

pub(crate) fn setup_skill_hud(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
) {
    // 円形クールダウンのスプライトシート（全スキルで共有）。
    let sweep_sheet = images.add(cooldown_sweep_image());
    commands.spawn((
        SkillHudCamera,
        Camera2d,
        Camera {
            order: 50,
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));

    commands
        .spawn((
            SkillHudRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::FlexEnd,
                align_items: AlignItems::FlexEnd,
                padding: UiRect::new(Val::Px(0.0), Val::Px(20.0), Val::Px(0.0), Val::Px(24.0)),
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn((Node {
                display: Display::Flex,
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::FlexEnd,
                align_items: AlignItems::FlexEnd,
                column_gap: Val::Px(12.0),
                ..default()
            },))
                .with_children(|container| {
                    for skill_type in &[
                        SkillType::Attack,
                        SkillType::Guard,
                        SkillType::MagicA,
                        SkillType::MagicB,
                    ] {
                        spawn_skill_button(container, &asset_server, *skill_type, &sweep_sheet);
                    }
                });
        });

    // コンボ数表示（上部中央）。ドラゴンHPバーの下に配置。
    // 大きな段数数字 + 内訳テキスト + 残り時間バーの3段構成。
    commands
        .spawn((
            ComboDisplayRoot,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(180.0),
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(2.0),
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn((
                ComboDisplayText,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(64.0),
                    ..default()
                },
                TextColor(Color::WHITE),
                Visibility::Hidden,
            ));
            root.spawn((
                ComboDisplaySub,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(Color::srgb(0.75, 0.8, 0.9)),
                Visibility::Hidden,
            ));
            // 残り時間バー：細いトラックの中を金色の塗りが減っていく。
            root.spawn((
                ComboTimerBg,
                Node {
                    width: Val::Px(140.0),
                    height: Val::Px(5.0),
                    margin: UiRect::top(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.15)),
                Visibility::Hidden,
            ))
            .with_children(|bar| {
                bar.spawn((
                    ComboTimerFill,
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(1.0, 0.8, 0.25)),
                ));
            });
        });
}

fn spawn_skill_button(
    parent: &mut ChildSpawnerCommands,
    asset_server: &AssetServer,
    skill_type: SkillType,
    cooldown_sheet: &Handle<Image>,
) {
    let button_handle: Handle<Image> = asset_server.load(skill_type.button_image_path());
    let label_handle: Handle<Image> = asset_server.load(skill_type.label_image_path());

    parent
        .spawn((
            SkillButton { skill_type },
            Node {
                position_type: PositionType::Relative,
                width: Val::Px(72.0),
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                ..default()
            },
        ))
        .with_children(|btn| {
            btn.spawn((
                SkillButtonIcon,
                ImageNode::new(button_handle),
                Node {
                    width: Val::Px(64.0),
                    height: Val::Px(64.0),
                    ..default()
                },
            ));
            // 円形クールダウン：アイコン全面を覆うスイープ。
            // 基本攻撃（左クリック）はクールダウン表示の対象外。
            if skill_type != SkillType::Attack {
                btn.spawn((
                    SkillCooldownSweep,
                    ImageNode::new(cooldown_sheet.clone())
                        .with_color(skill_cooldown_color(skill_type)),
                    Node {
                        position_type: PositionType::Absolute,
                        // アイコン(64x64)はボタン幅72の中央＝左右4px、
                        // カラム先頭＝上端0pxに配置される。
                        left: Val::Px(4.0),
                        top: Val::Px(0.0),
                        width: Val::Px(64.0),
                        height: Val::Px(64.0),
                        ..default()
                    },
                    Visibility::Hidden,
                ));
            }
            btn.spawn((
                SkillButtonLabel,
                ImageNode::new(label_handle),
                Node {
                    width: Val::Px(32.0),
                    height: Val::Px(32.0),
                    ..default()
                },
            ));
            btn.spawn((
                SkillCooldownText,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(Color::srgba(1.0, 0.3, 0.3, 1.0)),
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(4.0),
                    left: Val::Px(4.0),
                    ..default()
                },
                Visibility::Hidden,
            ));
            // クールダウン残量バー：ボタン下端に幅%で残り時間を表示。
            btn.spawn((
                SkillCooldownFill,
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(0.0),
                    left: Val::Px(0.0),
                    width: Val::Percent(0.0),
                    height: Val::Px(5.0),
                    ..default()
                },
                BackgroundColor(Color::srgba(1.0, 0.55, 0.15, 0.9)),
                Visibility::Hidden,
            ));
        });
}

pub(crate) fn skill_button_interaction(
    settings: Res<crate::menu::settings::GameSettings>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    buttons: Query<(&SkillButton, &Children)>,
    mut icons: Query<&mut ImageNode, With<SkillButtonIcon>>,
    player_query: Query<&crate::gameplay::Character, With<crate::gameplay::Player>>,
) {
    let Ok(character) = player_query.single() else {
        return;
    };

    for (skill_button, children) in &buttons {
        let is_pressed = match skill_button.skill_type {
            SkillType::Attack => mouse.pressed(MouseButton::Left),
            SkillType::Guard => mouse.pressed(MouseButton::Right),
            SkillType::MagicA => keys.pressed(settings.key_bindings.skill_primary),
            SkillType::MagicB => keys.pressed(settings.key_bindings.skill_secondary),
        };

        // スキルがクールダウン中か確認
        let is_on_cooldown = match skill_button.skill_type {
            SkillType::Attack => character.attack_cooldown > 0.0,
            SkillType::Guard => character.guard_cooldown > 0.0,
            SkillType::MagicA => character.magic_a_cooldown > 0.0,
            SkillType::MagicB => character.magic_b_cooldown > 0.0,
        };

        for child in children.iter() {
            if let Ok(mut image_node) = icons.get_mut(child) {
                image_node.color = if is_on_cooldown {
                    Color::srgba(0.3, 0.3, 0.3, 0.5)
                } else if is_pressed {
                    Color::srgba(0.7, 0.85, 1.0, 1.0)
                } else {
                    Color::WHITE
                };
            }
        }
    }
}

pub(crate) fn cleanup_skill_hud(
    mut commands: Commands,
    roots: Query<
        Entity,
        Or<(
            With<SkillHudRoot>,
            With<SkillHudCamera>,
            With<ComboDisplayRoot>,
        )>,
    >,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

/// コンボ段数・内訳・残り時間バーを HUD に表示する。
/// `combo_step` が有効な間だけ表示し、段階ごとに色を変えて
/// 最大コンボ(3)では金色にして段階を区別する。
pub(crate) fn update_combo_display(
    player_query: Query<&crate::gameplay::Character, With<crate::gameplay::Player>>,
    mut display_query: Query<
        (
            &mut Text,
            &mut Visibility,
            Option<&mut TextColor>,
            Has<ComboDisplayText>,
        ),
        (Or<(With<ComboDisplayText>, With<ComboDisplaySub>)>, Without<ComboTimerBg>),
    >,
    mut bg_query: Query<&mut Visibility, With<ComboTimerBg>>,
    mut fill_query: Query<(&mut Node, &mut BackgroundColor), With<ComboTimerFill>>,
) {
    let Ok(character) = player_query.single() else {
        return;
    };

    let combo_active = character.combo_step > 0 && character.combo_timer > 0.0;

    // 残り時間バーの塗り幅（0.0-100%）。コンボ非アクティブ時は空。
    let timer_ratio = if combo_active {
        (character.combo_timer / crate::gameplay::player::attack::COMBO_WINDOW).clamp(0.0, 1.0)
    } else {
        0.0
    };
    // タイマーバー背景の表示切替（塗りは子なので親の Visibility に追従する）。
    let bg_visibility = if combo_active {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut visibility in &mut bg_query {
        if *visibility != bg_visibility {
            *visibility = bg_visibility;
        }
    }

    for (mut node, mut bg) in &mut fill_query {
        let width = Val::Percent(timer_ratio * 100.0);
        if node.width != width {
            node.width = width;
        }
        // 残り時間が少ないほど赤みがかった金色に変化させる。
        let target_bg = if timer_ratio < 0.3 {
            BackgroundColor(Color::srgb(1.0, 0.35, 0.25))
        } else {
            BackgroundColor(Color::srgb(1.0, 0.8, 0.25))
        };
        if *bg != target_bg {
            *bg = target_bg;
        }
    }

    for (mut text, mut visibility, text_color, is_count) in &mut display_query {
        let target_visibility = if combo_active {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
        if *visibility != target_visibility {
            *visibility = target_visibility;
        }
        if !combo_active {
            continue;
        }

        let damage = crate::gameplay::player::attack::combo_attack_damage(character.combo_step);
        // このクエリにマッチするのは段数数字か内訳テキストのどちらか。
        let (label, color) = if is_count {
            // 段数数字：ステップが上がるほど色が熱くなる。
            let color = match character.combo_step {
                0..=1 => Color::srgb(0.85, 0.9, 1.0),
                2 => Color::srgb(0.55, 0.85, 1.0),
                _ => Color::srgb(1.0, 0.78, 0.2),
            };
            (format!("x{}", character.combo_step), Some(color))
        } else {
            (format!("COMBO   DMG {}", damage), None)
        };

        if text.0 != label {
            *text = Text::new(label);
        }
        if let (Some(mut current), Some(target)) = (text_color, color) {
            if current.0 != target {
                current.0 = target;
            }
        }
    }
}

pub(crate) fn update_skill_cooldown_display(
    player_query: Query<&crate::gameplay::Character, With<crate::gameplay::Player>>,
    buttons: Query<(&SkillButton, &Children)>,
    // 秒数テキストと残量バーは別エンティティだが、Visibility を
    // 両方が変更するため Without で disjoint を証明する（B0001対策）。
    mut cooldown_texts: Query<
        (&mut Text, &mut Visibility),
        (With<SkillCooldownText>, Without<SkillCooldownFill>),
    >,
    mut cooldown_fills: Query<
        (&mut Node, &mut Visibility, &mut BackgroundColor),
        (With<SkillCooldownFill>, Without<SkillCooldownText>),
    >,
    mut cooldown_sweeps: Query<
        (&mut ImageNode, &mut Visibility),
        (
            With<SkillCooldownSweep>,
            Without<SkillCooldownFill>,
            Without<SkillCooldownText>,
        ),
    >,
) {
    let Ok(character) = player_query.single() else {
        return;
    };

    for (skill_button, children) in &buttons {
        let (cooldown_value, max_cooldown) = match skill_button.skill_type {
            SkillType::Attack => (character.attack_cooldown, character.attack_max_cooldown),
            SkillType::Guard => (character.guard_cooldown, GUARD_COOLDOWN_SECS),
            SkillType::MagicA => (character.magic_a_cooldown, character.magic_a_max_cooldown),
            SkillType::MagicB => (character.magic_b_cooldown, character.magic_b_max_cooldown),
        };

        for child in children.iter() {
            let Ok((mut text, mut visibility)) = cooldown_texts.get_mut(child) else {
                continue;
            };

            let (cooldown_text, cooldown_visibility) = if cooldown_value > 0.0 {
                (
                    format!("{:.1}s", cooldown_value.max(0.0)),
                    Visibility::Visible,
                )
            } else {
                (String::new(), Visibility::Hidden)
            };

            // 変更のない書き込みをスキップ：Text/Visibilityを毎フレーム
            // 変更するとUIテキストのレイアウトと描画抽出が毎フレーム再実行される。
            if text.0 != cooldown_text {
                *text = Text::new(cooldown_text);
            }
            if *visibility != cooldown_visibility {
                *visibility = cooldown_visibility;
            }
        }

        // クールダウン残量バー：残り時間の割合だけ幅を持つ。
        // 残りが少ないほど赤く、長いほど金色に近い色で緊急度を伝える。
        for child in children.iter() {
            let Ok((mut node, mut vis, mut bg)) = cooldown_fills.get_mut(child) else {
                continue;
            };
            let ratio = if cooldown_value > 0.0 && max_cooldown > 0.0 {
                (cooldown_value / max_cooldown).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let target_visibility = if ratio > 0.0 {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            let width = Val::Percent(ratio * 100.0);
            let target_bg = if ratio > 0.6 {
                BackgroundColor(Color::srgba(1.0, 0.55, 0.15, 0.9))
            } else {
                BackgroundColor(Color::srgba(1.0, 0.3, 0.25, 0.9))
            };
            if node.width != width {
                node.width = width;
            }
            if *vis != target_visibility {
                *vis = target_visibility;
            }
            if *bg != target_bg {
                *bg = target_bg;
            }
        }

        // 円形クールダウンスイープ：残量割合に対応するセルを表示する。
        // 残量は「残り時間/最大時間」で、経過ではなく残量をそのまま使う
        // （使用直後=全面暗転、使用可能直前=ほぼ空）。
        let remaining = if max_cooldown > 0.0 {
            cooldown_value / max_cooldown
        } else {
            0.0
        };
        for child in children.iter() {
            let Ok((mut image, mut vis)) = cooldown_sweeps.get_mut(child) else {
                continue;
            };
            match cooldown_sweep_cell(remaining) {
                Some(cell) => {
                    let rect = bevy::math::Rect::from_corners(
                        Vec2::new(cell as f32 * COOLDOWN_SWEEP_CELL as f32, 0.0),
                        Vec2::new(
                            (cell + 1) as f32 * COOLDOWN_SWEEP_CELL as f32,
                            COOLDOWN_SWEEP_CELL as f32,
                        ),
                    );
                    if image.rect != Some(rect) {
                        image.rect = Some(rect);
                    }
                    if *vis != Visibility::Visible {
                        *vis = Visibility::Visible;
                    }
                }
                None => {
                    if *vis != Visibility::Hidden {
                        *vis = Visibility::Hidden;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_assets_follow_requested_hud_order() {
        let skills = [
            SkillType::Attack,
            SkillType::Guard,
            SkillType::MagicA,
            SkillType::MagicB,
        ];
        let button_images = skills.map(|skill| skill.button_image_path());
        let label_images = skills.map(|skill| skill.label_image_path());

        assert_eq!(
            button_images,
            [
                "hud/buttons/L_CLICK_BUTTON.png",
                "hud/buttons/R_CLICK_BUTTON.png",
                "hud/buttons/Q_KEY_BUTTON.png",
                "hud/buttons/E_KEY_BUTTON.png",
            ]
        );
        assert_eq!(
            label_images,
            [
                "hud/buttons/L_CLICK.png",
                "hud/buttons/R_CLICK.png",
                "hud/buttons/Q_KEY.png",
                "hud/buttons/E_KEY.png",
            ]
        );
    }
}
