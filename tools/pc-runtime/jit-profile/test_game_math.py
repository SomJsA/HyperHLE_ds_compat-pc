import unittest
from analyze_game_math import classify, summarize


class GameMathTests(unittest.TestCase):
    def setUp(self):
        self.text = ([16, 32, 48], 64, {16: "__ZNK8btShape7Support", 48: "__ZN6btAabb3run"})
        self.report = dict(pid=7, samples=20, missing_contexts=0, map_limited=False,
                           categories={"jit": 11}, arm_block_histogram={
                               "0x00000008": 1, "0x00000011": 2, "0x00000020": 3,
                               "0x0000003E": 1, "0x00000040": 1})

    def test_bounds_and_unnamed_function_do_not_inherit_names(self):
        result = summarize(self.report, self.text)
        self.assertEqual((result["total"], result["jit"], result["arm"]), (20, 11, 8))
        self.assertEqual(result["bullet"], 3)
        self.assertEqual(result["per_group"], {
            "unnamed_or_outside": 5, "bullet.support": 2, "bullet.aabb": 1})

    def test_reject_truncated_or_inconsistent_data(self):
        for updates in (dict(map_limited=True), dict(categories={"jit": 5}),
                        dict(arm_block_histogram={"0xFFFF": 1})):
            with self.assertRaises(ValueError):
                summarize(dict(self.report, **updates), self.text)

    def test_families_are_exclusive(self):
        self.assertEqual(classify("__ZN23btVoronoiSimplexSolver7Support"), "bullet.simplex")
        self.assertEqual(classify("__ZN35btSequentialImpulseConstraintSolver"), "bullet.constraints")
        self.assertEqual(classify("__ZNK2ab7Support"), "other_symbols")
        self.assertEqual(classify("__ZN23OptimizedSkinningEngine"), "skinning")


if __name__ == "__main__":
    unittest.main()
