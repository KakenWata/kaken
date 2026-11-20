#[derive(Debug, Clone, Copy, Default)]
pub struct PlayerNetworkInput {
    pub forward: bool,
    pub backward: bool,
    pub left: bool,
    pub right: bool,
    pub dash: bool,
    pub jump: bool,
    pub skill: bool,
    pub look_yaw_delta: f32,
    pub look_pitch_delta: f32,
}
