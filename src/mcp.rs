//! Minimal Model Context Protocol (MCP) server over stdio.
//!
//! Enabled by the `mcp` feature. The server exposes the crate's time-scale
//! conversions as MCP tools so an agent can call them without writing Rust
//! glue code. See `docs/MCP.md` for the tool list and client setup.
//!
//! The transport is newline-delimited JSON-RPC 2.0 on stdin/stdout. Logs
//! belong on stderr; stdout carries protocol messages only.

use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};

use serde_json::{json, Value};

use crate::calendar::{checked_jdn_to_calendar, Calendar};
use crate::convert::{
    et_to_utc, tai_to_gps, tai_to_tt, tai_to_ut1, tai_to_utc, ut1_to_tai, utc_to_et, utc_to_tai,
};
use crate::eop::{EopSeries, EopTable};
use crate::epoch::{Epoch, UtcDateTime};
use crate::format::{self, FormatOptions};
use crate::leap::LeapSecondTable;
use crate::sclk::{SclkClock, SclkKernel, SclkStringContext};

const MCP_PROTOCOL_VERSION: &str = "2024-11-05";
const MAX_MESSAGE_BYTES: usize = 1_048_576;
const MAX_PRECISION: usize = 9;

/// Runs the MCP server on stdin/stdout until EOF.
pub fn run_stdio() -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    serve(stdin.lock(), stdout.lock())
}

fn serve(mut input: impl BufRead, mut out: impl Write) -> io::Result<()> {
    let mut sclk_context = SclkStringContext::default();
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        // Bound allocation before decoding, allowing a full frame plus CRLF.
        let limit = MAX_MESSAGE_BYTES + 2;
        let n = input
            .by_ref()
            .take(limit as u64)
            .read_until(b'\n', &mut bytes)?;
        if n == 0 {
            break;
        }
        let complete = bytes.last() == Some(&b'\n');
        if complete {
            bytes.pop();
            if bytes.last() == Some(&b'\r') {
                bytes.pop();
            }
        }
        if bytes.len() > MAX_MESSAGE_BYTES {
            if !complete && n == limit {
                // Drain the remainder in bounded chunks, including its newline.
                loop {
                    bytes.clear();
                    let n = input
                        .by_ref()
                        .take(limit as u64)
                        .read_until(b'\n', &mut bytes)?;
                    if n == 0 || bytes.last() == Some(&b'\n') {
                        break;
                    }
                }
            }
            writeln!(
                out,
                "{}",
                error_response(Value::Null, -32600, "message too large")
            )?;
            out.flush()?;
            continue;
        }
        let Ok(line) = std::str::from_utf8(&bytes) else {
            writeln!(
                out,
                "{}",
                error_response(Value::Null, -32700, "invalid UTF-8")
            )?;
            out.flush()?;
            continue;
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        if let Some(response) = handle_message_with_sclk_context(line, &mut sclk_context) {
            writeln!(out, "{response}")?;
            out.flush()?;
        }
    }

    Ok(())
}

/// Handles one JSON-RPC message. Returns `None` for notifications.
pub fn handle_message(message: &str) -> Option<String> {
    handle_message_with_sclk_context(message, &mut SclkStringContext::default())
}

/// Handle one JSON-RPC message with a persistent NAIF SCLK parser history.
pub fn handle_message_with_sclk_context(
    message: &str,
    sclk_context: &mut SclkStringContext,
) -> Option<String> {
    if message.len() > MAX_MESSAGE_BYTES {
        return Some(error_response(Value::Null, -32600, "message too large").to_string());
    }

    let request: Value = match serde_json::from_str(message) {
        Ok(value) => value,
        Err(error) => {
            return Some(
                error_response(Value::Null, -32700, &format!("parse error: {error}")).to_string(),
            )
        }
    };

    if !request.is_object() {
        return Some(
            error_response(Value::Null, -32600, "invalid request: expected an object").to_string(),
        );
    }

    let id = request.get("id").cloned();
    let method = match request.get("method").and_then(Value::as_str) {
        Some(method) => method,
        None => {
            if let Some(id) = id {
                return Some(
                    error_response(id, -32600, "invalid request: missing method").to_string(),
                );
            }
            return None;
        }
    };

    // JSON-RPC notifications carry no id and must not receive a response.
    let id = id?;

    match request.get("jsonrpc").and_then(Value::as_str) {
        Some("2.0") => {}
        Some(_) => {
            return Some(
                error_response(id, -32600, "invalid request: jsonrpc must be \"2.0\"").to_string(),
            )
        }
        None => {
            return Some(error_response(id, -32600, "invalid request: missing jsonrpc").to_string())
        }
    }

    let params = request.get("params").cloned().unwrap_or(Value::Null);

    match method {
        "initialize" => Some(
            success_response(
                id,
                json!({
                    "protocolVersion": MCP_PROTOCOL_VERSION,
                    "capabilities": {
                        "tools": {
                            "listChanged": false
                        }
                    },
                    "serverInfo": {
                        "name": "stkcraft-time",
                        "version": env!("CARGO_PKG_VERSION")
                    },
                    "instructions": "Convert between UTC, TAI, TT, ET/TDB, GPS, UT1 and spacecraft clock ticks. The tools read LSK, SCLK and EOP files from local paths; omit lsk_path to use the bundled naif0012.tls."
                }),
            )
            .to_string(),
        ),
        "ping" => Some(success_response(id, json!({})).to_string()),
        "tools/list" => {
            Some(success_response(id, json!({ "tools": tool_definitions() })).to_string())
        }
        "tools/call" => {
            let name = match params.get("name").and_then(Value::as_str) {
                Some(name) => name,
                None => {
                    return Some(
                        error_response(id, -32602, "tools/call requires a `name`").to_string(),
                    )
                }
            };
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));

            let outcome = catch_unwind(AssertUnwindSafe(|| call_tool(name, &arguments, sclk_context)));
            let result = match outcome {
                Ok(Ok(value)) => {
                    let text = match serde_json::to_string_pretty(&value) {
                        Ok(text) => text,
                        Err(_) => value.to_string(),
                    };
                    json!({
                        "content": [
                            {
                                "type": "text",
                                "text": text
                            }
                        ]
                    })
                }
                Ok(Err(error)) => json!({
                    "content": [
                        {
                            "type": "text",
                            "text": error
                        }
                    ],
                    "isError": true
                }),
                Err(_) => json!({
                    "content": [
                        {
                            "type": "text",
                            "text": "tool panicked"
                        }
                    ],
                    "isError": true
                }),
            };

            Some(success_response(id, result).to_string())
        }
        other => {
            Some(error_response(id, -32601, &format!("method not found: {other}")).to_string())
        }
    }
}

