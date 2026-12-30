use std::path::{Path, PathBuf};
use std::thread;

use dryverpunk_record::drvp::{
    Meta, Schema, Session, Ty, bits16, enumeration, q16, qs16, read, varint,
};

fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "dryverpunk_drvp_{name}_{}.drvp",
        std::process::id()
    ))
}

#[test]
fn writes_streams_events_and_strings_that_read_back() {
    let path = temp_path("session");
    let session = Session::create(&path).unwrap();
    let sink = session.sink().clone();

    let mut fast = Schema::rows("fast", "");
    fast.add("x", Ty::F32, "", "")
        .add("on", Ty::Bool, "", "")
        .add("surface", Ty::Str, "", "");
    let fast = sink.register(&fast);
    let mut slow = Schema::rows("slow", "");
    slow.add("q", q16(0.0, 1.0), "", "");
    let slow = sink.register(&slow);
    let mut log = Schema::events("log", "");
    log.add("level", Ty::U8, "", "").add("msg", Ty::Str, "", "");
    let log = sink.register(&log);

    let worker = {
        let (sink, fast) = (sink.clone(), fast.clone());
        thread::spawn(move || {
            for i in 0..5000 {
                sink.row(&fast, |w| {
                    w.f32(i as f32 * 0.5);
                    w.bool(i % 2 == 0);
                    w.str(if i < 10 { "asphalt" } else { "gravel" });
                });
            }
        })
    };
    for i in 0..10 {
        sink.row(&slow, |w| w.f32(i as f32 / 10.0));
    }
    sink.event(&log, |w| {
        w.int(2);
        w.str("hello");
    });
    sink.meta(&serde_json::json!({"a": 1}));
    worker.join().unwrap();
    let (totals, err) = session.close();
    assert!(err.is_none());
    assert_eq!(
        totals.rows,
        [("fast".to_owned(), 5000), ("slow".to_owned(), 10)]
    );
    assert_eq!(totals.events, 1);

    let file = read::File::parse(&std::fs::read(&path).unwrap()).unwrap();
    assert!(file.complete);
    assert_eq!(file.meta.as_deref(), Some("{\"a\":1}"));
    let rows = file.rows(fast.id(), &fast.columns());
    assert_eq!(rows.len(), 5000);
    let last = &rows[4999];
    assert_eq!(f32::from_le_bytes(last[8..12].try_into().unwrap()), 2499.5);
    assert_eq!(last[12], 0);
    let gravel = u16::from_le_bytes(last[13..15].try_into().unwrap());
    assert_eq!(file.strings()[&gravel], "gravel");
    let times: Vec<u64> = rows
        .iter()
        .map(|r| u64::from_le_bytes(r[..8].try_into().unwrap()))
        .collect();
    assert!(times.windows(2).all(|w| w[0] <= w[1]));
    let events: Vec<_> = file.events.iter().filter(|e| e.0 == log.id()).collect();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].2, [2, 5, b'h', b'e', b'l', b'l', b'o']);
    let _ = std::fs::remove_file(&path);
}

/// `target/drvp-fixture.drvp`, which `scripts/drvp_decode.py --self-test` checks.
#[test]
fn writes_the_decoder_fixture() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/drvp-fixture.drvp");
    let session = Session::create(&path).unwrap();
    let sink = session.sink().clone();
    let mut s = Schema::rows("fixture", "Every channel type");
    s.add("flag", Ty::Bool, "", "")
        .add("count", Ty::U8, "", "")
        .add("neg", Ty::I32, "", "")
        .add("big", Ty::U32, "", "")
        .add("x", Ty::F32, "m", "")
        .add("unit", q16(0.0, 1.0), "", "")
        .add("signed", qs16(1.0), "", "")
        .add("maybe", q16(0.0, 1.0), "", "")
        .add("mode", enumeration(&["a", "b", "c"]), "", "")
        .add(
            "mask",
            bits16(&[
                "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p",
            ]),
            "",
            "",
        )
        .add("surface", Ty::Str, "", "");
    let h = sink.register(&s);
    let mut log = Schema::events("log", "");
    log.add("level", enumeration(&["info", "warn"]), "", "")
        .add("msg", Ty::Str, "", "");
    let log = sink.register(&log);
    let mut meta = Meta::new(&sink);
    meta.section(
        "recording",
        &serde_json::json!({"dryverpunk_version": "fixture", "started_unix": 0, "rate_hz": 60}),
    )
    .section(
        "car",
        &serde_json::json!({
            "name": "Fixture",
            "record": "Vehicle.fixture",
            "layout": "car",
            "axles_m": [1.4, 1.5],
            "spec": {
                "mass_kg": 1500.0,
                "max_wheel_turn_deg": 40.0,
                "engine": {"idle_rpm": 800.0, "max_rpm": 7000.0},
                "gears": [{}, {}, {}],
            },
        }),
    );
    meta.write();
    for i in 0..300i64 {
        sink.row(&h, |w| {
            w.bool(i % 3 == 0);
            w.int(i % 256);
            w.int(-i);
            w.int(i * 100_000);
            w.f32(i as f32 * 0.25);
            w.f32((i % 11) as f32 / 10.0);
            w.f32(if i % 2 == 1 { -0.5 } else { 0.5 });
            w.f32(if i % 7 == 0 { f32::NAN } else { 0.3 });
            w.int(i % 3);
            w.int(1 << (i % 16));
            w.str(if i < 150 { "asphalt" } else { "gravel" });
        });
        if i == 10 {
            sink.event(&log, |w| {
                w.int(0);
                w.str("hello");
            });
        }
    }
    sink.event(&log, |w| {
        w.int(1);
        w.str("w\u{f6}rld");
    });
    let (totals, err) = session.close();
    assert!(err.is_none());
    assert_eq!(totals.rows, [("fixture".to_owned(), 300)]);
}

#[test]
fn a_cut_file_reads_to_its_last_whole_chunk_and_unknown_chunks_are_skipped() {
    let path = temp_path("cut");
    let session = Session::create(&path).unwrap();
    let mut s = Schema::rows("s", "");
    s.add("v", Ty::U16, "", "");
    let h = session.sink().register(&s);
    for i in 0..100 {
        session.sink().row(&h, |w| w.int(i));
    }
    let _ = session.close();
    let whole = std::fs::read(&path).unwrap();
    assert!(read::File::parse(&whole).unwrap().complete);

    let cut = read::File::parse(&whole[..whole.len() - 30]).unwrap();
    assert!(!cut.complete);

    let mut unknown = vec![200u8];
    varint::put(&mut unknown, 3);
    unknown.extend_from_slice(&[1, 2, 3]);
    let mut extra = whole.clone();
    extra.splice(6..6, unknown);
    let skipped = read::File::parse(&extra).unwrap();
    assert!(skipped.complete);
    assert_eq!(skipped.rows(h.id(), &h.columns()).len(), 100);

    assert_eq!(
        read::File::parse(b"nope").unwrap_err(),
        read::Error::NotDrvp
    );
    let _ = std::fs::remove_file(&path);
}
