"""Analytic origin checks. The modified kernel constants are synthetic."""
import pytest
import stkcraft_time as t


def test_scientific_results_do_not_follow_custom_deltet():
    table = t.LeapSecondTable()
    custom = table.with_constants(33.0, *table.constants[1:])
    origin = t.Epoch(43167, 816000000)
    assert t.compat.tai_to_tt(origin, custom) == 0
    assert t.compat.tt_to_tai(0, custom) == origin
    for scale in ("tt", "tcg", "tcb", "tdb", "tdb_iau"):
        forward = getattr(t.compat, "tai_to_" + scale)
        inverse = getattr(t.compat, scale + "_to_tai")
        value = forward(origin, table)
        assert forward(origin, custom) == value
        assert inverse(value, custom) == inverse(value, table)
    assert t.TimeContext(custom).to_et(origin) != t.TimeContext(table).to_et(origin)


def test_historical_model_coverage():
    table = t.LeapSecondTable().with_source(t.LeapSecondSource.Sofa)
    assert t.sofa_delta_at(41317.0) is None
    assert table.delta_at_f64(2439887, 0.9999999999999999) == pytest.approx(6.285682, abs=1e-14)


def test_gps_near_origin_and_eop_validation():
    assert t.compat.tai_to_gps(t.Epoch(-630719981, 1)) == 1e-9
    assert t.compat.gps_to_tai(-1e-9) == t.Epoch(-630719982, 999999999)
    for data in [[t.EopSample(51544.5, 0.1)],
                 [t.EopSample(51544, 0.1), t.EopSample(51544, 0.2)]]:
        with pytest.raises(t.TimeError):
            t.EopTable(data)