fn success_response(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

fn error_response(id: Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message
        }
    })
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "scientific_evidence",
            "description": "Look up algorithm contracts, assumptions, sources, Lean theorems and Rust tests. Supply a conversion tool name or an algorithm ID, or omit both for the full catalog. This does not certify a particular result.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tool": { "type": "string", "minLength": 1 },
                    "algorithm": { "type": "string", "minLength": 1 }
                },
                "not": { "required": ["tool", "algorithm"] },
                "additionalProperties": false
            }
        },
        {
            "name": "lsk_info",
            "description": "Report leap-second kernel coverage, entries, source and policy. Uses the bundled naif0012.tls unless lsk_path is supplied.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "lsk_path": { "type": "string", "description": "Path to a KPL/LSK kernel" }
                }
            }
        },
        {
            "name": "delta_at",
            "description": "Return TAI-UTC in whole seconds for a UTC date. Supply jdn, or year/month/day.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "jdn": { "type": "integer", "description": "Julian Day Number; overrides year/month/day" },
                    "year": { "type": "integer" },
                    "month": { "type": "integer", "minimum": 1, "maximum": 12 },
                    "day": { "type": "integer", "minimum": 1, "maximum": 31 },
                    "calendar": { "type": "string", "enum": ["gregorian", "julian", "mixed"] },
                    "lsk_path": { "type": "string", "description": "Path to a KPL/LSK kernel" }
                }
            }
        },
        {
            "name": "utc_to_tai",
            "description": "Convert a civil UTC date and time to TAI. Rejects 23:59:60 without a positive leap second and 23:59:59 on a shortened day.",
            "inputSchema": utc_schema()
        },
        {
            "name": "tai_to_utc",
            "description": "Convert TAI seconds past 2000-01-01T00:00:00 TAI to civil UTC.",
            "inputSchema": epoch_schema()
        },
        {
            "name": "utc_to_et",
            "description": "Convert civil UTC to NAIF ET (TDB seconds past J2000).",
            "inputSchema": utc_schema()
        },
        {
            "name": "et_to_utc",
            "description": "Convert NAIF ET (TDB seconds past J2000) to civil UTC.",
            "inputSchema": et_schema()
        },
        {
            "name": "tai_to_tt",
            "description": "Convert TAI seconds past 2000-01-01T00:00:00 TAI to TT seconds past J2000 TT.",
            "inputSchema": epoch_schema()
        },
        {
            "name": "tai_to_gps",
            "description": "Convert a TAI epoch to GPS seconds past the GPS epoch (1980-01-06T00:00:00 UTC).",
            "inputSchema": tai_seconds_schema()
        },
        {
            "name": "gps_to_tai",
            "description": "Convert GPS seconds past the GPS epoch to a TAI epoch.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "gps_seconds": { "type": "number", "description": "GPS seconds past 1980-01-06T00:00:00 UTC" }
                },
                "required": ["gps_seconds"]
            }
        },
        {
            "name": "wgc_week_tow_to_et",
            "description": "Convert an observed WGC GPS week/TOW input string to checked NAIF ET.",
            "inputSchema": {"type":"object","properties":{
                "week_tow":{"type":"string"},"lsk_path":{"type":"string"}},"required":["week_tow"]}
        },
        {
            "name": "wgc_gps_seconds_to_et",
            "description": "Convert finite GPS seconds past GPS zero through the WGC-compatible native path to ET.",
            "inputSchema": {"type":"object","properties":{
                "gps_seconds":{"type":"number"},"lsk_path":{"type":"string"}},"required":["gps_seconds"]}
        },
        {
            "name": "wgc_et_to_gps_seconds",
            "description": "Format ET as WGC's six-decimal numeric GPS seconds display cell.",
            "inputSchema": et_schema()
        },
        {
            "name": "wgc_gps_seconds_to_week_tow",
            "description": "Format GPS seconds in the observed WGC week/TOW display convention.",
            "inputSchema": {"type":"object","properties":{
                "gps_seconds":{"type":"number"},"lsk_path":{"type":"string"}},"required":["gps_seconds"]}
        },
        {
            "name": "wgc_format_output",
            "description": "Return a WebGeocalc output cell for checked ET. Use uppercase formats. CUSTOM takes an optional numeric calendar picture.",
            "inputSchema": {"type":"object","properties":{
                "et":{"type":"number"},"system":{"type":"string","enum":["UTC","TDB","TT","TDT","GPS"]},
                "format":{"type":"string","enum":["CALENDAR","CALENDAR_YMD","CALENDAR_DOY","CUSTOM","JULIAN","WEEK_TOW","SECONDS_PAST_GPS0","SECONDS_PAST_J2000","SPACECRAFT_CLOCK_STRING","SPACECRAFT_CLOCK_TICKS"]},
                "picture":{"type":"string"},"lsk_path":{"type":"string"}},
                "required":["et","system","format"]}
        },
        {
            "name": "wgc_et_to_calendar",
            "description": "Format ET as six-decimal WGC YMD or day-of-year calendar output.",
            "inputSchema": {"type":"object","properties":{
                "et":{"type":"number"},"system":{"type":"string","enum":["UTC","TDB","TT","TDT","GPS"]},
                "format":{"type":"string","enum":["ymd","doy"]},"lsk_path":{"type":"string"}},
                "required":["et","system","format"]}
        },
        {
            "name": "utc_to_ut1",
            "description": "Convert civil UTC to UT1 seconds past 2000-01-01T00:00:00 UT1 using an IERS EOP file.",
            "inputSchema": utc_eop_schema()
        },
        {
            "name": "ut1_to_utc",
            "description": "Convert UT1 seconds past 2000-01-01T00:00:00 UT1 to civil UTC using an IERS EOP file.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "ut1_seconds": { "type": "number" },
                    "calendar": { "type": "string", "enum": ["gregorian", "julian", "mixed"] },
                    "lsk_path": { "type": "string", "description": "Path to a KPL/LSK kernel" },
                    "eop_path": { "type": "string", "description": "Path to finals2000A.all" },
                    "eop_series": { "type": "string", "enum": ["a", "b", "final"] },
                    "observed_only": { "type": "boolean" }
                },
                "required": ["ut1_seconds", "eop_path"]
            }
        },
        {
            "name": "sclk_to_et",
            "description": "Convert spacecraft clock ticks or a clock string to ET and TAI using a type-1 SCLK kernel.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "sclk_path": { "type": "string", "description": "Path to a KPL/SCLK kernel" },
                    "spacecraft_id": { "type": "integer", "description": "NAIF clock id, either sign" },
                    "native": {"type":"boolean","description":"Require native type-1 clock metadata and report captured pool errors"},
                    "ticks": { "type": "number", "description": "Encoded tick count" },
                    "clock_string": { "type": "string", "description": "Formatted clock string, e.g. `123:45`" },
                    "lsk_path": { "type": "string", "description": "Path to a KPL/LSK kernel" }
                },
                "required": ["sclk_path", "spacecraft_id"]
            }
        },
        {
            "name": "et_to_sclk",
            "description": "Convert ET to spacecraft clock ticks, fields and a formatted clock string.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "sclk_path": { "type": "string", "description": "Path to a KPL/SCLK kernel" },
                    "spacecraft_id": { "type": "integer", "description": "NAIF clock id, either sign" },
                    "native": {"type":"boolean","description":"Require native type-1 clock metadata and report captured pool errors"},
                    "et": { "type": "number", "description": "TDB seconds past J2000" },
                    "lsk_path": { "type": "string", "description": "Path to a KPL/LSK kernel" }
                },
                "required": ["sclk_path", "spacecraft_id", "et"]
            }
        },
        {
            "name": "format_utc",
            "description": "Format a civil UTC date/time as ISO 8601, RFC 3339, RFC 2822, SPICE calendar or strftime. Rounding uses the leap-second table, so 23:59:59.9999 on a leap-second day becomes 23:59:60.000 instead of the next day.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "year": { "type": "integer" },
                    "month": { "type": "integer", "minimum": 1, "maximum": 12 },
                    "day": { "type": "integer", "minimum": 1, "maximum": 31 },
                    "hour": { "type": "integer", "minimum": 0, "maximum": 23 },
                    "minute": { "type": "integer", "minimum": 0, "maximum": 59 },
                    "second": { "type": "number", "minimum": 0, "exclusiveMaximum": 61 },
                    "calendar": { "type": "string", "enum": ["gregorian", "julian", "mixed"], "description": "Calendar used for day carries; default gregorian" },
                    "lsk_path": { "type": "string", "description": "Path to a KPL/LSK kernel; omit for the bundled naif0012.tls" },
                    "kind": { "type": "string", "enum": ["iso8601", "rfc3339", "rfc2822", "spice", "strftime"] },
                    "precision": { "type": "integer", "minimum": 0, "maximum": 9, "description": "Fractional digits for ISO/RFC 3339/SPICE" },
                    "pattern": { "type": "string", "description": "strftime pattern when kind=strftime" }
                },
                "required": ["year", "month", "day", "hour", "minute", "second"]
            }
        },
        {
            "name": "etcal",
            "description": "Format ET as a SPICE calendar TDB string without a leap-second kernel.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "et": { "type": "number" },
                    "precision": { "type": "integer", "minimum": 0, "maximum": 9 }
                },
                "required": ["et"]
            }
        }
    ])
}

