//! Implementation checks for hypotheses and finite witnesses in TimeProofs.
//! The optional Lean run is in CI. Ordinary Cargo consumers need no Lean.
use std::fmt::Write;

use stkcraft_time::{calendar, convert, coord, leap, Bdt, Duration, Epoch, LeapSecondTable};

#[test]
fn defining_constants_and_origins_match_the_model() {
    let lsk = LeapSecondTable::builtin().unwrap();
    assert_eq!(lsk.delta_t_a, 32.184);
    assert_eq!(lsk.k, 0.001657);
    assert_eq!(lsk.eb, 0.01671);
    assert_eq!(lsk.m0, 6.239996);
    assert_eq!(lsk.m1, 0.000000199096871);
    assert_eq!(leap::K, lsk.k);
    assert_eq!(coord::L_G, 0.0000000006969290134);
    assert_eq!(coord::L_B, 0.00000001550519768);
    assert_eq!(coord::TDB0, -0.0000655);
    assert_eq!(
        convert::tt_to_tai(0., &lsk),
        Epoch::from_parts(43167, 816000000)
    );
    assert_eq!(convert::gps_to_tai(0.), Epoch::from_parts(-630719981, 0));
    assert_eq!(lsk.delta_at_for_jdn(calendar::GPS_EPOCH_JDN), Some(19));
    assert_eq!(lsk.delta_at_for_jdn(2453737), Some(33));
    assert_eq!(
        Bdt::from_epoch(Epoch::from_parts(189388833, 0))
            .unwrap()
            .total_nanoseconds(),
        0
    );
    for adjacent in lsk.entries().windows(2) {
        assert_eq!(adjacent[1].delta_at - adjacent[0].delta_at, 1);
    }
}

fn amplitudes_ps() -> Vec<u64> {
    // The table spells every amplitude with six fractional digits in
    // microseconds. Sum absolute picoseconds without a floating conversion.
    let mut values = Vec::new();
    for row in include_str!("../src/dtdb_table.rs")
        .lines()
        .filter_map(|line| line.trim().strip_prefix('['))
    {
        let (amplitude, _) = row.split_once("e-6,").unwrap();
        let (whole, fraction) = amplitude.trim_start_matches('-').split_once('.').unwrap();
        assert_eq!(fraction.len(), 6);
        values.push(whole.parse::<u64>().unwrap() * 1_000_000 + fraction.parse::<u64>().unwrap());
    }
    assert_eq!(values.len(), 787);
    values
}

#[test]
fn fairhead_amplitude_hypothesis_uses_source_decimals() {
    let total_ps: u64 = amplitudes_ps().iter().sum();
    assert!(
        total_ps <= 1_990_000_000,
        "invalid fairhead_bound hypothesis: {total_ps} ps"
    );
    println!("Absolute Fairhead amplitudes: {total_ps} ps across 787 rows");
}

// Keep the proof term shallow and pass every input to Lean for summation.
fn sum_expression(values: &[u64]) -> String {
    if let [x] = values {
        return x.to_string();
    }
    let (a, b) = values.split_at(values.len() / 2);
    format!("({} + {})", sum_expression(a), sum_expression(b))
}

/// Feed outputs of the compiled Rust API to Lean as closed equalities.
/// An incorrect value fails kernel reduction even if both Rust directions
/// share a compensating error.
#[test]
fn exact_witnesses() {
    let mut out = String::from("module\nimport TimeProofs\nopen TimeProofs\n");
    for (y, m, d) in [
        (-4801, 3, 1),
        (-1, 12, 31),
        (0, 2, 29),
        (1582, 10, 4),
        (1582, 10, 15),
        (1900, 3, 1),
        (1980, 1, 6),
        (2000, 1, 1),
        (2000, 2, 29),
        (2006, 1, 1),
        (2100, 3, 1),
    ] {
        let g = calendar::gregorian_to_jdn(y, m, d);
        let j = calendar::julian_to_jdn(y, m, d);
        assert_eq!(calendar::jdn_to_gregorian(g), (y, m, d));
        assert_eq!(calendar::jdn_to_julian(j), (y, m, d));
        writeln!(
            out,
            "example : gregorian ({y}) {m} {d} = ({g}) ∧ julian ({y}) {m} {d} = ({j}) := by decide"
        )
        .unwrap();
    }
    for n in [
        -604800000000001_i64,
        -604800000000000,
        -1000000001,
        -9,
        -5,
        -1,
        0,
        1,
        5,
        9,
        1000000001,
        604800000000001,
    ] {
        let epoch = Epoch::from_parts(0, n);
        let duration = Duration::from_parts(0, n);
        let bdt = Bdt::checked_from_parts(0, n).unwrap();
        let (s, ns) = (epoch.sec(), epoch.nanos());
        let (w, r) = bdt.week_nanoseconds();
        assert_eq!((bdt.sec(), bdt.nanos()), (s, ns));
        assert_eq!((duration.sec(), duration.nanos()), (s, ns as i32));
        assert_eq!(Bdt::from_week_nanoseconds(w, r).unwrap(), bdt);
        writeln!(
            out,
            "example : ({n} : ℤ) / 1000000000 = ({s}) ∧ ({n} : ℤ) % 1000000000 = {ns} := by decide"
        )
        .unwrap();
        writeln!(out,"example : ({n} : ℤ) / 604800000000000 = ({w}) ∧ ({n} : ℤ) % 604800000000000 = {r} := by decide").unwrap();
        for k in [2, 3, 10, 1000000000] {
            let step = Duration::from_parts(0, k);
            let rounded = duration.round(step).total_nanoseconds();
            let error = 2 * (rounded - i128::from(n));
            assert!(-i128::from(k) < error && error <= i128::from(k));
            writeln!(out,"example : (({n} : ℤ) / {k} + (if 2 * (({n} : ℤ) % {k}) ≥ {k} then 1 else 0)) * {k} = ({rounded}) := by decide").unwrap();
        }
    }
    let lsk = LeapSecondTable::builtin().unwrap();
    assert_eq!(lsk.entries().len(), 28);
    for rows in lsk.entries().windows(2) {
        let before = rows[0].delta_at;
        let after = rows[1].delta_at;
        let (y, m, d) = calendar::jdn_to_gregorian(rows[1].jdn - 1);
        let dt = stkcraft_time::UtcDateTime::new(y, m, d, 23, 59, 60.);
        let tai = convert::utc_to_tai(&dt, stkcraft_time::Calendar::Gregorian, &lsk).unwrap();
        assert_eq!(tai.nanos(), 0);
        writeln!(out,"example : (gregorian ({y}) {m} {d} - 2451545) * 86400 + {before} + 86400 = ({}) ∧ {after} = ({before} : ℤ) + 1 := by decide",tai.sec()).unwrap();
    }
    let values = amplitudes_ps();
    writeln!(
        out,
        "example : ({} : ℕ) = {} ∧ ({} : ℕ) ≤ 1990000000 := by decide",
        sum_expression(&values),
        values.iter().sum::<u64>(),
        values.iter().sum::<u64>()
    )
    .unwrap();
    assert_eq!(out.matches("example :").count(), 111);
    if std::env::var_os("STKCRAFT_LEAN_WITNESSES").is_some() {
        std::fs::create_dir_all("formal/.lake").unwrap();
        std::fs::write("formal/.lake/RustWitnesses.lean", out).unwrap();
    }
}
