use super::{DragonBehavior, DragonBehaviorState};
use crate::gameplay::{Dragon, PauseMenuState};
use bevy::prelude::*;

#[derive(Component)]
pub struct PlaceholderAnimator {
    pub current_act: Option<super::DragonAct>,
    pub flash_timer: f32,
    pub scale_pulse_timer: f32,
}

impl Default for PlaceholderAnimator {
    fn default() -> Self {
        Self {
            current_act: None,
            flash_timer: 0.0,
            scale_pulse_timer: 0.0,
        }
    }
}

pub fn update_placeholder_animator(
    time: Res<Time>,
    pause_menu: Res<PauseMenuState>,
    mut dragon_query: Query<
        (&mut PlaceholderAnimator, &DragonBehavior, &mut Transform),
        With<Dragon>,
    >,
) {
    if pause_menu.open {
        return;
    }

    for (mut animator, behavior, mut transform) in dragon_query.iter_mut() {
        let dt = time.delta_secs();

        match behavior.state {
            DragonBehaviorState::Telegraph(act) => {
                if animator.current_act != Some(act) {
                    animator.current_act = Some(act);
                    animator.flash_timer = 0.5;
                    animator.scale_pulse_timer = behavior.state_timer;
                }
            }
            DragonBehaviorState::Attack(_) => {
                animator.current_act = None;
            }
            _ => {
                animator.current_act = None;
            }
        }

        if animator.flash_timer > 0.0 {
            animator.flash_timer -= dt;
            let flash_intensity = (animator.flash_timer / 0.5).sin().abs();
            let pulse = 1.0 + flash_intensity * 0.1;
            transform.scale = Vec3::splat(0.5 * pulse);
        } else {
            transform.scale = Vec3::splat(0.5);
        }

        if animator.current_act.is_some() && animator.scale_pulse_timer > 0.0 {
            animator.scale_pulse_timer -= dt;
            let pulse = 1.0 + (animator.scale_pulse_timer * 3.0).sin() * 0.05;
            transform.scale = Vec3::splat(0.5 * pulse);
        }
    }
}