fn utc_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "year": { "type": "integer", "description": "Astronomical year" },
            "month": { "type": "integer", "minimum": 1, "maximum": 12 },
            "day": { "type": "integer", "minimum": 1, "maximum": 31 },
            "hour": { "type": "integer", "minimum": 0, "maximum": 23 },
            "minute": { "type": "integer", "minimum": 0, "maximum": 59 },
            "second": {
                "type": "number",
                "minimum": 0,
                "exclusiveMaximum": 61,
                "description": "Seconds including fraction; 60.x is legal on a positive leap-second day"
            },
            "calendar": { "type": "string", "enum": ["gregorian", "julian", "mixed"] },
            "lsk_path": { "type": "string", "description": "Path to a KPL/LSK kernel; omit for the bundled naif0012.tls" }
        },
        "required": ["year", "month", "day", "hour", "minute", "second"]
    })
}

fn utc_eop_schema() -> Value {
    let mut schema = utc_schema();
    if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
        properties.insert(
            "eop_path".to_string(),
            json!({ "type": "string", "description": "Path to finals2000A.all" }),
        );
        properties.insert(
            "eop_series".to_string(),
            json!({ "type": "string", "enum": ["a", "b", "final"] }),
        );
        properties.insert("observed_only".to_string(), json!({ "type": "boolean" }));
    }
    if let Some(required) = schema.get_mut("required").and_then(Value::as_array_mut) {
        required.push(json!("eop_path"));
    }
    schema
}

