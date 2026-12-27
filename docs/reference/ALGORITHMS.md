# Scientific algorithms and proof boundaries

The [catalog](algorithms.json) identifies the Rust functions, primary sources,
comparison tests, mathematical claims and limitations for each algorithm
family. The [Lean file](../../formal/TimeProofs.lean) states every theorem
in the `TimeProofs` namespace. The [MCP interface](../MCP.md) serves the
catalog offline. Use the entry for the actual conversion route.

## What each check establishes

1. **Mathematical validity.** Lean checks identities and inequalities over
   unbounded integers and exact real numbers under explicit hypotheses.
   The [dependency audit](../../formal/Audit.lean) resolves the registered
   names as theorems and checks their transitive dependencies against
   `propext`, `Quot.sound` and `Classical.choice`. No new axioms, proof
   holes or native decision oracles are permitted in those dependencies.
2. **Implementation agreement.** The [Rust bridge](../../tests/formal_bridge.rs)
   exports 111 closed propositions. Lean reduces 11 calendar cases, 24
   normalization and week cases, 48 rounding cases, 27 actual leap labels
   and one sum over 787 source amplitudes. These finite comparisons can
   detect divergence. They do not establish equivalence of arbitrary Rust
   executions to the formal models.
3. **Numerical and physical evidence.** See the [recorded independent
   comparisons](SCIENTIFIC_INTEGRITY.md) for the exact versions, input hashes,
   sample grids and nonzero discrepancies of the previous numerical audit.
   Those historical measurements retain their original version. Each new
   release runs the mapped Rust regression tests. Reference implementations
   can share constants, observations or even a model. A zero residual within
   one comparison does not establish the uncertainty of a clock or orbit.

## Model selection and literature

