"""Tests of supply_transfers.py: the units of a town."""

from supply_transfers import town_units


def row(unit: int, zone: str, persons: float, country: str = "") -> dict:
    return {"unit": str(unit), "zone": zone, "country": country, "persons": str(persons)}


def test_a_town_takes_the_units_where_most_residents_are_its_own():
    table = [row(1, "90101", 100.0), row(2, "92201", 77.0), row(2, "30802", 23.0), row(3, "92301", 20.0), row(3, "30740", 80.0),
             row(4, "30740", 50.0)]
    assert town_units(table, ["9"], 0.5) == [1, 2]
    assert town_units(table, ["9"], 0.1) == [1, 2, 3]


def test_a_foreign_zone_with_the_same_prefix_does_not_count():
    assert town_units([row(1, "91000", 100.0, "DEU"), row(2, "90101", 1.0)], ["9"], 0.5) == [2]