fn epoch_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "tai_seconds": {
                "type": "number",
                "description": "TAI seconds past 2000-01-01T00:00:00 TAI"
            },
            "sec": {
                "type": "integer",
                "description": "Whole TAI seconds; use with nanos instead of tai_seconds"
            },
            "nanos": {
                "type": "integer",
                "minimum": 0,
                "maximum": 999999999,
                "description": "Nanoseconds for sec"
            },
            "calendar": { "type": "string", "enum": ["gregorian", "julian", "mixed"] },
            "lsk_path": { "type": "string", "description": "Path to a KPL/LSK kernel" }
        }
    })
}

fn tai_seconds_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "tai_seconds": {
                "type": "number",
                "description": "TAI seconds past 2000-01-01T00:00:00 TAI"
            },
            "sec": {
                "type": "integer",
                "description": "Whole TAI seconds; use with nanos instead of tai_seconds"
            },
            "nanos": {
                "type": "integer",
                "minimum": 0,
                "maximum": 999999999,
                "description": "Nanoseconds for sec"
            }
        }
    })
}

fn et_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "et": {
                "type": "number",
                "description": "NAIF ET: TDB seconds past J2000"
            },
            "calendar": { "type": "string", "enum": ["gregorian", "julian", "mixed"] },
            "lsk_path": { "type": "string", "description": "Path to a KPL/LSK kernel" }
        },
        "required": ["et"]
    })
}

/// Use the same versioned catalog as the Lean dependency audit. No paths
/// or URLs from the caller are opened and no runtime proof status is inferred.
fn scientific_evidence(args: &Value) -> Result<Value, String> {
    let filters = args.as_object().ok_or("expected an object")?;
    if filters.len() > 1 || filters.keys().any(|k| k != "algorithm" && k != "tool") {
        return Err("supply only one of algorithm or tool, or omit both".into());
    }
    let mut catalog: Value =
        serde_json::from_str(include_str!("../docs/reference/algorithms.json"))
            .map_err(|e| e.to_string())?;
    if let Some((key, value)) = filters.iter().next() {
        let name = value
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or("expected a nonempty string")?;
        let entries = catalog["algorithms"]
            .as_array_mut()
            .ok_or("missing catalog entries")?;
        entries.retain(|entry| match key.as_str() {
            "algorithm" => entry["id"] == name,
            _ => entry["tools"]
                .as_array()
                .is_some_and(|tools| tools.contains(value)),
        });
        if entries.is_empty() {
            return Err(format!("unknown {key} `{name}`"));
        }
        let mut references = serde_json::Map::new();
        for entry in catalog["algorithms"]
            .as_array()
            .ok_or("missing catalog entries")?
        {
            for id in entry["references"].as_array().ok_or("missing references")? {
                let id = id.as_str().ok_or("invalid reference")?;
                references.insert(id.to_owned(), catalog["references"][id].clone());
            }
        }
        catalog["references"] = Value::Object(references);
    }
    let version = env!("CARGO_PKG_VERSION");
    catalog["version"] = json!(version);
    catalog["source_root"] = json!(format!(
        "https://github.com/spacelibres/STKCraft-time/blob/v{version}/"
    ));
    Ok(catalog)
}

