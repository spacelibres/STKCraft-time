//! Analytic scale invariants and deliberate malformed-input tests.
//! The custom LSK and corrupted IERS fields below are synthetic.
use stkcraft_time::{
    contract::{ScientificContext, TimeContext},
    convert, coord, dtdb, tdb, Calendar, EopSample, EopSeries, EopTable, Epoch, LeapSecondTable,
    TimeError, UtcDateTime,
};

#[test]
fn scientific_scales_are_invariant_under_naif_deltet_changes() {
    let standard = LeapSecondTable::builtin().unwrap();
    let mut custom = standard.clone();
    custom.delta_t_a = 33.0;
    let origin = Epoch::from_parts(43_167, 816_000_000);
    assert_ne!(
        TimeContext::new(&custom).to_et(origin).unwrap().seconds(),
        TimeContext::new(&standard).to_et(origin).unwrap().seconds()
    );
    assert_eq!(convert::tai_to_tt(origin, &custom), 0.);
    assert_eq!(convert::tt_to_tai(0., &custom), origin);
    for e in [
        origin,
        Epoch::from_parts(43200, 0),
        Epoch::from_parts(-123456789, 245),
    ] {
        assert_eq!(
            convert::tai_to_tt(e, &custom),
            ScientificContext::new().tt_seconds(e).unwrap()
        );
        for (to, from) in [
            (
                coord::tai_to_tcg as fn(Epoch, &LeapSecondTable) -> f64,
                coord::tcg_to_tai as fn(f64, &LeapSecondTable) -> Epoch,
            ),
            (coord::tai_to_tcb, coord::tcb_to_tai),
            (dtdb::tai_to_tdb_iau, dtdb::tdb_iau_to_tai),
            (tdb::tai_to_tdb, tdb::tdb_to_tai),
        ] {
            let x = to(e, &standard);
            assert_eq!(to(e, &custom), x);
            assert_eq!(from(x, &custom), from(x, &standard));
        }
    }
}

#[test]
fn gps_origin_preserves_small_intervals() {
    let lsk = LeapSecondTable::builtin().unwrap();
    let origin = convert::utc_to_tai(
        &UtcDateTime::new(1980, 1, 6, 0, 0, 0.),
        Calendar::Gregorian,
        &lsk,
    )
    .unwrap();
    assert_eq!(origin, Epoch::from_parts(-630_719_981, 0));
    for ns in [-123456789, -1, 0, 1, 123456789] {
        let e = Epoch::from_parts(origin.sec(), ns);
        let x = ns as f64 / 1e9;
        assert_eq!(convert::gps_to_tai(x), e);
        assert_eq!(convert::tai_to_gps(e), x);
    }
}

#[test]
fn invalid_day_fractions_are_never_offsets() {
    let lsk = LeapSecondTable::builtin().unwrap();
    for f in [-0.1, 1., f64::NAN, f64::INFINITY] {
        assert_eq!(lsk.delta_at_f64(2_451_545, f), None);
    }
}

// Adjacent IERS finals2000A samples. Only the first 165 columns are needed.
const A:&str="161231 57753.00 I  0.081400 0.000052  0.263094 0.000039  I-0.4077601 0.0000078  0.8842 0.0055  I     0.025    0.119    -0.169    0.024  0.081318  0.262990 -0.4077600";
const B:&str="17 1 1 57754.00 I  0.080504 0.000028  0.263145 0.000028  I 0.5912821 0.0000077  1.0342 0.0050  I     0.012    0.119    -0.168    0.018  0.080450  0.263074  0.5912975";

#[test]
fn iers_series_and_midnight_values_are_preserved_exactly() {
    let text = format!("{A}\n{B}");
    let lsk = LeapSecondTable::builtin().unwrap();
    let epoch = convert::utc_to_tai(
        &UtcDateTime::new(2016, 12, 31, 0, 0, 0.),
        Calendar::Gregorian,
        &lsk,
    )
    .unwrap();
    for (series, expected) in [
        (EopSeries::BulletinA, -0.4077601),
        (EopSeries::BulletinB, -0.4077600),
        (EopSeries::FinalPreferred, -0.4077600),
    ] {
        let table = EopTable::from_finals2000a_series(&text, series).unwrap();
        assert_eq!(table.samples()[0].ut1_minus_utc, expected);
        assert_eq!(
            convert::ut1_minus_utc(epoch, &lsk, &table).unwrap(),
            expected
        );
    }
}

#[test]
fn malformed_samples_cannot_turn_into_observations_or_fallbacks() {
    for row in [
        A.replace("I-0.", "X-0."),
        A.replace("I-0.", " -0."),
        A.replace("57753", "57752"),
        A.replace("57753.00", "57753.50"),
        A.replace("57753.00", "garbage!"),
        A.replace("4077601", "invalid"),
        A[..65].to_string(),
    ] {
        assert_eq!(
            EopTable::from_finals2000a(&format!("{row}\n{B}")).unwrap_err(),
            TimeError::EopParse,
            "{row}"
        );
    }
    let bad = A.replace("4077600", "unknown");
    assert_eq!(
        EopTable::from_finals2000a_series(&bad, EopSeries::FinalPreferred).unwrap_err(),
        TimeError::EopParse
    );
    let pred = A.replace("I-0.", "P-0.");
    assert!(EopTable::from_finals2000a(&pred)
        .unwrap()
        .observed_only()
        .is_err());
    let blank = format!("{}           ", &A[..154]);
    assert_eq!(
        EopTable::from_finals2000a_series(&blank, EopSeries::FinalPreferred)
            .unwrap()
            .samples()[0]
            .ut1_minus_utc,
        -0.4077601
    );
}

