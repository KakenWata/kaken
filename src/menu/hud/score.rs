//! 謌ｦ髣倅ｸｭ縺ｮ繧ｹ繧ｳ繧｢HUD縲・
//!
//! 繝峨Λ繧ｴ繝ｳ蜃ｺ迴ｾ蠕鯉ｼ・RunStats::is_tracking`・峨□縺代∫判髱｢荳企Κ荳ｭ螟ｮ縺ｫ
//! 迴ｾ蝨ｨ縺ｮ繝ｩ繝ｳ縺ｮ繧ｹ繧ｳ繧｢繧偵Μ繧｢繝ｫ繧ｿ繧､繝陦ｨ遉ｺ縺吶ｋ縲ゅΜ繧ｶ繝ｫ繝医→蜷後§
//! `calculate_run_score` 繧剃ｽｿ縺・∫ｵ碁℃譎る俣繧堤樟蝨ｨ蛟､縺ｨ縺励※
//! 謚募ｽｱ繧ｹ繧ｳ繧｢繧貞・縺呻ｼ医け繝ｪ繧｢譎ゅ・遒ｺ螳壼､縺ｨ縺ｯ荳閾ｴ縺励↑縺・ｼ峨・

use bevy::prelude::*;

use crate::UiFont;
use crate::gameplay::run_stats::{self, RunRank, RunStats};
use crate::gameplay::time_attack::RunTimer;

#[derive(Component)]
pub(crate) struct ScoreHudCamera;

/// 繧ｹ繧ｳ繧｢陦ｨ遉ｺ縺ｮ繝ｫ繝ｼ繝医ゅラ繝ｩ繧ｴ繝ｳ謌ｦ髢句ｧ九∪縺ｧ髱櫁｡ｨ遉ｺ縲・
#[derive(Component)]
pub(crate) struct ScoreHudRoot;

#[derive(Component)]
pub(crate) struct ScoreValueText;

#[derive(Component)]
pub(crate) struct ScoreRankText;

const SCORE_COLOR: Color = Color::srgb(0.95, 0.85, 0.45);
const RANK_S_COLOR: Color = Color::srgb(1.0, 0.85, 0.3);
const RANK_A_COLOR: Color = Color::srgb(0.6, 0.85, 1.0);
const RANK_B_COLOR: Color = Color::srgb(0.7, 0.9, 0.6);
const RANK_C_COLOR: Color = Color::srgb(0.6, 0.65, 0.75);

fn rank_color(rank: RunRank) -> Color {
    match rank {
        RunRank::S => RANK_S_COLOR,
        RunRank::A => RANK_A_COLOR,
        RunRank::B => RANK_B_COLOR,
        RunRank::C => RANK_C_COLOR,
    }
}

/// 3譯∝玄蛻・ｊ・医Μ繝ｼ繝繝ｼ繝懊・繝峨→蜷後§陦ｨ險假ｼ峨・
fn format_score(score: u32) -> String {
    let digits = score.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub(crate) fn setup_score_hud(mut commands: Commands, ui_font: Res<UiFont>) {
    commands.spawn((
        ScoreHudCamera,
        Camera2d,
        Camera {
            order: 55,
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));

    commands
        .spawn((
            ScoreHudRoot,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(20.0),
                right: Val::Px(20.0),
                width: Val::Px(300.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                row_gap: Val::Px(2.0),
                padding: UiRect::axes(Val::Px(16.0), Val::Px(10.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BorderColor::all(Color::srgba(0.9, 0.7, 0.3, 0.65)),
            BackgroundColor(Color::srgba(0.02, 0.03, 0.06, 0.82)),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            root.spawn((
                Text::new("SCORE"),
                TextFont {
                    font: FontSource::Handle(ui_font.0.clone()),
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(Color::srgb(0.75, 0.78, 0.85)),
            ));
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Baseline,
                column_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    ScoreValueText,
                    Text::new("0"),
                    TextFont {
                        font: FontSource::Handle(ui_font.0.clone()),
                        font_size: FontSize::Px(40.0),
                        ..default()
                    },
                    TextColor(SCORE_COLOR),
                    // 證励＞閭梧勹縺ｧ繧よ焚蟄励′豐医∪縺ｪ縺・ｈ縺・ｽｱ繧定誠縺ｨ縺吶・
                    TextShadow {
                        offset: Vec2::new(0.0, 2.0),
                        color: Color::srgba(0.0, 0.0, 0.0, 0.85),
                    },
                ));
                row.spawn((
                    ScoreRankText,
                    Text::new("C"),
                    TextFont {
                        font: FontSource::Handle(ui_font.0.clone()),
                        font_size: FontSize::Px(26.0),
                        ..default()
                    },
                    TextColor(RANK_C_COLOR),
                    TextShadow {
                        offset: Vec2::new(0.0, 2.0),
                        color: Color::srgba(0.0, 0.0, 0.0, 0.85),
                    },
                ));
            });
        });
}

/// 繝峨Λ繧ｴ繝ｳ謌ｦ荳ｭ縺縺代せ繧ｳ繧｢繧呈峩譁ｰ繝ｻ陦ｨ遉ｺ縺吶ｋ縲・
/// 蛟､縺悟､峨ｏ縺｣縺滓凾縺縺代ユ繧ｭ繧ｹ繝医ｒ譖ｴ譁ｰ縺励※雋闕ｷ繧呈椛縺医ｋ縲・
pub(crate) fn update_score_hud(
    stats: Res<RunStats>,
    run_timer: Res<RunTimer>,
    mut roots: Query<&mut Visibility, With<ScoreHudRoot>>,
    mut score_texts: Query<&mut Text, (With<ScoreValueText>, Without<ScoreRankText>)>,
    mut rank_texts: Query<
        (&mut Text, &mut TextColor),
        (With<ScoreRankText>, Without<ScoreValueText>),
    >,
    mut last_score: Local<u32>,
) {
    let tracking = stats.is_tracking();
    for mut visibility in &mut roots {
        let want = if tracking {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != want {
            *visibility = want;
        }
    }
    if !tracking {
        *last_score = u32::MAX;
        return;
    }

    // 邨碁℃譎る俣繧堤樟蝨ｨ縺ｮ繧ｯ繝ｪ繧｢繧ｿ繧､繝縺ｨ縺励※謚募ｽｱ繧ｹ繧ｳ繧｢繧定ｨ育ｮ励☆繧九・
    // 繝ｪ繧ｶ繝ｫ繝育｢ｺ螳壼､縺ｯ謦・ｴ譎ゅ・譛邨ゅち繧､繝縺ｧ蜀崎ｨ育ｮ励＆繧後ｋ縲・
    let score = run_stats::calculate_run_score(&stats, run_timer.elapsed_secs);
    if score == *last_score {
        return;
    }
    *last_score = score;

    let rank = run_stats::rank_for_score(score);
    for mut text in &mut score_texts {
        **text = format_score(score);
    }
    for (mut text, mut color) in &mut rank_texts {
        **text = rank.as_str().to_string();
        color.0 = rank_color(rank);
    }
}

pub(crate) fn cleanup_score_hud(
    mut commands: Commands,
    roots: Query<Entity, With<ScoreHudRoot>>,
    cameras: Query<Entity, With<ScoreHudCamera>>,
) {
    for entity in roots.iter().chain(cameras.iter()) {
        commands.entity(entity).despawn();
    }
}
