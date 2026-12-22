"""Tests of loads_surplus_eurostat.py: years with nitrogen but no phosphorus."""

from loads_surplus_eurostat import fill_leading_p


def test_leading_years_without_p_take_the_first_value():
    rows = [("1985", 49.4, None, 3510.7), ("1986", 45.3, None, 3480.8), ("2000", 51.1, 6.7, 3380.7)]
    assert [r[2] for r in fill_leading_p(rows)] == [6.7, 6.7, 6.7]
    assert [r[1] for r in fill_leading_p(rows)] == [49.4, 45.3, 51.1]


def test_later_gaps_are_dropped_and_no_p_gives_no_rows():
    rows = [("2000", 51.1, 6.7, 1.0), ("2001", 45.1, None, 1.0), ("2002", 35.6, 3.8, 1.0)]
    assert [r[0] for r in fill_leading_p(rows)] == ["2000", "2002"]
    assert fill_leading_p([("1985", 49.4, None, 1.0)]) == []
