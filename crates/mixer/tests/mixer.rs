use std::time::Duration;

use dryverpunk_mixer::{Clip, Envelope, Force, Leads, Mixer, Signal, Track, TrackId, WaveShape};

const DT: Duration = Duration::from_millis(1);

fn track(signal: Signal) -> Track {
    Track {
        name: String::from("test"),
        signal,
        envelope: Envelope::default(),
        volume: 1.0,
        guaranteed: 0.0,
        steps_back: false,
    }
}

fn square(hz: f32, decay_ms: u64) -> Track {
    Track {
        envelope: Envelope {
            decay: Duration::from_millis(decay_ms),
            ..Envelope::default()
        },
        ..track(Signal::Wave {
            shape: WaveShape::Square,
            hz,
        })
    }
}

fn mixer<const N: usize>(tracks: [Track; N]) -> (Mixer, [TrackId; N]) {
    let mut mixer = Mixer::default();
    let ids = tracks.map(|track| mixer.add(track));
    (mixer, ids)
}

fn run(mixer: &mut Mixer, ms: usize) -> Vec<f32> {
    (0..ms).map(|_| mixer.tick(DT).0).collect()
}

fn strongest(forces: &[f32]) -> f32 {
    forces.iter().fold(0.0, |max, force| force.abs().max(max))
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.005
}

#[test]
fn a_hit_dies_away_to_five_percent_and_ends() {
    let (mut mixer, [rattle]) = mixer([square(12.0, 500)]);
    mixer.hit(rattle, Force(0.8));
    let forces = run(&mut mixer, 2000);
    assert_eq!(forces[0], 0.8);
    assert!(close(forces[500].abs(), 0.04), "{}", forces[500]);
    assert!(mixer.is_silent());
}

#[test]
fn a_hit_rises_holds_and_then_lets_go() {
    let (mut mixer, [push]) = mixer([Track {
        envelope: Envelope {
            rise: Duration::from_millis(100),
            hold: Duration::from_millis(50),
            decay: Duration::from_millis(100),
        },
        ..track(Signal::Steady)
    }]);
    mixer.hit(push, Force(-0.6));
    let forces = run(&mut mixer, 400);
    assert!(close(forces[49], -0.3), "{}", forces[49]);
    assert!(close(forces[148], -0.6), "{}", forces[148]);
    assert!(close(forces[250], -0.03), "{}", forces[250]);
}

#[test]
fn a_held_force_follows_and_releases_with_the_envelope() {
    let (mut mixer, [road]) = mixer([Track {
        envelope: Envelope {
            decay: Duration::from_millis(100),
            ..Envelope::default()
        },
        ..track(Signal::Steady)
    }]);
    mixer.hold(road, Force(0.4));
    assert_eq!(run(&mut mixer, 1000)[999], 0.4);
    mixer.hold(road, Force(0.0));
    assert!(close(run(&mut mixer, 100)[99], 0.02));
    run(&mut mixer, 200);
    assert!(mixer.is_silent());
}

#[test]
fn a_changing_strength_and_pitch_does_not_start_the_wave_over() {
    let (mut mixer, [buzz]) = mixer([square(10.0, 0)]);
    let mut sides = [0, 0];
    for tick in 0..1000 {
        mixer.hold(buzz, Force(if tick % 2 == 0 { 0.2 } else { 0.3 }));
        mixer.set_hz(buzz, if tick % 2 == 0 { 10.0 } else { 11.0 });
        sides[usize::from(mixer.tick(DT).0 > 0.0)] += 1;
    }
    assert!(sides.iter().all(|&ticks| ticks > 400), "{sides:?}");
}

#[test]
fn two_hits_add_in_step_and_cancel_half_a_wave_apart() {
    let (mut mixer, [rattle]) = mixer([square(10.0, 100_000)]);
    mixer.hit(rattle, Force(0.2));
    mixer.hit(rattle, Force(0.2));
    assert!(close(strongest(&run(&mut mixer, 200)), 0.4));
    mixer.stop();
    mixer.hit(rattle, Force(0.2));
    run(&mut mixer, 50);
    mixer.hit(rattle, Force(0.2));
    let apart = run(&mut mixer, 200);
    let cancelled = apart.iter().filter(|force| force.abs() < 0.01).count();
    assert!(cancelled > 180, "{cancelled}");
}

#[test]
fn the_oldest_hit_makes_room_first_and_only_as_much_as_needed() {
    let lasting = || Track {
        envelope: Envelope {
            hold: Duration::from_secs(1),
            ..Envelope::default()
        },
        ..track(Signal::Steady)
    };
    let (mut mixer, [old, middle, new]) = mixer([(); 3].map(|()| lasting()));
    mixer.hit(old, Force(0.5));
    mixer.hit(middle, Force(0.4));
    mixer.hit(new, Force(0.3));
    assert!(close(mixer.tick(DT).0, 1.0));
    let kept: Vec<f32> = mixer.channels().iter().map(|c| c.level().kept).collect();
    assert!(close(kept[0], 0.6) && kept[1..] == [1.0, 1.0], "{kept:?}");
}

