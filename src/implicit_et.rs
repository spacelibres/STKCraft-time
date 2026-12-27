//! Implicit ET from [NAIF time.req, equations (1)–(3)](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/req/time.html).
//!
//! The independent variable of the periodic correction is ET. For N0067
//! UNITIM operation order (correction evaluated at TT), use
//! [`TimeContext`](crate::contract::TimeContext). The two routes can round
//! differently. Neither is a high-accuracy relativistic time ephemeris.

use crate::{
    convert::relative_seconds, leap::DELTA_T_A, math, naif::angles, Epoch, LeapSecondTable,
};

const NOON: i64 = 43_200;
const MAX_RELATIVE_SECONDS: f64 = 1.0e13;

/// Validated DELTET parameters for an implicit ET evaluation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImplicitEtModel {
    delta_t_a: f64,
    k: f64,
    eb: f64,
    m0: f64,
    m1: f64,
}

/// Time and velocity scale evaluated at the same fixed point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EtEvaluation {
    /// Approximate TDB seconds past J2000.
    pub et_seconds: f64,
    /// Multiply a velocity per ET second by this ratio to obtain velocity per TAI second.
    pub d_et_d_tai: f64,
}

/// Checked implicit model failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImplicitEtError {
    /// Invalid DELTET parameters or insufficient contraction bound.
    InvalidCoefficients,
    /// Non-finite value or inverse TAI displacement from 2000-01-01 noon beyond 10^13 seconds.
    OutOfRange,
    /// Binary64 iteration failed to stabilize within 64 steps.
    NonConvergent,
}

impl core::fmt::Display for ImplicitEtError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::InvalidCoefficients => "invalid implicit ET coefficients",
            Self::OutOfRange => "implicit ET evaluation outside supported range",
            Self::NonConvergent => "implicit ET iteration did not stabilize",
        })
    }
}

#[cfg(feature = "std")]
impl std::error::Error for ImplicitEtError {}

impl ImplicitEtModel {
    /// Extract and validate the table's DELTET coefficients. Leap entries are
    /// needed for civil time conversion only.
    pub fn from_lsk(lsk: &LeapSecondTable) -> Result<Self, ImplicitEtError> {
        Self::new(lsk.delta_t_a, lsk.k, lsk.eb, lsk.m0, lsk.m1)
    }

    /// Supply DELTA_T_A and K in seconds, dimensionless EB, M0 in radians and
    /// M1 in rad/s. Require TT-TAI within 10^-12 s of 32.184 s, |K| ≤ 1 s,
    /// 0 ≤ EB < 1 and |K| (1 + EB) |M1| < 0.5.
    pub fn new(delta_t_a: f64, k: f64, eb: f64, m0: f64, m1: f64) -> Result<Self, ImplicitEtError> {
        if ![delta_t_a, k, eb, m0, m1].into_iter().all(f64::is_finite)
            || math::abs(delta_t_a - DELTA_T_A) > 1e-12
            || math::abs(k) > 1.0
            || !(0.0..1.0).contains(&eb)
            || math::abs(k) * (1.0 + eb) * math::abs(m1) >= 0.5
        {
            return Err(ImplicitEtError::InvalidCoefficients);
        }
        Ok(Self {
            delta_t_a,
            k,
            eb,
            m0,
            m1,
        })
    }

    fn correction(self, et: f64) -> Result<(f64, f64, f64), ImplicitEtError> {
        let (mean, eccentric) = angles(et, self.eb, self.m0, self.m1);
        if !eccentric.is_finite() {
            return Err(ImplicitEtError::OutOfRange);
        }
        Ok((self.k * math::sin(eccentric), mean, eccentric))
    }

    /// Solve ET = TT + P(ET) and compute 1 / (1 - P'(ET)).
    /// Resolution decreases as the distance from J2000 grows.
    pub fn evaluate(self, epoch: Epoch) -> Result<EtEvaluation, ImplicitEtError> {
        let tai = relative_seconds(epoch, NOON, 0);
        let tt = tai + self.delta_t_a;
        let mut et = tt;
        // An exact contraction can still alternate between adjacent binary64 values.
        for _ in 0..64 {
            let (correction, mean, eccentric) = self.correction(et)?;
            let next = tt + correction;
            if next == et {
                let slope =
                    self.k * math::cos(eccentric) * (1.0 + self.eb * math::cos(mean)) * self.m1;
                let rate = 1.0 / (1.0 - slope);
                if !rate.is_finite() {
                    return Err(ImplicitEtError::OutOfRange);
                }
                return Ok(EtEvaluation {
                    et_seconds: next,
                    d_et_d_tai: rate,
                });
            }
            et = next;
        }
        Err(ImplicitEtError::NonConvergent)
    }

    /// Direct inverse within 10^13 TAI seconds of 2000-01-01 noon TAI,
    /// rounding the signed displacement to nanoseconds.
    /// Absolute binary64 ET can have coarser resolution than an [`Epoch`].
    pub fn epoch_from_et(self, et: f64) -> Result<Epoch, ImplicitEtError> {
        if !et.is_finite() {
            return Err(ImplicitEtError::OutOfRange);
        }
        let tai = et - self.correction(et)?.0 - self.delta_t_a;
        if !tai.is_finite() || math::abs(tai) > MAX_RELATIVE_SECONDS {
            return Err(ImplicitEtError::OutOfRange);
        }
        // The displacement bound makes truncation and adding noon safe.
        let whole = tai as i64;
        let fraction_ns = math::round((tai - whole as f64) * 1e9) as i64;
        Epoch::checked_from_parts(whole + NOON, fraction_ns).ok_or(ImplicitEtError::OutOfRange)
    }
}