fn call_tool(
    name: &str,
    args: &Value,
    sclk_context: &mut SclkStringContext,
) -> Result<Value, String> {
    match name {
        "scientific_evidence" => scientific_evidence(args),
        "lsk_info" => {
            let lsk = load_lsk(args)?;
            let (first_jdn, last_jdn) = lsk.coverage();
            let entries: Vec<Value> = lsk
                .entries()
                .iter()
                .map(|entry| json!({ "jdn": entry.jdn, "delta_at": entry.delta_at }))
                .collect();
            Ok(json!({
                "coverage": {
                    "first_jdn": first_jdn,
                    "last_jdn": last_jdn,
                    "first_date": date_json(first_jdn)?,
                    "last_date": date_json(last_jdn)?
                },
                "entries": entries,
                "source": format!("{:?}", lsk.source()),
                "policy": format!("{:?}", lsk.policy())
            }))
        }
        "delta_at" => {
            let lsk = load_lsk(args)?;
            let jdn = date_jdn(args)?;
            Ok(json!({
                "jdn": jdn,
                "date": date_json(jdn)?,
                "delta_at": lsk.delta_at_for_jdn(jdn)
            }))
        }
        "utc_to_tai" => {
            let lsk = load_lsk(args)?;
            let utc = utc_arg(args)?;
            let calendar = calendar_arg(args)?;
            let tai = utc_to_tai(&utc, calendar, &lsk).map_err(|error| error.to_string())?;
            Ok(json!({
                "utc": utc_json(&utc, &lsk, calendar),
                "tai": epoch_json(tai)
            }))
        }
        "tai_to_utc" => {
            let lsk = load_lsk(args)?;
            let tai = epoch_arg(args)?;
            let calendar = calendar_arg(args)?;
            let utc = tai_to_utc(tai, calendar, &lsk).map_err(|error| error.to_string())?;
            Ok(json!({
                "tai": epoch_json(tai),
                "utc": utc_json(&utc, &lsk, calendar)
            }))
        }
        "utc_to_et" => {
            let lsk = load_lsk(args)?;
            let utc = utc_arg(args)?;
            let calendar = calendar_arg(args)?;
            let et = utc_to_et(&utc, calendar, &lsk).map_err(|error| error.to_string())?;
            Ok(json!({
                "utc": utc_json(&utc, &lsk, calendar),
                "et": et
            }))
        }
        "et_to_utc" => {
            let lsk = load_lsk(args)?;
            let et = as_f64(args, "et")?;
            let calendar = calendar_arg(args)?;
            let utc = et_to_utc(et, calendar, &lsk).map_err(|error| error.to_string())?;
            Ok(json!({
                "et": et,
                "utc": utc_json(&utc, &lsk, calendar)
            }))
        }
        "tai_to_tt" => {
            let lsk = load_lsk(args)?;
            let tai = epoch_arg(args)?;
            Ok(json!({
                "tai": epoch_json(tai),
                "tt": tai_to_tt(tai, &lsk)
            }))
        }
        "tai_to_gps" => {
            let tai = epoch_arg(args)?;
            Ok(json!({
                "tai": epoch_json(tai),
                "gps_seconds": tai_to_gps(tai)
            }))
        }
        "gps_to_tai" => {
            let gps = as_f64(args, "gps_seconds")?;
            let tai = crate::convert::checked_gps_to_tai(gps)
                .ok_or("GPS seconds outside the epoch range")?;
            Ok(json!({
                "gps_seconds": gps,
                "tai": epoch_json(tai)
            }))
        }
        "wgc_week_tow_to_et" => {
            let lsk = load_lsk(args)?;
            let et = crate::wgc_gps::week_tow_to_et(as_str(args, "week_tow")?, &lsk)
                .map_err(|e| e.to_string())?;
            Ok(json!({"et":et.seconds()}))
        }
        "wgc_gps_seconds_to_et" => {
            let lsk = load_lsk(args)?;
            let et = crate::wgc_gps::gps_seconds_to_et(as_f64(args, "gps_seconds")?, &lsk)
                .map_err(|e| e.to_string())?;
            Ok(json!({"et":et.seconds()}))
        }
        "wgc_et_to_gps_seconds" => {
            let lsk = load_lsk(args)?;
            let et = crate::contract::NaifEt::from_seconds(as_f64(args, "et")?)
                .map_err(|e| e.to_string())?;
            let gps =
                crate::wgc_gps::et_to_gps_display_seconds(et, &lsk).map_err(|e| e.to_string())?;
            Ok(json!({"gps_seconds":gps}))
        }
        "wgc_gps_seconds_to_week_tow" => {
            let lsk = load_lsk(args)?;
            let text = crate::wgc_gps::gps_seconds_to_week_tow(as_f64(args, "gps_seconds")?, &lsk)
                .map_err(|e| e.to_string())?;
            Ok(json!({"week_tow":text}))
        }
        "wgc_format_output" | "wgc_et_to_calendar" => {
            use crate::wgc_gps::{format_output, WgcOutput};
            let lsk = load_lsk(args)?;
            let et = crate::contract::NaifEt::from_seconds(as_f64(args, "et")?)
                .map_err(|e| e.to_string())?;
            let system = as_str(args, "system")?.parse()?;
            if name == "wgc_format_output" {
                let picture = args
                    .get("picture")
                    .map(|_| as_str(args, "picture"))
                    .transpose()?;
                let output = format_output(et, system, as_str(args, "format")?, picture, &lsk)
                    .map_err(|e| e.to_string())?;
                return Ok(match output {
                    WgcOutput::Number(n) => json!({"value": n}),
                    WgcOutput::Text(s) => json!({"value": s}),
                });
            }
            let result = match as_str(args, "format")? {
                "doy" => crate::wgc_gps::et_to_calendar_doy(et, system, &lsk),
                "ymd" => crate::wgc_gps::et_to_calendar_ymd(et, system, &lsk),
                _ => return Err("invalid WGC calendar format".into()),
            }
            .map_err(|e| e.to_string())?;
            Ok(json!({"calendar":result}))
        }
        "utc_to_ut1" => {
            let lsk = load_lsk(args)?;
            let eop = load_eop(args)?;
            let utc = utc_arg(args)?;
            let calendar = calendar_arg(args)?;
            let tai = utc_to_tai(&utc, calendar, &lsk).map_err(|e| e.to_string())?;
            let ut1 = tai_to_ut1(tai, &lsk, &eop).map_err(|error| error.to_string())?;
            Ok(json!({
                "utc": utc_json(&utc, &lsk, calendar),
                "eop": eop_evidence(tai, &lsk, &eop)?,
                "ut1_seconds": ut1
            }))
        }
        "ut1_to_utc" => {
            let lsk = load_lsk(args)?;
            let eop = load_eop(args)?;
            let ut1 = as_f64(args, "ut1_seconds")?;
            let calendar = calendar_arg(args)?;
            let tai = ut1_to_tai(ut1, &lsk, &eop).map_err(|error| error.to_string())?;
            let utc = tai_to_utc(tai, calendar, &lsk).map_err(|e| e.to_string())?;
            Ok(json!({
                "eop": eop_evidence(tai, &lsk, &eop)?,
                "ut1_seconds": ut1,
                "utc": utc_json(&utc, &lsk, calendar)
            }))
        }
        "sclk_to_et" => {
            let lsk = load_lsk(args)?;
            let sclk = load_sclk(args)?;
            let ticks = sclk_ticks(args, &sclk, sclk_context)?;
            let et = sclk.ticks_to_et(ticks, &lsk).map_err(|error| {
                if args.get("ticks").and_then(Value::as_f64).is_none()
                    && opt_str(args, "clock_string").is_some()
                    && !sclk.partitions().0.is_empty()
                {
                    sclk.classify_native_ticks_error(ticks, error).to_string()
                } else {
                    error.to_string()
                }
            })?;
            let tai = sclk
                .ticks_to_tai(ticks, &lsk)
                .map_err(|error| error.to_string())?;
            let fields = fields_if_integral(&sclk, ticks);
            Ok(json!({
                "ticks": ticks,
                "fields": fields,
                "et": et,
                "tai": epoch_json(tai)
            }))
        }
        "et_to_sclk" => {
            let lsk = load_lsk(args)?;
            let sclk = load_sclk(args)?;
            let et = as_f64(args, "et")?;
            let starts = sclk.partitions().0;
            let partitioned = !starts.is_empty();
            let continuous = sclk.et_to_ticks(et, &lsk);
            let clock_string = if partitioned {
                Some(
                    SclkClock {
                        kernel: &sclk,
                        lsk: &lsk,
                    }
                    .native_et_to_sclk(et)
                    .map_err(|error| error.to_string())?,
                )
            } else {
                None
            };
            let ticks = match continuous {
                Ok(value) => Some(value),
                Err(_) if clock_string.is_some() => None,
                Err(error) => return Err(error.to_string()),
            };
            let fields = ticks.and_then(|value| fields_if_integral(&sclk, value));
            let clock_string = if clock_string.is_some() {
                clock_string
            } else {
                match &fields {
                    Some(fields) => sclk.format_string(fields).ok(),
                    None => None,
                }
            };
            Ok(json!({
                "et": et,
                "ticks": ticks,
                "fields": fields,
                "clock_string": clock_string
            }))
        }
        "format_utc" => {
            let utc = utc_arg(args)?;
            let precision = precision_arg(args)?;
            let calendar = calendar_arg(args)?;
            let lsk = load_lsk(args)?;
            utc_to_tai(&utc, calendar, &lsk).map_err(|e| e.to_string())?;
            let options = FormatOptions::new(precision)
                .with_calendar(calendar)
                .with_leap_seconds(&lsk);
            let kind = args
                .get("kind")
                .map(|_| as_str(args, "kind"))
                .transpose()?
                .unwrap_or("iso8601")
                .to_ascii_lowercase();
            let text = match kind.as_str() {
                "iso8601" => format::iso8601_with(&utc, &options),
                "rfc3339" => format::rfc3339_with(&utc, &options),
                "rfc2822" => format::rfc2822(&utc),
                "spice" | "spice_calendar" => format::spice_calendar_with(&utc, &options),
                "strftime" => {
                    let pattern = as_str(args, "pattern")?;
                    format::strftime_with(&utc, pattern, &options)
                        .map_err(|error| error.to_string())?
                }
                other => return Err(format!("unknown format kind `{other}`")),
            };
            Ok(json!({
                "utc": utc_json(&utc, &lsk, calendar),
                "text": text
            }))
        }
        "etcal" => {
            let et = as_f64(args, "et")?;
            let precision = precision_arg(args)?;
            Ok(json!({
                "et": et,
                "calendar": format::etcal(et, precision)
            }))
        }
        other => Err(format!("unknown tool `{other}`")),
    }
}

