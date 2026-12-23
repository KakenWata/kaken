use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Component)]
pub enum SkillType {
    Attack,
    /// Right mouse button - edge-triggered parry only (no hold-guard).
    Parry,
    MagicA,
    MagicB,
}

impl SkillType {
    /// ボタン最背面の共通ベース画像（after/back.png）。
    fn back_image_path(&self) -> &'static str {
        "hud/buttons/after/back.png"
    }

    /// アイコン最前面に重ねるスキル別画像（after/*_click.png）。
    fn label_image_path(&self) -> &'static str {
        match self {
            SkillType::Attack => "hud/buttons/after/l_click.png",
            SkillType::Parry => "hud/buttons/after/r_click.png",
            SkillType::MagicA => "hud/buttons/after/q_click.png",
            SkillType::MagicB => "hud/buttons/after/e_click.png",
        }
    }

    fn navigation_image_path(&self) -> &'static str {
        match self {
            SkillType::Attack => "hud/buttons/after/navi/l_navi.png",
            SkillType::Parry => "hud/buttons/after/navi/r_navi.png",
            SkillType::MagicA => "hud/buttons/after/navi/q_navi.png",
            SkillType::MagicB => "hud/buttons/after/navi/e_navi.png",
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
pub(crate) struct SkillButtonLabel;

#[derive(Component)]
pub(crate) struct SkillButtonNavigation;

#[derive(Component)]
pub struct SkillCooldownText;

const SKILL_NAVIGATION_ICON_SIZE: f32 = 16.0;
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

/// スキルアイコンに重ねる円形チャージ表示。
/// テクスチャは充填率ごとのセルを横に並べたもので、
/// `ImageNode::rect` でセルを切り替えて表示する。
#[derive(Component)]
pub(crate) struct SkillChargeSweep;

/// クールダウン中にアイコン全面を覆う暗い円盤。
#[derive(Component)]
pub(crate) struct SkillCooldownShade;

/// Parry re-input cooldown [s]（combat::PARRY_COOLDOWN_SECS と一致）。
const PARRY_COOLDOWN_SECS: f32 = crate::gameplay::character::PARRY_COOLDOWN_SECS;
/// Parry stamina cost [s]（combat::PARRY_STAMINA_COST と一致）。
/// スタミナ不足時はアイコンを使用不可表示にするために参照する。
const PARRY_STAMINA_COST: f32 = crate::gameplay::character::PARRY_STAMINA_COST;

/// 円形チャージの分割数（セル数）。
/// 充填率0.0→1.0をこの数だけの段階で表現する。
const CHARGE_SWEEP_STEPS: u32 = 32;
/// 各セルの一辺[px]。
const CHARGE_SWEEP_CELL: u32 = 32;
/// スキルごとのチャージ色。
/// 参照画像（Gear of Ages）の配色に合わせ、
/// Parry=金 / MagicA=緑 / MagicB=黄緑。基本攻撃は対象外。
fn skill_charge_color(skill_type: SkillType) -> Color {
    match skill_type {
        SkillType::Parry => Color::srgba(1.0, 0.85, 0.3, 0.72),
        SkillType::MagicA => Color::srgba(0.38, 0.94, 0.56, 0.72),
        SkillType::MagicB => Color::srgba(0.85, 0.94, 0.38, 0.72),
        SkillType::Attack => Color::NONE,
    }
}

/// スキルアイコンの一辺[px]。
/// 基本攻撃は固定64px。パリィ・魔法は「クールタイム」が
/// 長いほど大きく表示する（Parry=0.9s、MagicA=3.0s、MagicB=5.0s）。
fn skill_icon_size(skill_type: SkillType) -> f32 {
    match skill_type {
        SkillType::Attack => 64.0,
        SkillType::Parry => 72.0,
        SkillType::MagicA => 84.0,
        SkillType::MagicB => 96.0,
    }
}

/// 充填率 `fraction`（0.0=空、1.0=満タン）に対応する
/// スイープテクスチャのセルindexを返す。
fn charge_sweep_cell(fraction: f32) -> Option<u32> {
    if !(fraction > 0.0) {
        return None;
    }
    let cell = (fraction.clamp(0.0, 1.0) * (CHARGE_SWEEP_STEPS - 1) as f32).round() as u32;
    Some(cell.min(CHARGE_SWEEP_STEPS - 1))
}

/// 円形チャージのスプライトシートを生成する。
/// 横に CHARGE_SWEEP_STEPS 個のセルを並べ、セル k は
/// 「下から k/(STEPS-1) の高さまで満たした」状態を表す
/// （外側は円形にクリップ、上端はソフトなエッジ）。
fn charge_sweep_image() -> Image {
    let width = CHARGE_SWEEP_STEPS * CHARGE_SWEEP_CELL;
    let height = CHARGE_SWEEP_CELL;
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let c = CHARGE_SWEEP_CELL as f32;
    let steps = CHARGE_SWEEP_STEPS as f32;

    for step in 0..CHARGE_SWEEP_STEPS {
        // このセルが表す充填率（0=空、1=全面）。
        let coverage = step as f32 / (steps - 1.0);
        for y in 0..CHARGE_SWEEP_CELL {
            for x in 0..CHARGE_SWEEP_CELL {
                let nx = (x as f32 + 0.5) / c * 2.0 - 1.0;
                // 下端=0、上端=1 の高さ割合。
                let height_frac = (y as f32 + 0.5) / c;
                let r = (nx * nx + (height_frac * 2.0 - 1.0).powi(2)).sqrt();
                if r > 1.0 {
                    continue;
                }
                // 下から coverage の高さまで塗る。境界は約1.5pxの
                // ソフトなグラデーションで滑らかにし、円周も同様にぼかす。
                let fill = ((coverage - (1.0 - height_frac) + 0.025) / 0.05).clamp(0.0, 1.0);
                let edge = (((1.0 - r) * c) / 1.5).clamp(0.0, 1.0);
                let alpha = fill.min(edge);
                if alpha <= 0.0 {
                    continue;
                }
                let px = (step * CHARGE_SWEEP_CELL + x) as usize * 4;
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

/// クールダウン中にアイコンを覆う暗い円盤テクスチャ（96x96）。
/// 中央はほぼ不透明の黒、縁へ向かってソフトに消える。
/// `ImageNode::color` は黒系にして全面を暗く沈める。
fn cooldown_shade_image() -> Image {
    const SIZE: u32 = 96;
    let mut pixels = vec![0u8; (SIZE * SIZE * 4) as usize];
    let c = SIZE as f32;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let nx = (x as f32 + 0.5) / c * 2.0 - 1.0;
            let ny = (y as f32 + 0.5) / c * 2.0 - 1.0;
            let r = (nx * nx + ny * ny).sqrt();
            if r > 1.0 {
                continue;
            }
            // 内側8割はほぼ均一、外縁だけ約15%の幅でフェードする。
            let alpha = ((1.0 - r) / 0.15).clamp(0.0, 1.0) * 0.62;
            if alpha <= 0.0 {
                continue;
            }
            let idx = ((y * SIZE + x) * 4) as usize;
            pixels[idx] = 0;
            pixels[idx + 1] = 0;
            pixels[idx + 2] = 0;
            pixels[idx + 3] = (alpha * 255.0) as u8;
        }
    }
    Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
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
    // 円形チャージのスプライトシート（全スキルで共有）。
    let charge_sheet = images.add(charge_sweep_image());
    // クールダウン暗幕（全スキルで共有）。
    let shade_tex = images.add(cooldown_shade_image());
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
                        SkillType::Parry,
                        SkillType::MagicA,
                        SkillType::MagicB,
                    ] {
                        spawn_skill_button(
                            container,
                            &asset_server,
                            *skill_type,
                            &charge_sheet,
                            &shade_tex,
                        );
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
    shade_tex: &Handle<Image>,
) {
    let button_handle: Handle<Image> = asset_server.load(skill_type.back_image_path());
    let label_handle: Handle<Image> = asset_server.load(skill_type.label_image_path());
    let navigation_handle: Handle<Image> = asset_server.load(skill_type.navigation_image_path());
    let icon_size = skill_icon_size(skill_type);

    parent
        .spawn((
            SkillButton { skill_type },
            Node {
                position_type: PositionType::Relative,
                width: Val::Px(icon_size),
                height: Val::Px(icon_size + SKILL_NAVIGATION_ICON_SIZE),
                display: Display::Flex,
                ..default()
            },
        ))
        .with_children(|btn| {
            // 最背面: 共通ベース（after/back.png）。
            // 押下色・クールダウン減光はこの画像に適用する。
            btn.spawn((
                SkillButtonIcon,
                ImageNode::new(button_handle),
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(icon_size),
                    height: Val::Px(icon_size),
                    ..default()
                },
            ));
            // 円形チャージ：アイコン全面を覆う下から溜まる充填。
            // 基本攻撃（左クリック）はチャージ表示の対象外。
            if skill_type != SkillType::Attack {
                btn.spawn((
                    SkillChargeSweep,
                    ImageNode::new(cooldown_sheet.clone())
                        .with_color(skill_charge_color(skill_type)),
                    Node {
                        position_type: PositionType::Absolute,
                        // アイコンはボタン幅＝カラム先頭＝上端0pxに配置される。
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        width: Val::Px(icon_size),
                        height: Val::Px(icon_size),
                        ..default()
                    },
                    Visibility::Hidden,
                ));
            }
            // 最前面: スキル別アイコン（after/*_click.png）を全面に重ねる。
            btn.spawn((
                SkillButtonLabel,
                ImageNode::new(label_handle),
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(icon_size),
                    height: Val::Px(icon_size),
                    ..default()
                },
            ));
            // クールダウン中にアイコン全面を覆う暗い円盤。
            // 全要素の最前面に置き、アイコン・円ゲージを一括で暗くする。
            btn.spawn((
                SkillCooldownShade,
                ImageNode::new(shade_tex.clone()),
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(icon_size),
                    height: Val::Px(icon_size),
                    ..default()
                },
                Visibility::Hidden,
            ));
            btn.spawn((
                SkillCooldownText,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                // クールダウン秒数は暗幕越しでも読めるよう控えめなグレー系にする。
                TextColor(Color::srgba(0.72, 0.74, 0.8, 0.95)),
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(4.0),
                    left: Val::Px(4.0),
                    ..default()
                },
                Visibility::Hidden,
            ));
            btn.spawn((
                SkillButtonNavigation,
                ImageNode::new(navigation_handle),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px((icon_size - SKILL_NAVIGATION_ICON_SIZE) * 0.5),
                    top: Val::Px(icon_size),
                    width: Val::Px(SKILL_NAVIGATION_ICON_SIZE),
                    height: Val::Px(SKILL_NAVIGATION_ICON_SIZE),
                    ..default()
                },
            ));
        });
}

