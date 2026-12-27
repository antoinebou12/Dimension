"""Tests of the simulations. They check a few laws of physics on the values that arrive in Python."""

import math
import unittest

from dimension import simulation

FRAME = 1 / 60


class Springs(unittest.TestCase):
    def test_a_weight_hangs_where_the_forces_are_equal(self):
        for method in ("symplectic", "implicit", "xpbd"):
            pair = simulation.Springs([(0, 0, 0), (0, -1, 0)], 0.5, method)
            pair.pin(0)
            pair.connect(0, 1, stiffness=100, damping=5)
            for _ in range(600):
                pair.step(FRAME)
            # The spring gets longer by m g / k.
            self.assertAlmostEqual(pair.positions()[1][1], -1 - 0.5 * 9.81 / 100, places=5)
            self.assertAlmostEqual(math.hypot(*pair.velocities()[1]), 0, places=5)

    def test_wrong_input(self):
        pair = simulation.Springs([(0, 0, 0), (0, -1, 0)], 0.5)
        with self.assertRaises(ValueError):
            pair.connect(0, 2, 100)
        with self.assertRaises(ValueError):
            pair.step(0)
        with self.assertRaises(ValueError):
            simulation.Springs([(0, 0, 0)], 1, "magic")


class Fabric(unittest.TestCase):
    def test_cloth_falls_on_the_floor(self):
        cloth = simulation.Cloth(10, 10, 0.02, floor=-0.2)
        for _ in range(60):
            cloth.step(FRAME)
        self.assertEqual(len(cloth.positions()), 100)
        self.assertEqual(len(cloth.triangles()), 2 * 9 * 9)
        self.assertTrue(all(-0.21 < y < -0.1 for _, y, _ in cloth.positions()))

    def test_no_water_gets_lost_in_a_towel(self):
        towel = simulation.WetCloth(21, 21, 0.015)
        for corner in (0, 20, 420, 440):
            towel.pin(corner)
        towel.pour((0, 0.1, 0), 0.03, 0.5, 20)
        poured = towel.free()
        for _ in range(60):
            towel.step(FRAME)
        self.assertGreater(towel.absorbed(), 0)
        self.assertAlmostEqual((towel.absorbed() + towel.free()) / poured, 1, places=3)


class Fluids(unittest.TestCase):
    def test_smoke_goes_around(self):
        smoke = simulation.Smoke(32, 32, 0.05)
        smoke.push((0.8, 0.8), 0.3, (2, 0))
        smoke.set_smoke(16, 16, 1)
        smoke.step(FRAME, rounds=200)
        self.assertGreater(smoke.velocity((0.8, 0.8))[0], 0.3)
        self.assertLess(smoke.velocity((0.8, 1.3))[0], 0)
        self.assertGreater(smoke.smoke()[16][16], 0)
        with self.assertRaises(ValueError):
            smoke.set_smoke(32, 0, 1)

    def test_a_dam_breaks(self):
        water = simulation.Water(40, 20, 0.05)
        water.fill((0.05, 0.05), (0.5, 0.8))
        before = water.positions()
        for _ in range(60):
            water.step(FRAME)
        after = water.positions()
        self.assertEqual(len(before), len(after))
        self.assertLess(max(x for x, _ in before), 0.51)
        self.assertGreater(max(x for x, _ in after), 1.5)
        self.assertTrue(all(0 < x < 2 and 0 < y < 1 for x, y in after))

    def test_two_drops_become_one(self):
        drops = simulation.Drops(48, 32)
        drops.add_drop((14, 16), 7, (0.05, 0))
        drops.add_drop((34, 16), 7, (-0.05, 0))
        before = drops.density()
        self.assertLess(before[16][24], 1)
        drops.step(300)
        after = drops.density()
        self.assertGreater(after[16][24], 1)
        self.assertAlmostEqual(sum(map(sum, after)) / sum(map(sum, before)), 1, places=3)
        with self.assertRaises(ValueError):
            drops.add_drop((16, 16), 7, (1, 0))


if __name__ == "__main__":
    unittest.main()