fn arg<'a>(args: &'a Value, name: &str) -> Result<&'a Value, String> {
    args.get(name)
        .ok_or_else(|| format!("missing argument `{name}`"))
}

fn as_str<'a>(args: &'a Value, name: &str) -> Result<&'a str, String> {
    arg(args, name)?
        .as_str()
        .ok_or_else(|| format!("`{name}` must be a string"))
}

fn opt_str<'a>(args: &'a Value, name: &str) -> Option<&'a str> {
    args.get(name).and_then(Value::as_str)
}

fn as_f64(args: &Value, name: &str) -> Result<f64, String> {
    arg(args, name)?
        .as_f64()
        .ok_or_else(|| format!("`{name}` must be a number"))
}

fn as_i64(args: &Value, name: &str) -> Result<i64, String> {
    arg(args, name)?
        .as_i64()
        .ok_or_else(|| format!("`{name}` must be an integer"))
}

fn as_i32(args: &Value, name: &str) -> Result<i32, String> {
    let value = as_i64(args, name)?;
    i32::try_from(value).map_err(|_| format!("`{name}` is out of range"))
}

fn as_u8(args: &Value, name: &str) -> Result<u8, String> {
    let value = as_i64(args, name)?;
    u8::try_from(value).map_err(|_| format!("`{name}` is out of range"))
}

