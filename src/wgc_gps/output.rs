//! WebGeocalc output cells for the captured TIME_CONVERSION matrix.

use super::{
    display_week_tow, et_to_calendar_doy, et_to_calendar_ymd, et_to_gps_display_seconds, fields_at,
    round_display_six, rounding_shift, WgcCalendarSystem as System,
};
use crate::{
    contract::{ContractError, NaifEt},
    leap::{LeapSecondPolicy, LeapSecondSource},
    naif, LeapSecondTable,
};
use alloc::{format, string::String};

/// A WebGeocalc output value. Numeric cells retain the sign of rounded zero.
#[derive(Debug, PartialEq)]
pub enum WgcOutput {
    /// A calendar, Julian date, week/TOW or custom string.
    Text(String),
    /// A displayed count of seconds, rounded to six decimal places.
    Number(f64),
}

/// Errors from the WebGeocalc output dispatcher.
#[derive(Debug)]
#[non_exhaustive]
pub enum WgcFormatError {
    /// Unknown output format.
    UnsupportedFormat,
    /// Picture outside the supported TIMOUT subset.
    UnsupportedPicture,
    /// Invalid kernel model or time outside the conversion domain.
    Contract(ContractError),
}

impl From<ContractError> for WgcFormatError {
    fn from(error: ContractError) -> Self {
        Self::Contract(error)
    }
}

impl core::fmt::Display for WgcFormatError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::UnsupportedFormat => f.write_str("unsupported WGC output format"),
            Self::UnsupportedPicture => f.write_str("unsupported WGC custom picture"),
            Self::Contract(error) => error.fmt(f),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for WgcFormatError {}

/// Format one checked ET as a WGC TIME_CONVERSION output cell.
///
/// Uses uppercase request names. For the five supported output systems,
/// spacecraft formats fall back to calendar output, as do GPS-only formats
/// on other systems. CUSTOM supports numeric calendar tokens with up to six
/// fractional places and optional trailing `::RND` on seconds.
/// See `docs/API.md` for the observed matrix and coverage limits.
///
/// # Errors
/// Unsupported pictures and unknown formats fail explicitly. Propagates
/// calendar range, kernel model and non-finite arithmetic errors.
pub fn format_output(
    et: NaifEt,
    system: System,
    format: &str,
    picture: Option<&str>,
    lsk: &LeapSecondTable,
) -> Result<WgcOutput, WgcFormatError> {
    use WgcOutput::{Number, Text};
    let non_finite = |_| ContractError::NonFinite;
    Ok(match format {
        "WEEK_TOW" if system == System::Gps => {
            let gps = super::gps_at_et(et.seconds(), lsk);
            Text(display_week_tow(gps).map_err(non_finite)?)
        }
        "SECONDS_PAST_GPS0" if system == System::Gps => {
            Number(et_to_gps_display_seconds(et, lsk).map_err(non_finite)?)
        }
        "SECONDS_PAST_J2000" | "JULIAN" => {
            let seconds = j2000_seconds(et, system, lsk)?;
            if format == "JULIAN" {
                let jd = 2_451_545.0 + seconds / 86_400.0;
                Text(format!(
                    "{} JD {}",
                    super::fixed_decimal(jd, 10),
                    system.label()
                ))
            } else {
                Number(round_display_six(seconds).map_err(non_finite)?)
            }
        }
        "CALENDAR_DOY" => Text(et_to_calendar_doy(et, system, lsk)?),
        "CUSTOM" => Text(match picture {
            Some(picture) => custom(et, system, picture, lsk)?,
            None => et_to_calendar_ymd(et, system, lsk)?,
        }),
        "CALENDAR"
        | "CALENDAR_YMD"
        | "SPACECRAFT_CLOCK_STRING"
        | "SPACECRAFT_CLOCK_TICKS"
        | "WEEK_TOW"
        | "SECONDS_PAST_GPS0" => Text(et_to_calendar_ymd(et, system, lsk)?),
        _ => return Err(WgcFormatError::UnsupportedFormat),
    })
}

