import numpy as np
from ecology_pressure_fit import classes, confusion, fit, kappa, tune, worst_simulated
from scipy.special import expit, logit


def test_fit_recovers_the_weights_and_keeps_them_from_falling_below_zero():
    rng = np.random.default_rng(1)
    x = rng.random((6000, 3))
    cut, weight = np.array([0.0, 1.0, 2.5, 4.0]), np.array([3.0, 1.5, 0.0])
    # The third pressure has the wrong sign in the data.
    index = x @ weight - 0.8 * x[:, 2]
    y = (expit(cut[None, :] - index[:, None]) < rng.random((6000, 1))).sum(1)
    found_cut, found = fit(x, y, np.ones(6000))
    assert np.abs(found[:2] - weight[:2]).max() < 0.3
    assert found[2] == 0.0
    assert (np.diff(found_cut) > 0).all()


def test_kappa_and_limits():
    y = np.repeat(np.arange(5), 20)
    w = np.ones(100)
    assert kappa(confusion(y, y, w)) == 1.0
    assert abs(kappa(confusion(y, np.full(100, 2), w))) < 1e-12
    # The simulated elements bound the class from below; of several indices the worse one counts.
    below = np.full((1, 1, 4), 0.9)
    assert classes(below, np.full((1, 4), 0.5), np.array([2]))[0] == 2
    two = np.array([[[0.9, 0.9, 0.9, 0.9], [0.1, 0.2, 0.3, 0.9]]])
    assert classes(two, np.full((2, 4), 0.5), np.array([0]))[0] == 3
    cut = np.array([[-1.0, 0.0, 1.0, 2.0]])
    below = expit(cut[None] - np.linspace(-3, 4, 100)[:, None, None])
    limits = tune(below, y, w, np.zeros(100, dtype=int), cut)
    assert (np.diff(cut - logit(limits)) >= 0).all()
    assert kappa(confusion(y, classes(below, limits, np.zeros(100, dtype=int)), w)) > 0.9


def test_only_the_simulated_elements_bound_the_class():
    assert worst_simulated("simulated nutrients=2;simulated flow regime=3;continuity=5") == 3
    assert worst_simulated("continuity=5") == 1