fn precision_arg(args: &Value) -> Result<usize, String> {
    match args.get("precision") {
        None => Ok(3),
        Some(value) => {
            let precision = value
                .as_u64()
                .ok_or_else(|| "`precision` must be a non-negative integer".to_string())?;
            if precision > MAX_PRECISION as u64 {
                return Err(format!("`precision` must be between 0 and {MAX_PRECISION}"));
            }
            Ok(precision as usize)
        }
    }
}

fn epoch_arg(args: &Value) -> Result<Epoch, String> {
    if args.get("sec").is_none() && args.get("nanos").is_none() {
        let seconds = as_f64(args, "tai_seconds")?;
        return Epoch::checked_from_tai_seconds(seconds)
            .ok_or_else(|| "`tai_seconds` is non-finite or out of range".to_string());
    }

    let sec = as_i64(args, "sec")?;
    let nanos = match args.get("nanos") {
        Some(value) => value
            .as_i64()
            .ok_or_else(|| "`nanos` must be an integer".to_string())?,
        None => 0,
    };

    let epoch = Epoch::checked_from_parts(sec, nanos)
        .ok_or_else(|| "`sec`/`nanos` are out of range".to_string())?;
    // A returned epoch_json contains both forms. Prefer the exact parts.
    if args.get("tai_seconds").is_some() && as_f64(args, "tai_seconds")? != epoch.tai_seconds() {
        return Err("tai_seconds conflicts with sec/nanos".into());
    }
    Ok(epoch)
}

fn fields_if_integral(sclk: &SclkKernel, ticks: f64) -> Option<Vec<i64>> {
    if !ticks.is_finite() {
        return None;
    }
    let rounded = ticks.round();
    if (ticks - rounded).abs() > 1e-6 {
        return None;
    }
    sclk.fields_from_ticks(rounded).ok()
}

fn calendar_arg(args: &Value) -> Result<Calendar, String> {
    match args
        .get("calendar")
        .map(|_| as_str(args, "calendar"))
        .transpose()?
        .unwrap_or("gregorian")
        .to_ascii_lowercase()
        .as_str()
    {
        "gregorian" => Ok(Calendar::Gregorian),
        "julian" => Ok(Calendar::Julian),
        "mixed" => Ok(Calendar::Mixed),
        other => Err(format!("unknown calendar `{other}`")),
    }
}

fn utc_arg(args: &Value) -> Result<UtcDateTime, String> {
    Ok(UtcDateTime::new(
        as_i32(args, "year")?,
        as_u8(args, "month")?,
        as_u8(args, "day")?,
        as_u8(args, "hour")?,
        as_u8(args, "minute")?,
        as_f64(args, "second")?,
    ))
}

fn date_jdn(args: &Value) -> Result<i64, String> {
    if args.get("jdn").is_some() {
        return as_i64(args, "jdn");
    }

    crate::calendar::calendar_to_jdn(
        as_i32(args, "year")?,
        as_u8(args, "month")?,
        as_u8(args, "day")?,
        calendar_arg(args)?,
    )
    .map_err(|error| error.to_string())
}

fn date_json(jdn: i64) -> Result<Value, String> {
    let (year, month, day) =
        checked_jdn_to_calendar(jdn, Calendar::Gregorian).map_err(|e| e.to_string())?;
    Ok(json!({
        "year": year,
        "month": month,
        "day": day
    }))
}

fn epoch_json(epoch: Epoch) -> Value {
    json!({
        "tai_seconds": epoch.tai_seconds(),
        "sec": epoch.sec(),
        "nanos": epoch.nanos()
    })
}

