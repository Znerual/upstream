"""Tests of the thread budget of the calibration steps (build_region.thread_plan, docs/modules/calibration.md).

Run: uv run --project pipeline python -I pipeline/tests/test_thread_plan.py
"""

import importlib.util
import pathlib
import unittest

SPEC = importlib.util.spec_from_file_location(
    "build_region", pathlib.Path(__file__).resolve().parent.parent / "build_region.py")
build_region = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(build_region)


class ThreadPlan(unittest.TestCase):
    def test_default_is_one_sequential_run(self):
        plan = build_region.thread_plan(1, 1)
        self.assertEqual((plan.concurrent, plan.threads, plan.batch), (1, [1], 1))

    def test_budget_is_dealt_out_and_never_exceeded(self):
        for budget in range(1, 17):
            for runs in range(1, 7):
                plan = build_region.thread_plan(budget, runs)
                self.assertEqual(len(plan.threads), runs)
                busy = sorted(plan.threads, reverse=True)[:plan.concurrent]
                self.assertLessEqual(sum(busy), max(budget, 1), (budget, runs))
                self.assertLessEqual(max(plan.threads) - min(plan.threads), 1)

    def test_seeds_share_the_budget_with_one_batch(self):
        plan = build_region.thread_plan(8, 3)
        self.assertEqual(plan.concurrent, 3)
        self.assertEqual(sorted(plan.threads), [2, 3, 3])
        self.assertEqual(plan.batch, 3)

    def test_fewer_threads_than_runs_queue_the_runs(self):
        plan = build_region.thread_plan(2, 3)
        self.assertEqual((plan.concurrent, plan.threads, plan.batch), (2, [1, 1, 1], 1))

    def test_explicit_batch_wins(self):
        self.assertEqual(build_region.thread_plan(8, 1, batch=4).batch, 4)

    def test_run_parallel_keeps_the_order(self):
        calls = []
        original = build_region.run
        build_region.run = lambda *c, **k: calls.append(c) or f"out {c[0]}"
        try:
            self.assertEqual(build_region.run_parallel([["a"], ["b"], ["c"]], 2), ["out a", "out b", "out c"])
        finally:
            build_region.run = original
        self.assertEqual(sorted(calls), [("a",), ("b",), ("c",)])


if __name__ == "__main__":
    unittest.main()
