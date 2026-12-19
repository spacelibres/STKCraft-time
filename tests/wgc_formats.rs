#![cfg(feature = "mcp")]
use serde_json::Value;
use stkcraft_time::{
    contract::NaifEt,
    wgc_gps::{format_output, week_tow_to_et, WgcCalendarSystem as System, WgcOutput},
    LeapSecondTable,
};

fn check(et: NaifEt, query: &Value, expected: &Value, lsk: &LeapSecondTable) -> bool {
    let sys = query["outputTimeSystem"].as_str().unwrap();
    let fmt = query["outputTimeFormat"].as_str().unwrap();
    let picture = query["outputTimeCustomFormat"].as_str();
    let result = format_output(et, sys.parse::<System>().unwrap(), fmt, picture, lsk).unwrap();
    let matches = match &result {
        WgcOutput::Text(s) => expected.as_str() == Some(s.as_str()),
        WgcOutput::Number(n) => expected.as_f64().unwrap().to_bits() == n.to_bits(),
    };
    if !matches {
        eprintln!(
            "Mismatch {sys} {fmt} {picture:?} {} {expected} {result:?}",
            et.seconds()
        );
    }
    matches
}

#[test]
fn original_output_matrix() {
    let lsk = LeapSecondTable::builtin().unwrap();
    let rows: Vec<Value> = serde_json::from_str(include_str!(
        "reference/wgc-gps-input/output-format-matrix.json"
    ))
    .unwrap();
    assert_eq!(rows.len(), 50);
    let et = NaifEt::from_seconds(64.18392728473108).unwrap();
    for row in rows {
        assert!(check(
            et,
            &row["request"],
            &row["results"]["rows"][0][1],
            &lsk
        ));
    }
}

#[test]
fn replay_live_response_bodies() {
    let lsk = LeapSecondTable::builtin().unwrap();
    let mut cases = 0;
    let mut failed = 0;
    let mut rejected = 0;
    for line in include_str!("reference/wgc-gps-input/wgc-format.jsonl")
        .lines()
        .chain(include_str!("reference/wgc-gps-input/wgc-bounds.jsonl").lines())
        .chain(include_str!("reference/wgc-gps-input/wgc-precision.jsonl").lines())
    {
        let record: Value = serde_json::from_str(line).unwrap();
        let parse =
            |key: &str| serde_json::from_str::<Value>(record[key].as_str().unwrap()).unwrap();
        let q = parse("request");
        let times = q["times"].as_array().unwrap();
        if record["results"].is_null() {
            assert_eq!(
                parse("created")["error"]["shortDescription"],
                "Invalid format for Week past GPS zero time, TOW (seconds)."
            );
            assert!(week_tow_to_et(times[0].as_str().unwrap(), &lsk).is_err());
            rejected += 1;
            continue;
        }
        let result = parse("results");
        let rows = result["rows"].as_array().unwrap();
        assert_eq!(rows.len(), times.len());
        for (input, row) in times.iter().zip(rows) {
            let text = input.as_str().unwrap();
            let et = if q["timeFormat"] == "WEEK_TOW" {
                week_tow_to_et(text, &lsk).unwrap()
            } else {
                NaifEt::from_seconds(text.parse().unwrap()).unwrap()
            };
            cases += 1;
            if !check(et, &q, &row[1], &lsk) {
                failed += 1;
            }
        }
    }
    assert_eq!((cases, rejected, failed), (2791, 2, 0));
}
