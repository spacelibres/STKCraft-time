use stkcraft_time::{sclk::SclkClock, LeapSecondTable, SclkKernel, TimeError};

const RESET: &str = include_str!("kernels/synthetic_partition_reset.tsc");

#[test]
fn checked_pool_errors_match_native_operations() {
    let lsk = LeapSecondTable::builtin().unwrap();
    let data = include_str!("reference/sclk-partition/pool.tsv");
    assert_eq!(data.lines().count(), 25);
    for row in data.lines().skip(1) {
        let cells: Vec<_> = row.split('\t').collect();
        let key = cells[0];
        let original = RESET.lines().find(|line| line.starts_with(key)).unwrap();
        let replacement = if cells[1].is_empty() {
            String::new()
        } else {
            format!("{key} = ( {} )", cells[1])
        };
        let text = RESET.replace(original, &replacement);
        match SclkKernel::parse_native(&text, -999) {
            Err(error) => {
                for cell in &cells[2..] {
                    assert_eq!(format!("E:{error}"), *cell, "{row}");
                }
            }
            Ok(kernel) => {
                let clock = SclkClock {
                    kernel: &kernel,
                    lsk: &lsk,
                };
                let input = "1/001:00:001";
                assert_eq!(
                    format!(
                        "T:{:016x}",
                        kernel.encode_native_sclk(input).unwrap().to_bits()
                    ),
                    cells[2]
                );
                assert_eq!(
                    format!("S:{}", kernel.decode_native_sclk(0.0).unwrap()),
                    cells[3]
                );
                assert_eq!(
                    format!(
                        "T:{:016x}",
                        clock.native_sclk_to_et(input).unwrap().to_bits()
                    ),
                    cells[4]
                );
                assert_eq!(
                    format!("S:{}", clock.native_et_to_sclk(0.0).unwrap()),
                    cells[5]
                );
                assert_eq!(
                    format!("E:{}", clock.native_et_to_sclk(-100.0).unwrap_err()),
                    cells[6]
                );
            }
        }
    }
}

#[test]
fn legacy_numeric_defaults_do_not_mask_missing_native_offsets() {
    let source = RESET.replace("SCLK01_OFFSETS_999", "UNUSED");
    let k = SclkKernel::parse(&source, -999).unwrap();
    assert_eq!(k.offsets(), [0, 0, 0]);
    assert_eq!(
        k.decode_native_sclk(0.0).unwrap_err().spice_short(),
        "SPICE(KERNELVARNOTFOUND)"
    );
    let lsk = LeapSecondTable::builtin().unwrap();
    let clock = SclkClock {
        kernel: &k,
        lsk: &lsk,
    };
    assert_eq!(
        clock.native_et_to_sclk(-100.0).unwrap_err().to_string(),
        "SPICE(KERNELVARNOTFOUND)"
    );
    assert_eq!(
        SclkKernel::parse_native(include_str!("kernels/MRO_SCLKSCET.00120.tsc"), -74)
            .unwrap()
            .partitions()
            .0
            .len(),
        31
    );
}

#[test]
fn field_overflow_returns_a_checked_error() {
    let source = include_str!("reference/sclk-partition/single-zero-start.tsc");
    for (offsets, ticks) in [
        ("0 0 9223372036854775807", 1.),
        ("9223372036854775807 0 0", 6000.),
        ("0 0 0", 1e25),
    ] {
        let k = SclkKernel::parse(
            &source.replacen("( 0 0 1 )", &format!("( {offsets} )"), 1),
            -999,
        );
        assert_eq!(
            k.unwrap().fields_from_ticks(ticks),
            Err(TimeError::Overflow)
        );
    }
}
