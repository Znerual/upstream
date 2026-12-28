"""The fixed rule for the family of a new party (politics_families.py)."""

import pathlib
import sys

import pytest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))

from politics_families import by_words, family


@pytest.mark.parametrize(
    ("labels", "camp"),
    [
        (["democratic socialism"], "soc"),
        (["socialism", "left-wing populism"], "com"),
        (["left-wing nationalism"], "com"),
        (["civic nationalism"], None),
        (["national liberalism"], "nat"),
        (["liberal conservatism"], "chr"),
        (["green politics", "environmentalism", "social democracy"], "eco"),
        (["eco-socialism"], "com"),
        (["liberalism", "right-wing populism"], "nat"),  # a tie goes to the first of the order
        (["anti-communism", "conservatism"], "chr"),
        (["right-wing extremism", "opposition to immigration", "conservatism"], "nat"),
        (["euroscepticism"], None),
    ],
)
def test_words(labels: list[str], camp: str | None) -> None:
    assert by_words(labels) == camp


def test_the_european_party_comes_first() -> None:
    assert family(["European Green Party"], ["liberalism"])[0] == "eco"
    ecr = ["European Conservatives and Reformists Party"]
    assert family(ecr, ["national conservatism"])[0] == "nat"
    assert family(ecr, ["liberalism"])[0] == "chr"
    assert family(["European Free Alliance"], ["social democracy"])[0] == "other"
    assert family([], []) == ("other", "no statement")
