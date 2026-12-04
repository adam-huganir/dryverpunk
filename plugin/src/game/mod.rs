//! Everything that touches the game: its memory (`mem`, the memory scan), the player's car
//! (state, physics, transmission, steering taper), its native systems, and the input hook
//! that writes the wheel and pedals into the car. Offsets are game 2.5's
//! (docs/internals/memory-layout.md).

pub mod input_hook;
pub mod mem;
pub mod memscan;
pub mod player_vehicle;
pub mod steer_taper;
pub mod systems;
pub mod transmission;
pub mod types;
pub mod wheel_phys;
