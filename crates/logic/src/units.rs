//! The units a driver sees. Inside the code a speed is in m/s.

const M_S_PER_KM_H: f32 = 1.0 / 3.6;
const M_S_PER_MPH: f32 = 0.447_04;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SpeedUnit {
    #[default]
    KmH,
    Mph,
}

impl SpeedUnit {
    pub const fn from_m_s(self, speed_m_s: f32) -> f32 {
        speed_m_s / self.m_s()
    }

    pub const fn to_m_s(self, speed: f32) -> f32 {
        speed * self.m_s()
    }

    /// One of it.
    const fn m_s(self) -> f32 {
        match self {
            Self::KmH => M_S_PER_KM_H,
            Self::Mph => M_S_PER_MPH,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speeds_convert_both_ways() {
        for (unit, speed, speed_m_s) in [
            (SpeedUnit::KmH, 90.0, 25.0),
            (SpeedUnit::Mph, 100.0, 44.704),
        ] {
            assert!((unit.to_m_s(speed) - speed_m_s).abs() < 1e-4, "{unit:?}");
            assert!((unit.from_m_s(speed_m_s) - speed).abs() < 1e-4, "{unit:?}");
        }
    }
}
