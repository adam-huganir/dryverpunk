//! Everything that touches the game: its memory (`mem`, the memory scan), the player's car
//! (state, physics, transmission, steering taper), its native systems, and the input hook
//! that writes the wheel and pedals into the car. Every memory offset, and per game build what differs, is in `offsets`
//! (docs/internals/memory-layout.md).

pub mod clutch_hook;
pub mod dash_speed;
pub mod drive_forces;
pub mod engine;
pub mod gear_hook;
pub mod gear_ratios;
pub mod gear_writer;
pub mod input_hook;
pub mod mem;
pub mod memscan;
pub mod offsets;
pub mod pedal_controller;
pub mod player_vehicle;
pub mod resistance;
pub mod shift_sound;
pub mod spec;
pub mod steer_taper;
pub mod systems;
pub mod transmission;
pub mod types;
pub mod wheel_phys;
