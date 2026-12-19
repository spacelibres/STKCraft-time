# Scientific integrity review

Reviewed on 2026-12-19 for STKCraft Time 0.2.8. The baseline was 0.2.7.
The audit distinguishes exact definitions, implementation comparisons,
measurements, predictions and synthetic tests. An agreement statistic
applies to the stated inputs, model and precision only.

## Findings and repairs

| Risk | Reproduction in the baseline | Correction and regression |
| --- | --- | --- |
| Incorrect scientific origin | A synthetic LSK with DELTA_T_A = 33 gave about +0.816 seconds at the origin of TT(TAI). TCG, TCB and both non-SPICE TDB functions inherited the shift. | Use the exact TT origin in integer seconds and nanoseconds. Keep the chosen LSK on NAIF ET and TDT spacecraft-clock paths. [Scale checks](../../tests/scientific_integrity.rs) |
| Historical extrapolation | The standalone 1960–1971 drift model returned 52.496946 s at MJD 57754. Rounding up the MJD just before 1968-02-01 applied the next segment prematurely and changed the offset by 0.1 s. | Reject out-of-domain MJDs and select the historical row using the integral civil day. For 2017-01-01 use the leap table, which gives 37 s. |
| GPS cancellation | At GPS seconds −0.123456789, adding the large epoch offset first lost 47 ns. | Convert the relative interval before shifting the integer origin. Test both signs down to 1 ns. Large floating-point inputs still have binary64 precision limits. |
| Incorrect EOP provenance | An unknown UT1 flag could become an observation. A damaged Bulletin B field could select Bulletin A. Duplicate dates could discard conflicting data. | Apply the [USNO fixed-column specification](https://maia.usno.navy.mil/ser7/readme.finals2000A), including MJD columns 8–15, flag 58, A 59–68 and B 155–165. Check calendar agreement and require midnight samples. Only absent final data permits fallback. |
| Apparent precision | Subtracting a full leap offset and adding it back changed a midnight value of −0.4077601 s to −0.4077600999999973 s. The diagnostic binary rounded to nine decimals. | Return the recorded midnight offset directly. Interpolate after translating both endpoints to the query offset. Print round-trip precision, reject invalid comparisons and cover the final complete interval. |
| Input ambiguity | A malformed MCP observation filter could permit predictions. Outside-table values within a small tolerance could be clamped to an endpoint. | Enforce argument types, report interpolation and prediction use, and enforce the actual MJD range. Test invalid day fractions and inconsistent epoch representations. |

## Source contracts

- [NASA/JPL NAIF Time Required Reading](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/req/time.html)
  defines the SPICE ET coordinate and its J2000 origin. The
  [NAIF LSK](https://naif.jpl.nasa.gov/pub/naif/generic_kernels/lsk/naif0012.tls)
  supplies the leap table and approximate periodic model. The
  [NASA HEASARC timing tutorial](https://heasarc.gsfc.nasa.gov/docs/xte/abc/time_tutorial.html)
  gives the separate two-term approximation. These numerical models have
  different residuals. A CSPICE bit match does not measure physical TDB error.
- [ESA TM-23, Volume I](https://gssc.esa.int/navipedia/GNSS_Book/ESA_GNSS-Book_TM-23_Vol_I.pdf),
  section on GNSS time and Appendix A, equation A.16, and the
  [IAU SOFA time-scale cookbook](https://www.iausofa.org/s/sofa_ts_c.pdf)
  support TT(TAI) = TAI + 32.184 s. The J2000 TT origin corresponds to
  43,167 whole seconds and 816,000,000 ns after 2000-01-01 TAI midnight.
- [ESA GNSS time references](https://gssc.esa.int/navipedia/index.php/Time_References_in_GNSS)
  place the GPS origin at 1980-01-06 UTC midnight and the BeiDou origin
  at 2006-01-01 UTC midnight. The LSK supplies 19 s and 33 s respectively
  for TAI minus UTC. These are nominal coordinates. Actual clock realization,
  steering and broadcast corrections require additional data. See the
  [BeiDou checks](../../tests/bdt.rs).
- [IERS Bulletin C 72](https://datacenter.iers.org/data/16/bulletinc-072.txt)
  confirms the retained 37 s TAI−UTC offset through the end of 2026.
  The LSK holds the last value for later dates. Treat that as a table
  assumption and check future IERS announcements before operational use.
- [NASA/JPL SCLK Required Reading](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/req/sclk.html)
  specifies partitions and how ambiguous readings are resolved.
  The [clock corpus](../../tests/reference/sclk-partition/README.md)
  covers a real 31-partition MRO kernel and explicitly synthetic error
  cases. [WebGeocalc captures](../../tests/reference/wgc-gps-input/README.md)
  check service display behavior. Display rounding, week overflow rules
  and fallback strings must not be used as exact continuous coordinates.

## Independent replay results

Windows x86-64, release Python wheel, SpiceyPy 8.3.0 with CSPICE N0067,
PyERFA 2.0.1.5. The Rust implementation ran separately from the reference
libraries. The checks read existing inputs and never regenerate expectations.

| Reference | Sampling | Largest absolute difference in seconds |
| --- | --- | ---: |
| CSPICE STR2ET vs checked UTC to ET | Every UTC midnight from 1972-01-01 through 2026-12-31, 20,089 samples, plus 27 positive leap labels | 0, identical binary64 bits |
| Nominal GPS vs ERFA DAT, GPS and BDT elapsed-time difference and round trips | 17,162 UTC midnights from 1980-01-06 through 2026-12-31, including mathematical BDT before its origin | 0 |
| ERFA DAT vs historical source | 13,149 checks on 4,383 dates from 1960 through 1971 at midnight, noon and the largest binary64 fraction below one | 0 |
| ERFA DAT vs integer leap table | Same 20,089 UTC midnights | 0 |
| ERFA DTDB vs geocentric TDB−TT | 36,526 TT midnights from 1950-01-01 through 2050-01-01 inclusive | 5.638e-18 |
| ERFA vs scientific TDB and TCG coordinates | Same TT midnight grid | 0 on this grid |
| ERFA vs TCB coordinate | Same TT midnight grid | 2.3842e-7 |
| ERFA coordinate fixture | Separate 950 TAI epochs | TT 0, TCG and TCB 2.3842e-7 |

The official LSK SHA-256 was
`678e32bdb5a744117a467cd9601cd6b373f0e9bc9bbde1371d5eee39600a039b`.
The bundled file SHA-256 was
`c3c6c3d1736b8518869b85cace7d4fdc57fedc87ffc402a2a7ac5e67169f8757`.
Whitespace differs. The text tokens agree, and all 28 date/offset pairs
and five constants were checked against the original CSPICE pool.

### Earth rotation

The [IERS finals2000A.all snapshot](https://datacenter.iers.org/data/9/finals2000A.all)
used on 2026-12-19 had SHA-256
`d5d82c50f00c07768116e124da0863c663d2eaaad82661a6950be1f19396d92c`.
The live URL changes. Retain the original input for exact replay.

- There were 19,708 Bulletin A rows flagged I, 372 predictions flagged P
  and 50 blank placeholders. Bulletin B supplied 19,662 final values.
  Independent column extraction reproduced all 20,080 A, 19,662 B and
  20,080 final-preferred records including their prediction flags.
- Bulletin A DUT1 at 20,079 UTC midnights matched the parsed values
  exactly. The last sample closes the preceding interpolation interval.
  All 25 positive leaps in this file were included.
- Astropy 8.0.2 used the same input file with final values preferred.
  On 40,158 comparisons at the start and halfway point of each UTC day,
  maximum absolute DUT1 differences were 0 s on ordinary days and
  1.1103e-16 s in the leap-boundary group. A half day in UTC quasi-JD
  on a positive leap day corresponds to 12:00:00.5 UTC.
- This tests interpolation against another implementation using shared
  data. It cannot validate the underlying predictions. The model omits
  subdaily ocean-tide and libration terms. See
  [IERS Conventions, Chapter 5](https://iers-conventions.obspm.fr/content/chapter5/icc5.pdf).
  Use observed-only samples when predictions are unsuitable.

## Reproduction

Install the wheel built from this revision and the reference packages
above. Supply the original NASA file and an independently acquired IERS
file. The sample counts and residuals can change with the EOP snapshot.

```sh
python tools/validate_scientific_integrity.py --lsk /path/to/original/naif0012.tls --eop /path/to/finals2000A.all
python tools/validate_ut1.py --eop /path/to/finals2000A.all --max-zero-diff 0
python tools/validate_ut1_astropy.py --eop /path/to/finals2000A.all --step 1
python tools/check_sclk_native.py
cargo test --locked --features mcp --test scientific_integrity --test wgc_formats
cargo test --locked --test tcg_tcb --test dtdb_iau --test dtdb_observer -- --nocapture
```

The checked scientific context enforces its published model window.
Low-level formulas can extrapolate outside it. Pre-1972 civil UTC uses
the separately selected historical model. The raw NAIF historical JDUTC
contract has its own [evidence and limits](NATIVE_JDUTC.md).
No finite replay certifies every kernel, custom format, observer or date.