pub(crate) fn skill_button_interaction(
    settings: Res<crate::menu::settings::GameSettings>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    buttons: Query<(&SkillButton, &Children)>,
    mut icons: Query<
        &mut ImageNode,
        (
            With<SkillButtonIcon>,
            Without<SkillButtonLabel>,
            Without<SkillCooldownShade>,
        ),
    >,
    // クールダウン時にラベル側も暗くするための最前面アイコン。
    mut labels: Query<
        &mut ImageNode,
        (
            With<SkillButtonLabel>,
            Without<SkillButtonIcon>,
            Without<SkillCooldownShade>,
        ),
    >,
    player_query: Query<&crate::gameplay::Character, With<crate::gameplay::Player>>,
) {
    let Ok(character) = player_query.single() else {
        return;
    };

    for (skill_button, children) in &buttons {
        let is_pressed = match skill_button.skill_type {
            SkillType::Attack => mouse.pressed(MouseButton::Left),
            SkillType::Parry => mouse.pressed(MouseButton::Right),
            SkillType::MagicA => keys.pressed(settings.key_bindings.skill_primary),
            SkillType::MagicB => keys.pressed(settings.key_bindings.skill_secondary),
        };

        // スキルがクールダウン中か確認
        // 通常攻撃はクールタイム自体を廃止したので常に使用可能扱い。
        // パリィは判定窓が開いている間は「発動中」なので暗くせず、
        // クールダウン・空振り硬直・スタミナ不足の時だけ使用不可にする
        // （左下のスタミナゲージ撤去に伴い、可否はアイコン側で示す）。
        let is_on_cooldown = match skill_button.skill_type {
            SkillType::Attack => false,
            SkillType::Parry => {
                character.parry_window <= 0.0
                    && (character.parry_cooldown > 0.0
                        || character.parry_recovery > 0.0
                        || character.parry_stamina < PARRY_STAMINA_COST)
            }
            SkillType::MagicA => character.magic_a_cooldown > 0.0,
            SkillType::MagicB => character.magic_b_cooldown > 0.0,
        };

        for child in children.iter() {
            if let Ok(mut image_node) = icons.get_mut(child) {
                // クールダウン中は暗く、それ以外は色を変えない。
                image_node.color = if is_on_cooldown {
                    Color::srgba(0.3, 0.3, 0.3, 0.5)
                } else if is_pressed {
                    Color::srgba(0.7, 0.85, 1.0, 1.0)
                } else {
                    Color::WHITE
                };
            }
            if let Ok(mut image_node) = labels.get_mut(child) {
                // ラベル（スキル絵）もクールダウン中は全体を暗くする。
                image_node.color = if is_on_cooldown {
                    Color::srgba(0.35, 0.35, 0.4, 0.85)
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
        (
            Or<(With<ComboDisplayText>, With<ComboDisplaySub>)>,
            Without<ComboTimerBg>,
        ),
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
    // 秒数テキストとチャージスイープは別エンティティだが、Visibility を
    // 両方が変更するため Without で disjoint を証明する（B0001対策）。
    // 暗幕も Visibility を触るので同様に除外する。
    mut cooldown_texts: Query<
        (&mut Text, &mut Visibility),
        (
            With<SkillCooldownText>,
            Without<SkillChargeSweep>,
            Without<SkillCooldownShade>,
        ),
    >,
    mut charge_sweeps: Query<
        (&mut ImageNode, &mut Visibility),
        (
            With<SkillChargeSweep>,
            Without<SkillCooldownText>,
            Without<SkillCooldownShade>,
        ),
    >,
    mut shades: Query<
        &mut Visibility,
        (
            With<SkillCooldownShade>,
            Without<SkillCooldownText>,
            Without<SkillChargeSweep>,
        ),
    >,
) {
    let Ok(character) = player_query.single() else {
        return;
    };

    for (skill_button, children) in &buttons {
        // 通常攻撃はクールダウン表示を出さない（攻撃にクールタイムは無い）。
        let (cooldown_value, max_cooldown) = match skill_button.skill_type {
            SkillType::Attack => (0.0, character.attack_max_cooldown),
            SkillType::Parry => (character.parry_cooldown, PARRY_COOLDOWN_SECS),
            SkillType::MagicA => (character.magic_a_cooldown, character.magic_a_max_cooldown),
            SkillType::MagicB => (character.magic_b_cooldown, character.magic_b_max_cooldown),
        };

        // パリィの判定窓が開いている間は「発動中」なので
        // クールダウン秒数も暗幕も出さない（タイミングバー側が残りを示す）。
        let parry_window_open =
            skill_button.skill_type == SkillType::Parry && character.parry_window > 0.0;

        // 円形チャージの充填率（0.0=空、1.0=満タン）。
        // クールダウン系は「回復が進むほど下から溜まる」表現にし、
        // パリィは判定窓の間だけ満タン表示にする。
        let charge_fraction = match skill_button.skill_type {
            SkillType::Attack => None,
            SkillType::Parry => {
                if character.parry_window > 0.0 {
                    // Judgement window open: show a full gold charge.
                    Some(1.0)
                } else if cooldown_value > 0.0 && max_cooldown > 0.0 {
                    Some(1.0 - (cooldown_value / max_cooldown).clamp(0.0, 1.0))
                } else {
                    None
                }
            }
            _ => {
                if cooldown_value > 0.0 && max_cooldown > 0.0 {
                    Some(1.0 - (cooldown_value / max_cooldown).clamp(0.0, 1.0))
                } else {
                    None
                }
            }
        };

        for child in children.iter() {
            let Ok((mut text, mut visibility)) = cooldown_texts.get_mut(child) else {
                continue;
            };

            let (cooldown_text, cooldown_visibility) = if cooldown_value > 0.0 && !parry_window_open
            {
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

        // 円形チャージ：充填率に対応するセルを表示する。
        // パリィ窓の間は満タン、クールダウン中は回復進行度が
        // 下から上へ溜まっていく。
        // 使用可能時（クールダウン無し・パリィ窓なし）は
        // 固有色を薄く重ねて、控えめに点灯させる。
        // 使用可能判定。パリィは判定窓の間を使用可能扱いにし、
        // スタミナ不足・空振り硬直もアイコンの暗幕で示す。
        let usable = match skill_button.skill_type {
            SkillType::Attack => true,
            SkillType::Parry => {
                parry_window_open
                    || (character.parry_cooldown <= 0.0
                        && character.parry_recovery <= 0.0
                        && character.parry_stamina >= PARRY_STAMINA_COST)
            }
            _ => cooldown_value <= 0.0,
        };
        let ready_glow = usable && !parry_window_open;
        let sweep_fraction = if ready_glow {
            Some(1.0)
        } else {
            charge_fraction
        };
        let base_sweep_color = skill_charge_color(skill_button.skill_type);
        // パリィ窓が開いている間は金色に光らせ、
        // 「今が判定タイミング」を一目で分かるようにする。
        let sweep_color = if parry_window_open {
            Color::srgba(1.0, 0.85, 0.3, 0.85)
        } else {
            base_sweep_color
        };

        for child in children.iter() {
            let Ok((mut image, mut vis)) = charge_sweeps.get_mut(child) else {
                continue;
            };
            match sweep_fraction.and_then(charge_sweep_cell) {
                Some(cell) => {
                    let rect = bevy::math::Rect::from_corners(
                        Vec2::new(cell as f32 * CHARGE_SWEEP_CELL as f32, 0.0),
                        Vec2::new(
                            (cell + 1) as f32 * CHARGE_SWEEP_CELL as f32,
                            CHARGE_SWEEP_CELL as f32,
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
            // 発光色の更新（変更があった時だけ書き込む）。
            if image.color != sweep_color {
                image.color = sweep_color;
            }
        }

        // クールダウン中は暗幕（SkillCooldownShade）が全面を覆う。
        for child in children.iter() {
            if let Ok(mut vis) = shades.get_mut(child) {
                let target = if usable {
                    Visibility::Hidden
                } else {
                    Visibility::Visible
                };
                if *vis != target {
                    *vis = target;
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
            SkillType::Parry,
            SkillType::MagicA,
            SkillType::MagicB,
        ];
        let back_images = skills.map(|skill| skill.back_image_path());
        let label_images = skills.map(|skill| skill.label_image_path());
        let navigation_images = skills.map(|skill| skill.navigation_image_path());

        assert_eq!(
            back_images,
            [
                "hud/buttons/after/back.png",
                "hud/buttons/after/back.png",
                "hud/buttons/after/back.png",
                "hud/buttons/after/back.png",
            ]
        );
        assert_eq!(
            label_images,
            [
                "hud/buttons/after/l_click.png",
                "hud/buttons/after/r_click.png",
                "hud/buttons/after/q_click.png",
                "hud/buttons/after/e_click.png",
            ]
        );
        assert_eq!(
            navigation_images,
            [
                "hud/buttons/after/navi/l_navi.png",
                "hud/buttons/after/navi/r_navi.png",
                "hud/buttons/after/navi/q_navi.png",
                "hud/buttons/after/navi/e_navi.png",
            ]
        );
    }
}
