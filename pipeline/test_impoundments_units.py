import geopandas as gpd
import pytest
from impoundments_units import published_volumes
from shapely.geometry import LineString

REACHES = gpd.GeoDataFrame(
    geometry=[LineString([(4500000, 2700000), (4507000, 2700000)]), LineString([(4500000, 2710000), (4501000, 2710000)])],
    crs=3035)


def table(tmp_path, x, y):
    site = gpd.GeoSeries(gpd.points_from_xy([x], [y]), crs=3035).to_crs(4326).iloc[0]
    path = tmp_path / "volumes.csv"
    path.write_text(f"# source\nname,lon,lat,volume_m3\nDam,{site.x},{site.y},5000000\n")
    return path


def test_a_published_volume_goes_to_the_nearest_reach(tmp_path):
    assert published_volumes(table(tmp_path, 4500050, 2700200), REACHES) == {0: 5e6}
    assert published_volumes(None, REACHES) == {}


def test_a_dam_far_from_every_reach_is_an_error(tmp_path):
    with pytest.raises(SystemExit):
        published_volumes(table(tmp_path, 4500000, 2705000), REACHES)
