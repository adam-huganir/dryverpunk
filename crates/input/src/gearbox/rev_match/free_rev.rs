use dryverpunk_logic::car::EngineSpec;

/// The engine's speed with the clutch disengaged, while rolling in gear.
#[derive(Default)]
pub struct FreeRev {
    rpm: Option<f32>,
}

impl FreeRev {
    /// The engine speed to write.
    pub fn update(
        &mut self,
        active: bool,
        rpm: Option<f32>,
        throttle: f32,
        engine: &EngineSpec,
        dt: f32,
    ) -> Option<f32> {
        todo!()
    }
}
