"""Pure functions of market_tables.py: prices behind stocks and issues."""

import importlib.util
import pathlib

import numpy as np
import pandas as pd

SPEC = importlib.util.spec_from_file_location(
    "market_tables", pathlib.Path(__file__).resolve().parent.parent / "market_tables.py"
)
mt = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(mt)
Q = pd.period_range("2000Q1", periods=8, freq="Q")


def test_new_shares_are_no_change_of_prices():
    stock, issues = pd.Series([100.0, 150.0, 165.0], Q[:3]), pd.Series([0.0, 50.0, 0.0], Q[:3])
    assert np.allclose(mt.implicit(stock, issues), [0.0, 100 * np.log(1.1)])


def test_record_is_real_and_the_valuation_has_mean_zero():
    stock = {s: pd.Series(np.linspace(100, 200, 8), Q) for s in ("S1", "S11", "S12")}
    none = {s: pd.Series(0.0, Q) for s in stock}
    consumer = pd.Series(1.01 ** np.arange(8), Q)
    out = mt.record(stock, none, consumer, pd.Series(10.0, Q))
    assert np.isclose(out.total.sum(), 100 * np.log(2) - 700 * np.log(1.01))
    assert np.allclose(out.relative, 0.0)
    assert abs(out.valuation.mean()) < 1e-9
