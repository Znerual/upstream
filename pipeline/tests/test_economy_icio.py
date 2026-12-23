"""Reading of the OECD inter-country table."""

import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))

import economy_icio

TABLE = """V1,AUT_A01,A7_O_A01,AUT_HFCE,A7_O_HFCE,A7_O_DPABR,OUT
AUT_A01,1,2,3,4,5,15
A7_O_A01,1,1,1,1,1,5
TLS,0,0,0,0,0,0
VA,1,1,0,0,0,2
OUT,15,5,0,0,0,20
"""


def test_exports_leave_out_the_home_market():
    exports, output = economy_icio.read_year(TABLE.splitlines(), "AUT")
    assert exports == {("A7_O", "A01"): 11.0}
    assert output == {("AUT", "A01"): 15.0, ("A7_O", "A01"): 5.0}


def test_codes_with_underscores_on_either_side():
    assert economy_icio.split_code("AUT_C17_18") == ("AUT", "C17_18")
    assert economy_icio.split_code("A7_X_J62_63") == ("A7_X", "J62_63")