// GPS-labelled J2000 and Julian output use ET in the WGC captures.
// UTC keeps elapsed fractions throughout a leap second, unlike formal JDUTC.
fn j2000_seconds(et: NaifEt, system: System, lsk: &LeapSecondTable) -> Result<f64, ContractError> {
    let seconds = match system {
        System::Tdb | System::Gps => et.seconds(),
        System::Tdt | System::Tt => naif::et_to_tt(et.seconds(), lsk),
        System::Utc => {
            if lsk.source() != LeapSecondSource::IersOnly
                || lsk.policy() != LeapSecondPolicy::TableDriven
            {
                return Err(ContractError::NaifKernelModelRequired);
            }
            let (day, _) = naif::utc::day_seconds(
                et.seconds(),
                lsk.entries(),
                [lsk.delta_t_a, lsk.k, lsk.eb, lsk.m0, lsk.m1],
            )?;
            // N0067 DELTET selects the active offset at the actual instant,
            // but evaluates the periodic term at the nearest whole ET second.
            // Subtract the combined correction once to retain the JD low bit.
            let date = i64::from(day) - 730_119 + crate::calendar::J2000_JDN;
            let entries = &lsk.entries()[..lsk.entries().len().min(naif::utc::MAX_LEAP_ENTRIES)];
            let index = entries.partition_point(|e| e.jdn <= date);
            let delta = if index == 0 {
                f64::from(entries[0].delta_at) - 1.0
            } else {
                f64::from(entries[index - 1].delta_at)
            };
            let anomaly = lsk.m0 + lsk.m1 * crate::math::round(et.seconds());
            let eccentric = anomaly + lsk.eb * crate::math::sin(anomaly);
            et.seconds() - (lsk.delta_t_a + delta + lsk.k * crate::math::sin(eccentric))
        }
    };
    if seconds.is_finite() {
        Ok(seconds)
    } else {
        Err(ContractError::NonFinite)
    }
}

fn custom(
    et: NaifEt,
    system: System,
    picture: &str,
    lsk: &LeapSecondTable,
) -> Result<String, WgcFormatError> {
    use WgcFormatError::UnsupportedPicture;
    let (mut rest, round) = match picture.trim_end().strip_suffix("::RND") {
        Some(body) => (body.trim_end(), true),
        None => (picture.trim_end(), false),
    };
    let fraction = rest.split_once("SC.").map_or(0, |(_, tail)| {
        tail.bytes().take_while(|&c| c == b'#').count()
    });
    if rest.is_empty()
        || fraction > 6
        || rest.matches("SC").count() > 1
        || (round && !rest.contains("SC"))
    {
        return Err(UnsupportedPicture);
    }
    let shift = if round { rounding_shift(fraction) } else { 0.0 };
    let f = fields_at(et, system, lsk, shift)?;
    if !(1..=9999).contains(&f.year) {
        return Err(ContractError::EpochOutOfRange.into());
    }
    let mut output = String::new();
    while !rest.is_empty() {
        let (size, text) = if rest.starts_with("YYYY") {
            (4, format!("{:04}", f.year))
        } else if rest.starts_with("DOY") {
            (3, format!("{:03}", f.doy))
        } else if rest.starts_with("MM") {
            (2, format!("{:02}", f.month))
        } else if rest.starts_with("DD") {
            (2, format!("{:02}", f.date))
        } else if rest.starts_with("HR") {
            (2, format!("{:02}", f.hour))
        } else if rest.starts_with("MN") {
            (2, format!("{:02}", f.minute))
        } else if rest.starts_with("SC") {
            if fraction == 0 {
                (2, format!("{:02}", f.second))
            } else {
                let micros = format!("{:06}", f.micro);
                (
                    3 + fraction,
                    format!("{:02}.{}", f.second, &micros[..fraction]),
                )
            }
        } else if b" T-:/.".contains(&rest.as_bytes()[0]) {
            (1, String::from(&rest[..1]))
        } else {
            return Err(UnsupportedPicture);
        };
        output.push_str(&text);
        rest = &rest[size..];
    }
    Ok(output)
}
