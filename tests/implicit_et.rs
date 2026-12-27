use stkcraft_time::{
    convert::utc_to_tai, Calendar, Epoch, ImplicitEtError, ImplicitEtModel, LeapSecondTable,
    UtcDateTime,
};

#[test]
fn implicit_et_matches_independent_time_and_rate_vectors() {
    let table = LeapSecondTable::builtin().unwrap();
    let model = ImplicitEtModel::from_lsk(&table).unwrap();
    let j2000 = Epoch::from_parts(43_167, 816_000_000);
    let at_origin = model.evaluate(j2000).unwrap();
    // Independent evaluation of time.req equations (1)-(3) with M evaluated at ET.
    assert!((at_origin.et_seconds + 0.00007273677621567873).abs() < 1e-14);
    assert!((at_origin.d_et_d_tai - 1.000_000_000_335_087_7).abs() < 1e-15);
    for epoch in [
        j2000,
        Epoch::from_parts(32, 0),
        Epoch::from_parts(0, -1),
        Epoch::from_parts(0, 1),
    ] {
        let result = model.evaluate(epoch).unwrap();
        assert_eq!(model.epoch_from_et(result.et_seconds).unwrap(), epoch);
    }
    let midnight = model.evaluate(Epoch::from_parts(32, 0)).unwrap();
    assert!((midnight.et_seconds + 43135.816087188054).abs() < 1e-10);
    // https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/IDL/icy/cspice_unitim.html
    let utc = UtcDateTime::new(2003, 12, 19, 16, 48, 0.0);
    let epoch = utc_to_tai(&utc, Calendar::Gregorian, &table).unwrap();
    assert!((model.evaluate(epoch).unwrap().et_seconds - 125_124_544.183_560_61).abs() < 1e-6);
}

#[test]
fn implicit_rate_and_checked_limits() {
    let j2000 = Epoch::from_parts(43_167, 816_000_000);
    let model = ImplicitEtModel::new(32.184, 0.25, 0.2, 0.0, 1.0).unwrap();
    let result = model.evaluate(j2000).unwrap();
    assert_eq!(result.et_seconds, 0.0);
    assert_eq!(result.d_et_d_tai, 1.0 / 0.7);
    for bad in [f64::NAN, f64::INFINITY, f64::MAX, -1.1e13] {
        assert_eq!(model.epoch_from_et(bad), Err(ImplicitEtError::OutOfRange));
    }
    for (offset, k, eb, m0, m1) in [
        (31.0, 0.0, 0.0, 0.0, 0.0),
        (32.184, 1.01, 0.0, 0.0, 0.0),
        (32.184, 0.1, 1.0, 0.0, 0.0),
        (32.184, 0.1, 0.0, f64::NAN, 0.0),
        (32.184, 1.0, 0.0, 0.0, -0.5),
    ] {
        assert_eq!(
            ImplicitEtModel::new(offset, k, eb, m0, m1),
            Err(ImplicitEtError::InvalidCoefficients)
        );
    }
    let overflow = ImplicitEtModel::new(32.184, 0.0, 0.0, 0.0, f64::MAX).unwrap();
    assert_eq!(
        overflow.evaluate(Epoch::from_parts(0, 0)),
        Err(ImplicitEtError::OutOfRange)
    );
    assert_eq!(
        overflow.epoch_from_et(2.0),
        Err(ImplicitEtError::OutOfRange)
    );
}

#[test]
fn reject_a_binary64_cycle_even_for_a_real_contraction() {
    // A decreasing correction can alternate between adjacent floats.
    // At 2^-70, sin rounds to its argument. Directly check the two-cycle.
    let m0 = 8.470329472543003e-22;
    let a = 5.684784880901344e-22_f64;
    let b = f64::from_bits(a.to_bits() + 1);
    assert_eq!((m0 - 0.49 * a).sin(), b);
    assert_eq!((m0 - 0.49 * b).sin(), a);
    let model = ImplicitEtModel::new(32.184, 1.0, 0.0, m0, -0.49).unwrap();
    assert_eq!(
        model.evaluate(Epoch::from_parts(43_167, 816_000_000)),
        Err(ImplicitEtError::NonConvergent)
    );
}
