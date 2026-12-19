use stkcraft_time::UtcDateTime;

pub(super) fn parse_utc(value: &str) -> Option<UtcDateTime> {
    let (date, time) = value.split_once('T')?;

    let mut date_parts = date.split('-');
    let year = date_parts.next()?.parse().ok()?;
    let month = date_parts.next()?.parse().ok()?;
    let day = date_parts.next()?.parse().ok()?;

    let mut time_parts = time.split(':');
    let hour = time_parts.next()?.parse().ok()?;
    let minute = time_parts.next()?.parse().ok()?;
    let second = time_parts.next()?.parse().ok()?;

    if date_parts.next().is_some() || time_parts.next().is_some() {
        return None;
    }
    Some(UtcDateTime::new(year, month, day, hour, minute, second))
}

#[test]
fn consumes_the_entire_utc_input() {
    assert!(parse_utc("2016-12-31T23:59:60.5").is_some());
    assert!(parse_utc("2016-12-31-1T23:59:60").is_none());
    assert!(parse_utc("2016-12-31T23:59:59:01").is_none());
}
