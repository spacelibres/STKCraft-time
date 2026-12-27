<p align="center">
  <img src="site/brand/albatross.svg" alt="STKCraft — Albatross" width="72">
</p>

<p align="center">
  <a href="https://crates.io/crates/stkcraft-time">crates.io</a> ·
  <a href="https://docs.rs/stkcraft-time">API reference</a> ·
  <a href="https://github.com/spacelibres/STKCraft-time">source</a> ·
  <a href="https://github.com/spacelibres/STKCraft-time/wiki">wiki</a> ·
  <a href="https://www.stkcraft.com">STKCraft</a>
</p>

# `stkcraft-mcp` — MCP server

`stkcraft-mcp` exposes the `stkcraft-time` API as a
[Model Context Protocol](https://modelcontextprotocol.io/) server over
stdio. It is optional and requires the `mcp` feature (which enables `std`
and `serde_json`).

## Build and run

```sh
cargo build --release --features mcp --bin stkcraft-mcp
cargo run   --release --features mcp --bin stkcraft-mcp
```

The process speaks newline-delimited JSON-RPC 2.0 on stdin/stdout. Logs
and errors go to stderr; stdout is reserved for protocol messages.

## Client configuration

Point your MCP client at the built binary:

```json
{
  "mcpServers": {
    "stkcraft-time": {
      "command": "/absolute/path/to/target/release/stkcraft-mcp",
      "args": []
    }
  }
}
```

During development, `cargo run --release` works as well:

```json
{
  "mcpServers": {
    "stkcraft-time": {
      "command": "cargo",
      "args": [
        "run",
        "--release",
        "--features", "mcp",
        "--bin", "stkcraft-mcp",
        "--manifest-path", "/absolute/path/to/STKCraft-time/Cargo.toml"
      ]
    }
  }
}
```

## Protocol

Supported requests:

| Method | Purpose |
|---|---|
| `initialize` | Negotiates the protocol and reports the `tools` capability. |
| `tools/list` | Returns the tool definitions and JSON input schemas. |
| `tools/call` | Invokes one tool. Library errors are returned as `isError: true` content. |
| `ping` | Liveness check. |

Notifications such as `notifications/initialized` receive no response,
as required by JSON-RPC 2.0. The server advertises only MCP protocol
version `2024-11-05`; a request for another version receives that
supported version in the `initialize` result. Invalid requests, including
a missing `method`, receive a `-32600` error, and oversized messages are
rejected.

## Tools

UTC, TAI↔ET/TT, SCLK, and WGC GPS and calendar tools accept an optional `lsk_path`.
When omitted, the server uses the bundled `naif0012.tls` snapshot (last leap
second `2017-01-01`). The legacy `tai_to_gps`, `gps_to_tai` and `etcal`
tools have no `lsk_path` argument. UTC tools accept `calendar`: `gregorian`
(default), `julian`, or `mixed`.

| Tool | Required arguments | Returns |
|---|---|---|
| `scientific_evidence` | Optional `tool` or `algorithm` | Versioned algorithms, sources, proof names, tests and limitations. |
| `lsk_info` | — (`lsk_path` optional) | Coverage dates/JDNs, entries, source and policy. |
| `delta_at` | `jdn`, or `year`/`month`/`day` | `TAI - UTC` in whole seconds. |
| `utc_to_tai` | UTC fields | TAI seconds, sec/nanos, ISO 8601. |
| `tai_to_utc` | `tai_seconds`, or `sec` + `nanos` | Civil UTC fields and ISO 8601. |
| `utc_to_et` | UTC fields | NAIF ET. |
| `et_to_utc` | `et` | Civil UTC fields and ISO 8601. |
| `tai_to_tt` | `tai_seconds`, or `sec` + `nanos` | TT seconds past J2000 TT. |
| `tai_to_gps` | `tai_seconds`, or `sec` + `nanos` | GPS seconds past the GPS epoch. |
| `gps_to_tai` | `gps_seconds` | TAI epoch. |
| `wgc_week_tow_to_et` | `week_tow`, optional `lsk_path` | Checked ET for a WGC GPS week/TOW string. |
| `wgc_gps_seconds_to_et` | `gps_seconds`, optional `lsk_path` | Checked ET for finite GPS seconds past GPS zero. |
| `wgc_et_to_gps_seconds` | `et`, optional `lsk_path` | WGC's six-decimal numeric GPS seconds display cell. |
| `wgc_gps_seconds_to_week_tow` | `gps_seconds`, optional `lsk_path` | WGC's six-decimal GPS week/TOW display. |
| `wgc_format_output` | `et`, `system`, `format`, optional `picture` and `lsk_path` | A numeric or text output cell under `value`. |
| `wgc_et_to_calendar` | `et`, `system`, `format`, optional `lsk_path` | WGC-style six-decimal `ymd` or `doy` calendar string. |
| `utc_to_ut1` | UTC fields, `eop_path` | UT1 seconds past `2000-01-01T00:00:00 UT1`. |
| `ut1_to_utc` | `ut1_seconds`, `eop_path` | Civil UTC fields and ISO 8601. |
| `sclk_to_et` | `sclk_path`, `spacecraft_id`, and `ticks` or `clock_string` | Ticks, optional fields, ET and TAI. |
| `et_to_sclk` | `sclk_path`, `spacecraft_id`, `et` | Ticks, optional fields and clock string. |
| `format_utc` | UTC fields, optional `kind`, `precision`, `pattern`, `calendar`, `lsk_path` | Formatted string. |
| `etcal` | `et`, optional `precision` | SPICE calendar string. |

EOP tools also accept `eop_series` (`a`, `b`, `final`) and
`observed_only` (boolean). The UT1 tools return an `eop` object with
`start_mjd`, `end_mjd`, `interpolated` and `uses_prediction`. A prediction
at the upper endpoint contributes only when interpolation uses it. Select
`observed_only: true` to filter predictions before conversion.

`sclk_path` must be a type-1 SCLK kernel. Supply one of ticks and clock
string. When passing a returned TAI object back to the service, the exact
`sec` and `nanos` fields take priority and `tai_seconds` must agree.

The WGC calendar `system` is one of `UTC`, `TDB`, `TT`, `TDT`, or `GPS`.
For `wgc_format_output`, use the uppercase format names and numeric CUSTOM
picture subset in [the API guide](API.md). The original calendar tool
retains its lowercase `ymd` and `doy` arguments. Both SCLK tools accept
`native: true` to require explicit native string metadata at load time.
JSON cannot carry NaN or infinity as a number, and
checked ET conversions also reject non-finite week/TOW values. GPS seconds
and calendar output cells are display-rounded, not lossless epoch values.
The server enables round-trip binary64 JSON parsing so that an encoded
finite number is not silently shifted to a neighboring binary64 value.

`format_utc` accepts `calendar` (`gregorian`, `julian`, `mixed`) and
`lsk_path`. Rounding uses that kernel's day lengths, so
`2016-12-31T23:59:59.9999` with `precision: 3` returns
`2016-12-31T23:59:60.000Z` instead of the next day. Only the final minute
of a leap-second day is affected; `12:34:59.9999` still rounds to
`12:35:00.000`. Without `lsk_path` the bundled `naif0012.tls` is used.

`precision` is limited to `0..=9`. `tai_seconds` may be replaced by an
integer `sec` plus `nanos` for exact epoch exchange. SCLK tools accept
continuous ticks; `fields` and `clock_string` are `null` when the tick
value is not integral.

### Checking the scientific basis of a calculation

```json
{"jsonrpc":"2.0","id":42,"method":"tools/call","params":{"name":"scientific_evidence","arguments":{"tool":"utc_to_et"}}}
```

Use `{"algorithm":"implicit_et"}` for the Rust fixed point and velocity
scale. The `utc_to_et` tool keeps its legacy evaluation order.

Omit both filters to enumerate the catalog, including Rust-only models.
Use `{"algorithm":"fairhead"}` for a single model. Unknown keys, unknown
names and simultaneous filters return a tool error. The tool reads the
embedded catalog without opening any network or kernel resource.

Read `scope`, `claim` and `limits` together. Resolve theorem names in
`namespace` under `source_root` + `module`. Test names identify
`tests/<name>.rs`. Matching tools can have multiple conditional paths.
The catalog describes the algorithm, not an execution trace. Preserve
kernel identifiers, input units, actual prediction flags and independent
comparison residuals separately. The `utc_to_et` tool calls the legacy
fixed-point path. Use Rust `TimeContext` for checked UNITIM/TTRANS
compatibility. See [algorithm evidence](reference/ALGORITHMS.md).

### `utc_to_et` example

Request:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "utc_to_et",
    "arguments": {
      "year": 2016,
      "month": 12,
      "day": 31,
      "hour": 23,
      "minute": 59,
      "second": 60.5
    }
  }
}
```

Response content (pretty-printed here; the server returns it as one text
block):

```json
{
  "utc": {
    "year": 2016,
    "month": 12,
    "day": 31,
    "hour": 23,
    "minute": 59,
    "second": 60.5,
    "iso8601": "2016-12-31T23:59:60.500000000Z"
  },
  "et": 536500868.6839298
}
```

### `sclk_to_et` example

```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "method": "tools/call",
  "params": {
    "name": "sclk_to_et",
    "arguments": {
      "sclk_path": "/path/to/MRO_SCLKSCET.00001.tsc",
      "spacecraft_id": -74,
      "clock_string": "123:45"
    }
  }
}
```

## Behaviour and limits

- The server reads only the files named by the caller. It performs no
  network I/O.
- UTC before the first LSK entry returns a tool error
  (`UtcOutOfRange`); it is never guessed.
- `23:59:60.x` without a positive leap second, and `23:59:59.x` on a
  shortened day, return `InvalidLeapSecond`.
- Non-finite EOP samples are rejected with `EopParse`.
- UT1 requires bracketing EOP samples around the UTC day; the last
  sample day is not usable as an epoch boundary.
- SCLK support is limited to type-1 clocks. Clocks with partition metadata use
  the native string path and a parser context retained per stdio session.
  The `et_to_sclk` response reports continuous `ticks` when available. At
  a boundary accepted only by the discrete string conversion, `ticks` and
  `fields` are null. A failed partitioned discrete string decode returns an
  MCP tool error containing its error symbol instead of a successful null.
  A single zero-start partition still yields a native partition prefix and
  padded clock fields. The legacy `SclkMap` field interface remains separate.
  Field-vector operations retain their documented partition limits.
- Tool arguments are JSON numbers/strings. To pass a leap-second label,
  use `"second": 60.5`; do not pass a formatted string as a number.

## Tests

```sh
cargo test --features mcp
cargo clippy --all-targets --features mcp -- -D warnings
```
