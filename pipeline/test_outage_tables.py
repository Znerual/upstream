"""Tests of outage_tables.py: state of a bus, sums between areas, and the blocks of a state's energy balance."""

import numpy as np
import pandas as pd
from outage_tables import (
    NO_UNIT,
    SECTORS,
    balance,
    block,
    state_of_points,
    tie_sums,
    year_row,
)


def test_a_bus_takes_the_state_of_its_unit_or_of_the_nearest_one():
    labels = np.array([[0, 1, NO_UNIT], [0, 2, NO_UNIT]], dtype="<u4")
    transform = [0.0, 10.0, 0.0, 20.0, 0.0, -10.0]
    # Unit 2 has no state (abroad): the bus over it goes to the nearest cell with one.
    assert state_of_points(labels, transform, [5.0, 15.0, 500.0, 15.0], [15.0, 15.0, 15.0, 1.0],
                           ["1", "2", ""])[:3] == ["1", "2", "2"]


def test_sums_between_states_and_to_neighbours():
    buses = pd.DataFrame({"country": ["AT", "AT", "AT", "DE", "DE"], "state": ["3", "4", "3", "", ""]},
                         index=["a", "b", "c", "x", "y"])
    lines = pd.DataFrame([("a", "b", 2, 100.0, "f"), ("b", "a", 1, 50.0, "f"), ("a", "c", 1, 999.0, "f"),
                          ("x", "b", 1, 30.0, "f"), ("x", "y", 1, 999.0, "f"), ("a", "b", 1, 999.0, "t"),
                          ("a", "gone", 1, 999.0, "f")], columns=["bus0", "bus1", "circuits", "s_nom", "under_construction"])
    out = tie_sums(buses, lines, "AT")
    assert out.values.tolist() == [["3", "4", 2, 3, 150.0], ["4", "DE", 1, 1, 30.0]]


def test_blocks_of_a_balance():
    rows = [["Energiebilanz – in Terajoule", "2024", "2025"], ["Umwandlungsausstoß", "1", "1"], [""],
            ["Energiebilanz – in MWh", "2024", "2025"], ["Umwandlungseinsatz", "0", "5"], ["Umwandlungsausstoß", "0", "100"],
            ["Kraftwerke", "0", "80"], ["aus Wasserkraft", "0", "30"], ["aus Wasserkraft > 10 MW", "0", "30"], ["aus Wind", "0", "20"],
            ["aus PV", "0", "."], ["aus Wasserkraft", "0", "10"], ["Verbrauch des Sektors Energie", "0", "7"],
            ["Transportverluste", "0", "3"], [], ["Sektoraler Energetischer Endverbrauch – in MWh", "2024", "2025"]]
    rows += [[label, "0", "2"] for label in SECTORS.values()] + [["Lagerstände – in MWh", "2025"]]
    assert block(rows, "Energiebilanz – in MWh")[0] == 2025
    out = balance(rows)
    assert (out["gen_hydro"], out["gen_wind"], out["gen_pv"], out["gen_thermal"]) == (40.0, 20.0, 0.0, 40.0)
    assert (out["energy_sector"], out["losses"], out["services"], out["year"]) == (7.0, 3.0, 2.0, 2025)

def test_a_year_of_the_balance():
    rows = [["Energiebilanz – in MWh", "2024", "2025"], ["Umwandlungsausstoß", "90", "1"], ["aus Erdgas", "20", "0"],
            ["aus Wasserkraft", "30", "0"], ["aus Wind", "10", "0"], ["aus PV", "5", "0"], ["aus Erdgas", "10", "0"],
            ["Verbrauch des Sektors Energie", "7", "0"], ["Transportverluste", "3", "0"], [],
            ["Sektoraler Energetischer Endverbrauch – in MWh", "2024", "2025"]]
    rows += [[label, "2", "0"] for label in SECTORS.values()] + [["Lagerstände – in MWh", "2025"]]
    out = year_row(rows, 2024)
    assert (out["year"], out["hydro"], out["wind"], out["pv"], out["fossil"], out["other"]) == (2024, 30.0, 10.0, 5.0, 30.0, 15.0)
    assert out["use"] == 2.0 * len(SECTORS) + 10.0
