//! Keep the evidence served to agents synchronized with this checkout.
#![cfg(feature = "mcp")]

use serde_json::{json, Value};
use std::{collections::BTreeSet, fs, path::Path};

fn request(method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc":"2.0","id":1,"method":method,"params":params});
    let raw = stkcraft_time::mcp::handle_message(&request.to_string()).unwrap();
    serde_json::from_str::<Value>(&raw).unwrap()["result"].clone()
}

fn evidence(args: Value) -> Result<Value, String> {
    let response = request(
        "tools/call",
        json!({"name":"scientific_evidence","arguments":args}),
    );
    let text = response["content"][0]["text"].as_str().unwrap();
    if response["isError"] == true {
        return Err(text.to_owned());
    }
    Ok(serde_json::from_str(text).unwrap())
}

fn strings<'a>(entry: &'a Value, field: &str) -> impl Iterator<Item = &'a str> {
    let values = entry[field].as_array().unwrap();
    assert!(field == "tools" || !values.is_empty(), "empty {field}");
    values.iter().map(|v| v.as_str().unwrap())
}

#[test]
fn every_computation_tool_and_theorem_is_accounted_for() {
    let catalog = evidence(json!({})).unwrap();
    assert_eq!(catalog["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        catalog["lean"],
        include_str!("../formal/lean-toolchain").trim()
    );
    let manifest: Value =
        serde_json::from_str(include_str!("../formal/lake-manifest.json")).unwrap();
    let mathlib = manifest["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "mathlib")
        .unwrap();
    assert_eq!(catalog["mathlib"], mathlib["rev"]);
    assert_eq!(catalog["namespace"], "TimeProofs");
    assert_eq!(catalog["module"], "formal/TimeProofs.lean");
    let mut ids = BTreeSet::new();
    let mut tools = BTreeSet::new();
    let mut proofs = BTreeSet::new();
    for a in catalog["algorithms"].as_array().unwrap() {
        assert!(ids.insert(a["id"].as_str().unwrap()));
        for field in ["id", "algorithm", "claim", "limits"] {
            assert!(!a[field].as_str().unwrap().trim().is_empty());
        }
        for path in strings(a, "rust") {
            let (source, name) = path.split_once(':').unwrap();
            assert!(
                fs::read_to_string(source)
                    .unwrap()
                    .contains(&format!("fn {name}(")),
                "{path}"
            );
        }
        for test in strings(a, "tests") {
            assert!(
                Path::new("tests").join(format!("{test}.rs")).is_file(),
                "{test}"
            );
        }
        for reference in strings(a, "references") {
            assert!(catalog["references"][reference]
                .as_str()
                .unwrap()
                .starts_with("https://"));
        }
        tools.extend(strings(a, "tools"));
        proofs.extend(strings(a, "proofs"));
        let one = evidence(json!({"algorithm": a["id"]})).unwrap();
        assert_eq!(one["algorithms"], json!([a]));
        assert_eq!(
            one["references"].as_object().unwrap().len(),
            strings(a, "references").count()
        );
    }
    let declared: BTreeSet<_> = include_str!("../formal/TimeProofs.lean")
        .lines()
        .filter_map(|line| line.strip_prefix("theorem "))
        .map(|s| s.split_whitespace().next().unwrap())
        .collect();
    assert_eq!(proofs, declared);
    let list = request("tools/list", json!({}));
    let mut published: BTreeSet<_> = list["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert!(published.remove("scientific_evidence"));
    assert_eq!(tools, published);
    for tool in tools {
        let filtered = evidence(json!({"tool":tool})).unwrap();
        assert_eq!(filtered["scope"], catalog["scope"]);
        for a in filtered["algorithms"].as_array().unwrap() {
            assert!(strings(a, "tools").any(|name| name == tool));
        }
    }
}

#[test]
fn evidence_distinguishes_calculation_routes_and_rejects_invalid_queries() {
    let et = evidence(json!({"tool":"utc_to_et"})).unwrap();
    let ids: Vec<_> = et["algorithms"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap())
        .collect();
    assert!(ids.contains(&"legacy_et") && !ids.contains(&"unitim"));
    assert!(!ids.contains(&"implicit_et"));
    let implicit = evidence(json!({"algorithm":"implicit_et"})).unwrap();
    let route = &implicit["algorithms"][0];
    assert_eq!(route["tools"], json!([]));
    assert!(strings(route, "proofs").any(|name| name == "implicit_et_rate"));
    let ut1 = evidence(json!({"algorithm":"ut1"})).unwrap();
    assert!(ut1["algorithms"][0]["limits"]
        .as_str()
        .unwrap()
        .contains("uses_prediction"));
    for args in [
        json!({"tool":"missing"}),
        json!({"algorithm":"missing"}),
        json!({"tool":false}),
        json!({"algorithm":""}),
        json!({"tool":"utc_to_et","algorithm":"utc"}),
        json!({"path":"x"}),
        Value::Null,
    ] {
        assert!(evidence(args).is_err());
    }
}