fn utc_json(dt: &UtcDateTime, lsk: &LeapSecondTable, calendar: Calendar) -> Value {
    let options = FormatOptions::new(9)
        .with_calendar(calendar)
        .with_leap_seconds(lsk);
    json!({
        "year": dt.year,
        "month": dt.month,
        "day": dt.day,
        "hour": dt.hour,
        "minute": dt.minute,
        "second": dt.second,
        "iso8601": format::iso8601_with(dt, &options)
    })
}

fn load_lsk(args: &Value) -> Result<LeapSecondTable, String> {
    match args
        .get("lsk_path")
        .map(|_| as_str(args, "lsk_path"))
        .transpose()?
    {
        Some(path) => {
            let text = fs::read_to_string(path)
                .map_err(|error| format!("cannot read LSK `{path}`: {error}"))?;
            LeapSecondTable::from_lsk(&text)
                .map_err(|error| format!("cannot parse LSK `{path}`: {error}"))
        }
        None => LeapSecondTable::builtin().map_err(|error| format!("bundled LSK: {error}")),
    }
}

fn eop_evidence(tai: Epoch, lsk: &LeapSecondTable, eop: &EopTable) -> Result<Value, String> {
    let (a, b, start) = crate::convert::eop_bracket(tai, lsk, eop).map_err(|e| e.to_string())?;
    let interpolated = tai.sec() != start || tai.nanos() != 0;
    Ok(json!({
        "start_mjd":a.mjd, "end_mjd":b.mjd,
        "interpolated":interpolated,
        "uses_prediction": !a.observed || (interpolated && !b.observed)
    }))
}

fn load_eop(args: &Value) -> Result<EopTable, String> {
    let path = as_str(args, "eop_path")?;
    let text =
        fs::read_to_string(path).map_err(|error| format!("cannot read EOP `{path}`: {error}"))?;

    let series = match args
        .get("eop_series")
        .map(|_| as_str(args, "eop_series"))
        .transpose()?
        .unwrap_or("a")
        .to_ascii_lowercase()
        .as_str()
    {
        "a" | "bulletin_a" => EopSeries::BulletinA,
        "b" | "bulletin_b" => EopSeries::BulletinB,
        "final" | "final_preferred" => EopSeries::FinalPreferred,
        other => return Err(format!("unknown eop_series `{other}`")),
    };

    let table = EopTable::from_finals2000a_series(&text, series)
        .map_err(|error| format!("cannot parse EOP `{path}`: {error}"))?;

    if args
        .get("observed_only")
        .map(|value| value.as_bool().ok_or("observed_only must be a boolean"))
        .transpose()?
        .unwrap_or(false)
    {
        table
            .observed_only()
            .map_err(|error| format!("cannot filter EOP `{path}`: {error}"))
    } else {
        Ok(table)
    }
}

fn load_sclk(args: &Value) -> Result<SclkKernel, String> {
    let path = as_str(args, "sclk_path")?;
    let spacecraft_id = as_i32(args, "spacecraft_id")?;
    let text =
        fs::read_to_string(path).map_err(|error| format!("cannot read SCLK `{path}`: {error}"))?;
    match args.get("native") {
        Some(Value::Bool(true)) => {
            SclkKernel::parse_native(&text, spacecraft_id).map_err(|error| error.to_string())
        }
        None | Some(Value::Bool(false)) => SclkKernel::parse(&text, spacecraft_id)
            .map_err(|error| format!("cannot parse SCLK `{path}`: {error}")),
        _ => Err("`native` must be a boolean".into()),
    }
}

fn sclk_ticks(
    args: &Value,
    sclk: &SclkKernel,
    context: &mut SclkStringContext,
) -> Result<f64, String> {
    if args.get("ticks").is_some() {
        if args.get("clock_string").is_some() {
            return Err("choose ticks or clock_string".into());
        }
        return as_f64(args, "ticks");
    }

    if let Some(text) = opt_str(args, "clock_string") {
        let starts = sclk.partitions().0;
        if !starts.is_empty() {
            return sclk
                .encode_native_sclk_with_context(text, context)
                .map_err(|error| error.to_string());
        }
        let fields = sclk.parse_string(text).map_err(|error| error.to_string())?;
        return sclk
            .ticks_from_fields(&fields)
            .map_err(|error| error.to_string());
    }

    Err("provide either `ticks` or `clock_string`".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stdio_recovers_after_oversize_and_invalid_utf8() {
        let mut data = vec![b' '; MAX_MESSAGE_BYTES * 3];
        data.extend_from_slice(b"\n\xff\n");
        let frame = br#"{"jsonrpc":"2.0","id":42,"method":"ping"}"#;
        data.extend_from_slice(frame);
        data.resize(data.len() + MAX_MESSAGE_BYTES - frame.len(), b' ');
        data.extend_from_slice(b"\r\n");
        let mut output = Vec::new();
        serve(&data[..], &mut output).unwrap();
        let rows: Vec<Value> = std::str::from_utf8(&output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0]["error"]["code"], -32600);
        assert_eq!(rows[1]["error"]["code"], -32700);
        assert_eq!(rows[2]["id"], 42);
    }
}
