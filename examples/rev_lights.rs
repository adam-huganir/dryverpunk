//! Rev-light probe (docs/hardware/g923.md#rev-lights): opens the G923 (Xbox) rev lights over
//! HID++ and sweeps them up and down, then blinks them. Run with G HUB running and again
//! with it quit, to see whether it interferes.

use std::thread::sleep;
use std::time::Duration;

use dryverpunk::leds::{RevLights, MAX_LEVEL};

fn main() -> windows::core::Result<()> {
    let mut lights = RevLights::open()?;
    println!(
        "opened; rev-light feature at index {:#04X}",
        lights.feature_index()
    );
    let step = Duration::from_millis(100);
    for _ in 0..2 {
        for level in (0..=MAX_LEVEL).chain((0..MAX_LEVEL).rev()) {
            println!("level {level}");
            lights.set(level)?;
            sleep(step);
        }
    }
    println!("blink");
    for i in 0..20 {
        lights.set(if i % 2 == 0 { MAX_LEVEL } else { 0 })?;
        sleep(step);
    }
    println!("hold level 5 for 10 s (does it stay lit without refreshes?)");
    lights.set(5)?;
    sleep(Duration::from_secs(10));
    println!("done");
    Ok(())
}