#[test]
fn held_forces_make_room_before_hits_and_the_first_track_first() {
    let (mut mixer, [first, second, hit]) = mixer([
        track(Signal::Steady),
        track(Signal::Steady),
        square(10.0, 100_000),
    ]);
    mixer.hit(hit, Force(0.5));
    mixer.hold(second, Force(0.3));
    mixer.hold(first, Force(0.6));
    mixer.tick(DT);
    let strengths = mixer.channels().iter().map(|c| c.level().strength);
    let strengths: Vec<f32> = strengths.collect();
    assert!(close(strengths[0], 0.2), "{strengths:?}");
    assert!(close(strengths[1], 0.3) && close(strengths[2], 0.5));
}

#[test]
fn a_quieter_mixer_makes_less_room() {
    let (mut mixer, [first, second]) = mixer([(); 2].map(|()| track(Signal::Steady)));
    mixer.hold(first, Force(0.8));
    mixer.hold(second, Force(0.8));
    assert!(close(mixer.tick(DT).0, 1.0));
    mixer.volume = 0.5;
    assert!(close(mixer.tick(DT).0, 0.8));
    assert_eq!(mixer.channels()[0].level().kept, 1.0);
}

#[test]
fn what_is_left_of_the_hits_falls_with_them() {
    let (mut mixer, [rattle]) = mixer([square(10.0, 500)]);
    mixer.hold(rattle, Force(0.3));
    assert_eq!(mixer.hits_left(rattle), Force::ZERO);
    mixer.hit(rattle, Force(-0.8));
    assert_eq!(mixer.hits_left(rattle), Force(-0.8));
    run(&mut mixer, 501);
    assert!(close(mixer.hits_left(rattle).0, -0.04));
}

#[test]
fn a_guaranteed_share_is_kept_and_free_while_unused() {
    let steering = Track {
        guaranteed: 0.4,
        ..track(Signal::Steady)
    };
    let (mut mixer, [steering, hit]) = mixer([steering, track(Signal::Steady)]);
    mixer.hold(steering, Force(0.8));
    mixer.hold(hit, Force(1.0));
    mixer.tick(DT);
    assert!(close(mixer.channels()[0].level().force.0, 0.4));
    assert!(close(mixer.channels()[1].level().force.0, 0.6));
    mixer.hold(steering, Force(0.0));
    mixer.tick(DT);
    assert!(close(mixer.channels()[1].level().force.0, 1.0));
}

#[test]
fn the_strongest_leads_and_the_others_step_back() {
    let background = || Track {
        steps_back: true,
        ..track(Signal::Steady)
    };
    let (mut mixer, [first, second, other]) =
        mixer([background(), background(), track(Signal::Steady)]);
    mixer.leads = Leads {
        count: 1,
        rest: 0.5,
    };
    let forces = |mixer: &mut Mixer| {
        run(mixer, 500);
        mixer
            .channels()
            .iter()
            .map(|channel| channel.level().force.0)
            .collect::<Vec<_>>()
    };
    mixer.hold(first, Force(0.2));
    mixer.hold(other, Force(0.1));
    assert!(close(forces(&mut mixer)[0], 0.2), "alone it leads");
    mixer.hold(second, Force(0.22));
    let now = forces(&mut mixer);
    assert!(
        close(now[0], 0.2) && close(now[1], 0.11),
        "not clearly stronger"
    );
    mixer.hold(second, Force(0.4));
    let now = forces(&mut mixer);
    assert!(close(now[0], 0.1) && close(now[1], 0.4) && close(now[2], 0.1));
    mixer.hold(second, Force(0.0));
    assert!(close(forces(&mut mixer)[0], 0.2));
}

#[test]
fn muted_and_not_solo_tracks_are_silent_and_take_no_room() {
    let (mut mixer, [first, second]) = mixer([(); 2].map(|()| track(Signal::Steady)));
    mixer.hold(first, Force(0.7));
    mixer.hold(second, Force(0.9));
    mixer.channel_mut(second).muted = true;
    assert_eq!(mixer.tick(DT).0, 0.7);
    mixer.channel_mut(second).muted = false;
    mixer.channel_mut(second).solo = true;
    assert_eq!(mixer.tick(DT).0, 0.9);
}

#[test]
fn the_force_is_never_past_full_or_not_a_number() {
    let (mut mixer, [push, broken]) = mixer([(); 2].map(|()| track(Signal::Steady)));
    mixer.volume = 3.0;
    mixer.hold(push, Force(-0.9));
    assert_eq!(mixer.tick(DT).0, -1.0);
    mixer.volume = 1.0;
    mixer.hit(push, Force(f32::NAN));
    mixer.hold(broken, Force(0.5));
    mixer.channel_mut(broken).track.volume = f32::NAN;
    assert_eq!(mixer.tick(DT).0, -0.9);
}

#[test]
fn a_hit_clip_ends_and_a_held_one_starts_over() {
    let clip = Signal::Clip(Clip {
        samples: [0.5, -0.5].into(),
        sample_time: DT,
    });
    let lasting = Envelope {
        hold: Duration::from_secs(1),
        ..Envelope::default()
    };
    let (mut mixer, [clip]) = mixer([Track {
        envelope: lasting,
        ..track(clip)
    }]);
    mixer.hit(clip, Force(1.0));
    assert_eq!(run(&mut mixer, 4), [0.5, -0.5, 0.0, 0.0]);
    mixer.hold(clip, Force(1.0));
    assert_eq!(run(&mut mixer, 4), [0.5, -0.5, 0.5, -0.5]);
}
