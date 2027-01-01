//! Forced-braking state read from the player vehicle's `PedalController`
//! (`[vehicle + PEDAL_CONTROLLER]`, docs/internals/memory-layout.md).
//!
//! Mirrors `WheeledObject::IsForceBraking`: active when `PedalController.forceBrakesActive`
//! (`+0x20`) is set, or when the secondary flag object at `[vehicle + VEH_FORCE_BRAKE_OBJ]`
//! has bit 2 set at `+0x68`. Validates the `PedalController` back-pointer to `vehicle` and
//! boolean range before trusting either source.

use super::mem::{ptr_at, u8_at, u32_at};
use super::offsets::{
    FORCE_BRAKE_FLAG_BIT, FORCE_BRAKE_FLAGS, PEDAL_CONTROLLER, PEDAL_CONTROLLER_FORCE_BRAKES,
    PEDAL_CONTROLLER_VEHICLE, VEH_FORCE_BRAKE_OBJ,
};

/// Whether the game is force-braking `vehicle`. Returns `false` when not driving or when the
/// `PedalController` layout cannot be validated.
pub fn force_braking(vehicle: usize) -> bool {
    if vehicle == 0 {
        return false;
    }
    let Some(pedals) = ptr_at(vehicle + PEDAL_CONTROLLER) else {
        return false;
    };
    if ptr_at(pedals + PEDAL_CONTROLLER_VEHICLE) != Some(vehicle) {
        return false;
    }
    let Some(active) = u8_at(pedals + PEDAL_CONTROLLER_FORCE_BRAKES) else {
        return false;
    };
    if active > 1 {
        return false;
    }
    if active != 0 {
        return true;
    }
    ptr_at(vehicle + VEH_FORCE_BRAKE_OBJ)
        .and_then(|obj| u32_at(obj + FORCE_BRAKE_FLAGS))
        .is_some_and(|flags| flags & FORCE_BRAKE_FLAG_BIT != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[repr(C, align(8))]
    struct FakePedalController {
        vehicle: usize,
        _pad: [u8; PEDAL_CONTROLLER_FORCE_BRAKES - size_of::<usize>()],
        force_brakes: u8,
    }

    #[repr(C, align(8))]
    struct FakeFlagObj {
        _pad: [u8; FORCE_BRAKE_FLAGS],
        flags: u32,
    }

    #[repr(C, align(8))]
    struct FakeVehicle {
        bytes: [u8; PEDAL_CONTROLLER + size_of::<usize>()],
    }

    impl FakeVehicle {
        fn new() -> Self {
            Self {
                bytes: [0; PEDAL_CONTROLLER + size_of::<usize>()],
            }
        }

        fn set_ptr(&mut self, offset: usize, ptr: usize) {
            self.bytes[offset..offset + size_of::<usize>()].copy_from_slice(&ptr.to_le_bytes());
        }

        fn addr(&self) -> usize {
            self.bytes.as_ptr() as usize
        }
    }

    fn check(vehicle: &FakeVehicle, pedals: &FakePedalController, flag_obj: &FakeFlagObj) -> bool {
        let _ = std::hint::black_box((pedals, flag_obj));
        force_braking(vehicle.addr())
    }

    #[test]
    fn reads_pedal_controller_and_secondary_flag() {
        let mut vehicle = FakeVehicle::new();
        let mut pedals = FakePedalController {
            vehicle: vehicle.addr(),
            _pad: [0; PEDAL_CONTROLLER_FORCE_BRAKES - size_of::<usize>()],
            force_brakes: 0,
        };
        let mut flag_obj = FakeFlagObj {
            _pad: [0; FORCE_BRAKE_FLAGS],
            flags: 0,
        };
        vehicle.set_ptr(PEDAL_CONTROLLER, (&raw mut pedals) as usize);
        vehicle.set_ptr(VEH_FORCE_BRAKE_OBJ, (&raw mut flag_obj) as usize);

        assert!(!force_braking(0));
        assert!(!check(&vehicle, &pedals, &flag_obj));

        pedals.force_brakes = 1;
        assert!(check(&vehicle, &pedals, &flag_obj));

        // Garbage byte in force_brakes rejects the layout.
        pedals.force_brakes = 2;
        flag_obj.flags = FORCE_BRAKE_FLAG_BIT;
        assert!(!check(&vehicle, &pedals, &flag_obj));

        // Secondary flag triggers when PedalController validates as inactive.
        pedals.force_brakes = 0;
        assert!(check(&vehicle, &pedals, &flag_obj));

        // Other bits in the secondary flag object do not trigger.
        flag_obj.flags = !FORCE_BRAKE_FLAG_BIT;
        assert!(!check(&vehicle, &pedals, &flag_obj));

        // Wrong back-pointer rejects both sources.
        flag_obj.flags = FORCE_BRAKE_FLAG_BIT;
        pedals.force_brakes = 1;
        pedals.vehicle = vehicle.addr() + 8;
        assert!(!check(&vehicle, &pedals, &flag_obj));
    }
}
