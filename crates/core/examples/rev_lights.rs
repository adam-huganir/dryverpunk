//! Rev-light probe (docs/using/hardware/g923.md#rev-lights): sweeps the wheel's rev lights up and
//! down, then blinks them, through the Logitech driver: a DirectInput escape on the wheel
//! device (`Wheel::play_leds`, the path behind the Logitech SDK's `LogiPlayLedsDInput`).
//! Needs G HUB running. It opens the wheel the way the plugin does but plays no force.

mod common;

use std::thread::sleep;
use std::time::Duration;

use dryverpunk::directinput::Wheel;
use windows::core::Result;

/// The first light at 0.1, all lit from just below 0.9. Over the red line the driver keeps
/// them all lit (it doesn't flash them on the G923), so the probe blinks them the
/// way the plugin does: all lit, then dark, every 100 ms.
fn driver() -> Result<()> {
    let mut wheel = Wheel::open(common::hidden_window("Dryverpunk rev-light probe")?)?;
    println!("opened {} ({})", wheel.info().name, wheel.profile().name);
    let step = Duration::from_millis(100);
    let (first, red) = (0.1, 0.9);
    for _ in 0..2 {
        for i in (0..=10).chain((0..10).rev()) {
            let rpm = i as f32 / 10.0;
            println!("rpm {rpm:.1}");
            wheel.play_leds(rpm, first, red)?;
            sleep(step);
        }
    }
    println!("over the red line for 3 s, blinking as the plugin does");
    for i in 0..30 {
        wheel.play_leds(if i % 2 == 0 { 1.0 } else { 0.0 }, first, red)?;
        sleep(step);
    }
    println!("hold rpm 0.5 for 10 s (does it stay lit without refreshes?)");
    wheel.play_leds(0.5, first, red)?;
    sleep(Duration::from_secs(10));
    wheel.play_leds(0.0, first, red)?;
    println!("done");
    Ok(())
}

fn main() -> Result<()> {
    driver()
}
