"""Tests of energy_prices.py on small copies of the three layouts."""

from energy_prices import exchange_rate, neighbour_price, pink_sheet, prices


def test_prices_in_euro_per_mwh_of_lower_heating_value():
    rows = [("title", None, None, None), (None, "Crude oil, Brent", "Coal, South African", "Natural gas, Europe"),
            (None, "($/bbl)", "($/mt)", "($/mmbtu)"), (2015, 52.4, 56.7, 6.82), (2016, 44.0, "…", 4.56), (None,) * 4]
    fuels = pink_sheet(rows)
    assert fuels["hard_coal"] == {2015: 56.7}
    rate = exchange_rate({"dimension": {"time": {"category": {"index": {"2014": 0, "2015": 1}}}}, "value": {"1": 1.1095}})
    assert rate == {2015: 1.1095}
    months = [{"ISO3 Code": "DEU", "Date": f"2015-{m:02}-01", "Price (EUR/MWhe)": str(m)} for m in range(1, 13)]
    months.append({"ISO3 Code": "DEU", "Date": "2016-01-01", "Price (EUR/MWhe)": "9"})
    foreign = neighbour_price(months, "DEU")
    assert foreign == {2015: 6.5}
    ((year, gas, coal, oil, electricity, _),) = prices(fuels, rate, foreign, before=2020)
    assert (year, electricity) == (2015, 6.5)
    # 6.82 USD/mmbtu = 6.15 EUR/mmbtu = 20.97 EUR/MWh of higher heating value.
    assert abs(gas - 23.30) < 0.02
    assert abs(coal - 7.32) < 0.01
    assert abs(oil - 29.56) < 0.05
    assert prices(fuels, rate, foreign, before=2015) == []
