use stkcraft_time::{
    calendar::J2000_JDN, convert, format, Calendar, EopSample, EopTable, Epoch, LeapEntry,
    LeapSecondTable, TimeError,
};

#[test]
fn unrepresentable_table_anchors_are_rejected() {
    for jdn in [i64::MIN, i64::MAX, i64::MAX / 86400 + J2000_JDN] {
        let table = LeapSecondTable::new(vec![LeapEntry {
            jdn,
            delta_at: i32::MAX,
        }]);
        assert!(matches!(table, Err(TimeError::LskParse)));
    }
}

#[test]
fn inverse_conversions_never_wrap_the_year_or_epoch() {
    let lsk = LeapSecondTable::builtin().unwrap();
    for cal in [Calendar::Gregorian, Calendar::Julian, Calendar::Mixed] {
        assert_eq!(
            convert::tai_to_utc(Epoch::from_parts(i64::MAX, 0), cal, &lsk),
            Err(TimeError::Overflow)
        );
        for et in [f64::MAX, f64::INFINITY, f64::NAN] {
            assert_eq!(convert::et_to_utc(et, cal, &lsk), Err(TimeError::Overflow));
        }
    }
    let negative = LeapSecondTable::new(vec![LeapEntry {
        jdn: J2000_JDN,
        delta_at: -1,
    }])
    .unwrap();
    assert_eq!(
        convert::tai_to_utc(
            Epoch::from_parts(i64::MAX, 0),
            Calendar::Gregorian,
            &negative
        ),
        Err(TimeError::Overflow)
    );
    assert_eq!(format::etcal(1e21, 6), "INVALID ET");
}

#[test]
fn ut1_extremes_are_errors_in_both_directions() {
    let sample = |mjd, ut1_minus_utc| EopSample {
        mjd,
        ut1_minus_utc,
        observed: true,
    };
    let lsk = LeapSecondTable::builtin().unwrap();
    let epoch = Epoch::from_parts(43232, 0);
    let table = EopTable::new(vec![sample(51544., 0.), sample(51545., 0.)]).unwrap();
    assert_eq!(
        convert::ut1_to_tai(1e100, &lsk, &table),
        Err(TimeError::Ut1OutOfRange)
    );
    for (table, expected) in [
        (
            EopTable::new(vec![sample(51544., 0.), sample(1e28, 0.)]).unwrap(),
            TimeError::Ut1OutOfRange,
        ),
        (
            EopTable::new(vec![sample(51544., f64::MAX), sample(51545., -f64::MAX)]).unwrap(),
            TimeError::Overflow,
        ),
    ] {
        assert_eq!(convert::tai_to_ut1(epoch, &lsk, &table), Err(expected));
        assert_eq!(
            convert::ut1_to_tai(43200., &lsk, &table),
            Err(TimeError::Ut1OutOfRange)
        );
    }
}

#[test]
fn checked_calendar_inverses_preserve_valid_year_limits() {
    use stkcraft_time::calendar::{checked_jdn_to_calendar, gregorian_to_jdn};
    for year in [i32::MIN, 0, 2000, i32::MAX] {
        let jdn = gregorian_to_jdn(year, 1, 1);
        assert_eq!(
            checked_jdn_to_calendar(jdn, Calendar::Gregorian),
            Ok((year, 1, 1))
        );
        assert_eq!(
            format::checked_jd_to_calendar(jdn as f64),
            Ok((year, 1, 1, 12, 0, 0.))
        );
    }
    for jdn in [i64::MIN, i64::MAX] {
        assert!(checked_jdn_to_calendar(jdn, Calendar::Gregorian).is_err());
        assert!(format::checked_jd_to_calendar(jdn as f64).is_err());
    }
    assert!(format::checked_jd_to_calendar(f64::NAN).is_err());
}
