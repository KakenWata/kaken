
pub mod animation;
pub mod animation_test;
pub mod attack;
pub mod footsteps;
pub mod ground_stick;
pub mod input;
pub mod look;
pub mod movement;
pub mod skill;
pub mod step_up;
pub mod weapon;
pub(super) mod walking_bob_test;

// Re-export player systems and helpers so `player::player_move` etc. keep working.
pub(in crate::gameplay) use animation::*;
pub(in crate::gameplay) use footsteps::*;
pub(in crate::gameplay) use ground_stick::*;
pub(in crate::gameplay) use look::*;
pub(in crate::gameplay) use movement::*;
pub(in crate::gameplay) use step_up::*;