#[test]
fn eop_conflicts_and_outside_queries_do_not_produce_estimates() {
    let a = EopSample {
        mjd: 51544.,
        ut1_minus_utc: 0.2,
        observed: true,
    };
    for bad in [
        EopSample {
            observed: false,
            ..a
        },
        EopSample {
            ut1_minus_utc: 0.1,
            ..a
        },
        EopSample { mjd: 51544.5, ..a },
    ] {
        assert_eq!(
            EopTable::new(vec![a, bad]).unwrap_err(),
            TimeError::EopParse
        );
    }
    let table = EopTable::new(vec![a, a]).unwrap();
    assert_eq!(table.len(), 1);
    for t in [51544. - 1e-10, 51544. + 1e-10] {
        assert_eq!(table.ut1_minus_utc(t), Err(TimeError::Ut1OutOfRange));
    }
}

#[cfg(feature = "mcp")]
#[test]
fn mcp_reports_prediction_use_and_rejects_ambiguous_options() {
    use serde_json::{json, Value};
    let path = std::env::temp_dir().join(format!("stkcraft-eop-{}.txt", std::process::id()));
    // Deliberately mark the second sample as a prediction in this local copy.
    std::fs::write(&path, format!("{A}\n{}", B.replace("I 0.59", "P 0.59"))).unwrap();
    let call = |name: &str, args: Value| {
        let msg = json!({"jsonrpc":"2.0","method":"tools/call","id":1,"params":{"name":name,"arguments":args}});
        let result = stkcraft_time::mcp::handle_message(&msg.to_string()).unwrap();
        let result: Value = serde_json::from_str(&result).unwrap();
        let body = &result["result"];
        if body["isError"] == true {
            return None;
        }
        Some(serde_json::from_str::<Value>(body["content"][0]["text"].as_str().unwrap()).unwrap())
    };
    let mut args =
        json!({"year":2016,"month":12,"day":31,"hour":0,"minute":0,"second":0,"eop_path":path});
    let midnight = call("utc_to_ut1", args.clone()).unwrap();
    assert_eq!(midnight["eop"]["uses_prediction"], false);
    assert_eq!(midnight["eop"]["interpolated"], false);
    args["hour"] = json!(12);
    let noon = call("utc_to_ut1", args.clone()).unwrap();
    assert_eq!(noon["eop"]["uses_prediction"], true);
    let inverse = call(
        "ut1_to_utc",
        json!({"eop_path":path,"ut1_seconds":noon["ut1_seconds"]}),
    )
    .unwrap();
    assert_eq!(inverse["eop"], noon["eop"]);
    for (key, value) in [
        ("observed_only", json!("true")),
        ("observed_only", json!(true)),
        ("calendar", json!(1)),
        ("eop_series", json!(false)),
    ] {
        let mut invalid = args.clone();
        invalid[key] = value;
        assert!(call("utc_to_ut1", invalid).is_none());
    }
    std::fs::remove_file(path).unwrap();
    let t = call("gps_to_tai", json!({"gps_seconds":1e-9})).unwrap();
    assert_eq!(t["tai"]["nanos"], 1);
    assert_eq!(
        call("tai_to_gps", t["tai"].clone()).unwrap()["gps_seconds"],
        1e-9
    );
    assert!(call("tai_to_tt", json!({"tai_seconds":1,"sec":2})).is_none());
}

#[test]
fn historical_drift_cannot_escape_its_date_segment() {
    use stkcraft_time::leap::{sofa_delta_at, LeapSecondSource, JDN_1972};
    let lsk = LeapSecondTable::builtin()
        .unwrap()
        .with_source(LeapSecondSource::Sofa);
    for mjd in [
        36_933.9,
        41_317.,
        57_754.,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert_eq!(sofa_delta_at(mjd), None);
    }
    let end = f64::from_bits(1.0f64.to_bits() - 1);
    // ERFA DAT uses the January row even when the summed MJD rounds up.
    let jan31 = 2_439_887;
    assert!((lsk.delta_at_f64(jan31, end).unwrap() - 6.285682).abs() < 1e-14);
    assert!((lsk.delta_at_f64(jan31 + 1, 0.).unwrap() - 6.185682).abs() < 1e-14);
    assert!((lsk.delta_at_f64(JDN_1972 - 1, end).unwrap() - 9.892242).abs() < 1e-14);
    assert_eq!(lsk.delta_at_f64(JDN_1972, 0.), Some(10.));
}
