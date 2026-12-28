//! The pedals as the game's inputs, which swap when reversing.

/// Under this speed the car counts as stopped.
const STOPPED_SPEED_M_S: f32 = 0.05;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GamePedals {
    pub accelerate: f32,
    pub decelerate: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Rolling {
    Forwards,
    Backwards,
    Stopped,
}

impl Rolling {
    fn from_speed(speed_m_s: f32) -> Self {
        if speed_m_s >= STOPPED_SPEED_M_S {
            Self::Forwards
        } else if speed_m_s <= -STOPPED_SPEED_M_S {
            Self::Backwards
        } else {
            Self::Stopped
        }
    }
}

impl GamePedals {
    pub fn from_pedals(throttle: f32, brake: f32, in_reverse: bool, speed_m_s: f32) -> Self {
        let (mut accelerate, mut decelerate) = if in_reverse {
            (0.0, throttle)
        } else {
            (throttle, 0.0)
        };

        match Rolling::from_speed(speed_m_s) {
            Rolling::Forwards => decelerate = decelerate.max(brake),
            Rolling::Backwards => accelerate = accelerate.max(brake),
            Rolling::Stopped => {}
        }

        Self {
            accelerate,
            decelerate,
        }
    }

    /// The game would brake with the throttle: rolling against the gear, with the gear out.
    pub fn game_brakes_on_throttle(
        gear_not_engaged: bool,
        in_reverse: bool,
        speed_m_s: f32,
    ) -> bool {
        gear_not_engaged // quirk of the cyberpunk implementation where it will brake in neutral
            && ((in_reverse && speed_m_s > 0.0)
                || (!in_reverse && speed_m_s < 0.0))
    }
}