| Catalog ID | Algorithm and reference | Proof scope and independent checks |
| --- | --- | --- |
| `epoch` | [Euclidean division](https://doc.rust-lang.org/std/primitive.i128.html#method.div_euclid) of TAI nanoseconds | Canonical decomposition, uniqueness, signed seconds bounds. Exercise negative values and checked limits. |
| `duration` | Integer quantization and positive-step recurrence | Floor, ceiling, ties upward and progression. Iterator stopping and overflow remain Rust tests. |
| `calendar` | March-based Gregorian and Julian arithmetic. Compare [USNO and Fliegel & van Flandern (1968)](https://aa.usno.navy.mil/faq/JD_formula) and [SOFA](https://www.iausofa.org/s/sofa_ts_c.pdf). | Calendar cycles, MJD and epoch anchors, including both sides of the 1582 reform. No claim that the USNO sample code covers every extended year. |
| `kernel` | [NAIF kernel conventions](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/req/kernel.html) and [TPARSE](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/cspice/tparse_c.html) | Year window and integer digit recurrence. Native N0067 token, calendar and parser captures cover specific lexical behavior. |
| `utc` | [NAIF leap table](https://naif.jpl.nasa.gov/pub/naif/generic_kernels/lsk/naif0012.tls), step UTC and freeze policy | Adjacent offsets determine day length. A freeze intersects two date bounds. Future offsets require authoritative updates. |
| `historical` | SOFA `iauDat` drift and rate for 1960–1971 | Fractional days cannot cross a segment in exact arithmetic. Inversion assumes a valid nonnegative rate. Mini-leap labels and table contents need comparison with ERFA. |
| `tt` | TT(TAI) from the [SOFA time-scale cookbook](https://www.iausofa.org/s/sofa_ts_c.pdf) | Origin translation by 32.184 s and a noon shift. TT(BIPM) requires a separate realization. |
| `gnss` | [ESA GNSS references](https://gssc.esa.int/navipedia/index.php/Time_References_in_GNSS) and [ITU on BeiDou](https://www.itu.int/hub/2023/06/the-beidou-navigation-satellite-system-and-the-utc-leap-second/) | Origin subtraction gives 1356 weeks plus 14 s. The clock offsets and epoch dates are inputs. Broadcast system corrections are out of scope. |
| `coordinates` | [Soffel et al. (2003), AJ 126, 2687](https://doi.org/10.1086/378162) on the IAU 2000 resolutions and [IAU 2006 Resolution B3, Re-definition of Barycentric Dynamical Time](https://www.iau.org/Iau/Iau/Publications/List-of-Resolutions.aspx) | Affine TT/TCG and TDB/TCB relations, inverse and rate conditions. Compare ERFA `tttcg`, `tcgtt`, `tdbtcb`, `tcbtdb`. |
| `unitim` | Checked `TimeContext` and [CSPICE UNITIM](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/cspice/unitim_c.html) | Evaluate the forward correction at TDT. Bound three ideal inverse iterations with the bundled parameters. Test UTC strings against STR2ET separately from numeric TAI. |
| `implicit_et` | [NAIF time equations (1)–(3)](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/req/time.html), Rust `ImplicitEtModel` | Evaluate P at ET until binary64 equality within 64 steps. Strict contraction gives at most one real solution. The chain rule gives dET/dTAI for a differentiable solution. A rounding cycle returns an error. |
| `legacy_et` | [NAIF time equations](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/req/time.html), low-level `convert` and MCP `utc_to_et` | Up to four forward fixed-point steps and direct inverse. The iteration bound applies to exact performed steps. Different operation order can change low bits. |
| `jdutc` | [N0067 TTRANS evidence](NATIVE_JDUTC.md) | The formal leap plateau loses information. Table caps and historical conventions use captured native comparisons. |
| `compact_tdb` | [NASA HEASARC time tutorial](https://heasarc.gsfc.nasa.gov/docs/xte/abc/time_tutorial.html) | Two sine terms are bounded in magnitude by 0.001672 s. This is a bound on the correction itself. |
| `fairhead` | [Fairhead & Bretagnon (1990), A&A 229, 240–247](https://ui.adsabs.harvard.edu/abs/1990A%26A...229..240F/abstract) and [ERFA dtdb](https://github.com/liberfa/erfa/blob/1a8044cde5b7763295d472a6443387239127c6c8/src/dtdb.c) | Harmonic sum bound, five-band Horner identity, time domain and mass adjustment. The reference model's DE405 comparison has its own data and date limits. |
| `observer` | Moyer (1981), Murray (1983) and Simon et al. (1994) as implemented in [ERFA](https://github.com/liberfa/erfa/blob/1a8044cde5b7763295d472a6443387239127c6c8/src/dtdb.c#L118-L156) | At fixed phases, common distance scaling and geocenter cancellation. Supply UT1, east longitude in radians and cylindrical coordinates in km. |
| `ut1` | [USNO finals2000A layout](https://maia.usno.navy.mil/ser7/readme.finals2000A) and [Astropy IERS](https://docs.astropy.org/en/stable/_modules/astropy/utils/iers/iers.html) | Leap-aware interpolation preserves UT1 minus TAI and both endpoints. A raw interpolator adds a fraction of the leap step at the same fraction before the step. Predictions and omitted subdaily effects remain physical limitations. |
| `sclk` | [NAIF SCLK Required Reading](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/req/sclk.html) | Nonzero same-segment affine inverse, positive radix decomposition and translation within a partition. Compare MRO and JUICE kernels and explicit synthetic edge cases. |
| `display` | [WebGeocalc](https://naif.jpl.nasa.gov/naif/webgeocalc.html), [TIMOUT](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/cspice/timout_c.html) and [captured WGC behavior](../../tests/reference/wgc-gps-input/README.md) | Final-minute carry, decimal magnitude rounding and week arithmetic. The signed 32-bit input product is unwrapped only for weeks −3550 through 3550. Output saturation and formatting have separate tests. |

## Two examples of interpreting bounds

For the NAIF periodic term `K sin(M + EB sin M)`, with `M = M0 + M1 t`,
the absolute slope bound follows from the 1-Lipschitz property of sine.
The nominal decimal constants give `|K| (1 + |EB|) |M1| ≤ 3.36 × 10⁻¹⁰`.
The theorem `unitim_inverse_three` bounds ideal inverse iteration error
after an exact forward step. Binary64 rounding, library sine evaluation,
physical timing accuracy and replacement kernels lie outside this result.

For geocentric TDB, `split_date` gives `|t| ≤ 0.05` Julian millennia on
the inclusive TT interval JD 2433282.5 to 2469807.5. Each harmonic is
bounded by the absolute amplitude of its source decimal. The Rust bridge
extracts the 787 amplitudes as integer picoseconds. Lean checks their sum
of 1,830,710,094 ps against a conservative budget of 1,990,000,000 ps.
With the separate JPL adjustment bound, the ideal total correction has
magnitude at most 0.002 s. This leaves the frequency and phase data,
the approximation residual, iteration convergence and floating evaluation
to separate analysis. In particular, amplitude alone cannot prove convergence.

## Reproduce the checks

Use Rust and [Lean with Lake](https://leanprover-community.github.io/install/project.html).
The exact toolchain and dependency revisions are in [lean-toolchain](../../formal/lean-toolchain)
and [lake-manifest.json](../../formal/lake-manifest.json). From the repository root
in a POSIX shell, run the following. The initial cache download needs network access.

```sh
STKCRAFT_LEAN_WITNESSES=1 cargo test --locked --features mcp --test formal_bridge --test scientific_evidence
cd formal
lake exe cache get Mathlib.Analysis.SpecialFunctions.Trigonometric.Bounds Mathlib.Tactic.Linarith Mathlib.Tactic.FieldSimp Mathlib.Tactic.Ring Mathlib.Tactic.NormNum
lake build
lake env lean -DwarningAsError=true Audit.lean
lake env lean -DwarningAsError=true .lake/RustWitnesses.lean
```

The [CI job](../../.github/workflows/formal.yml) runs for changes and
release publication. When adding a model, cite the defining paper or
standard, identify an independent comparison implementation where available,
record units, domain, exclusions and tests, and register its theorem names.
The [catalog tests](../../tests/scientific_evidence.rs) check the Rust entry
points, test files, tool coverage and declaration names. A reviewer must
still check that the theorem statement models the intended algorithm.
