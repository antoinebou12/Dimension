"""Tests of the modules that call the crate `algorithms`.

The algorithms have their own tests in Rust. These check that values arrive on both sides, and that
wrong input raises a ValueError.
"""

import hashlib
import math
import random
import unittest
import zlib

from dimension import more_statistic, circuits, fields, mechanics, meshes, networks, sound, structures


class MoreStatistic(unittest.TestCase):
    def test_statistics(self):
        low, high = more_statistic.mean_interval([4.9, 5.1, 5.0, 5.2, 4.8])
        self.assertAlmostEqual((low + high) / 2, 5.0)
        t, _, p = more_statistic.t_test([1, 2, 3, 4], [11, 12, 13, 14])
        self.assertLess(t, 0)
        self.assertLess(p, 0.001)
        slope, intercept, r_squared = more_statistic.fit_line([0, 1, 2], [1, 3, 5])
        self.assertAlmostEqual(slope, 2)
        self.assertAlmostEqual(intercept, 1)
        self.assertAlmostEqual(r_squared, 1)
        self.assertAlmostEqual(more_statistic.normal_cdf(more_statistic.normal_quantile(0.3)), 0.3)
        with self.assertRaises(ValueError):
            more_statistic.mean_interval([1.0])
        with self.assertRaises(ValueError):
            more_statistic.fit_line([1, 2], [1])

    def test_chains(self):
        shares = more_statistic.long_run_shares([[0.9, 0.1], [0.5, 0.5]])
        self.assertAlmostEqual(shares[0], 5 / 6)
        with self.assertRaisesRegex(ValueError, "row 0"):
            more_statistic.long_run_shares([[0.9, 0.9], [0.5, 0.5]])
        text = more_statistic.imitate_text("banana ", 20, order=1)
        self.assertEqual(len(text), 20)
        self.assertNotIn("nn", text)

    def test_chains_that_end(self):
        # A player with 1 or 2 coins bets one coin each time, until all or none of the 3 are left.
        chain = [[1, 0, 0, 0], [0.5, 0, 0.5, 0], [0, 0.5, 0, 0.5], [0, 0, 0, 1]]
        steps, ends, reaches = more_statistic.way_to_end(chain)
        self.assertEqual(ends, [0, 3])
        for coins, (step, reach) in enumerate(zip(steps, reaches, strict=True)):
            self.assertAlmostEqual(step, coins * (3 - coins))
            self.assertAlmostEqual(reach[1], coins / 3)
        with self.assertRaises(ValueError):
            more_statistic.way_to_end([[0, 1], [1, 0]])

    def test_hidden_states(self):
        # The second state always shows the second sign.
        model = ([1, 0], [[0.9, 0.1], [0.1, 0.9]], [[0.9, 0.1], [0, 1]])
        story, belief = more_statistic.hidden_states(*model, [0, 0, 1, 1, 1, 1, 1, 0])
        self.assertEqual(story, [0, 0, 1, 1, 1, 1, 1, 0])
        self.assertEqual([len(row) for row in belief], [2] * 8)
        self.assertGreater(belief[4][1], 0.9)
        self.assertAlmostEqual(belief[7][0], 1)
        with self.assertRaisesRegex(ValueError, "column"):
            more_statistic.hidden_states(*model, [2])

    def test_memory(self):
        coin = random.Random(3)
        self.assertGreater(more_statistic.memory_test([coin.randrange(2) for _ in range(2000)])[2], 0.01)
        self.assertLess(more_statistic.memory_test([i % 2 for i in range(2000)])[2], 1e-6)
        self.assertEqual(more_statistic.memory_test([])[2], 1)

    def test_pagerank(self):
        ranks = more_statistic.pagerank(3, [(0, 2), (1, 2), (2, 0)])
        self.assertAlmostEqual(sum(ranks), 1)
        self.assertEqual(max(ranks), ranks[2])
        with self.assertRaises(ValueError):
            more_statistic.pagerank(2, [(0, 5)])


class Mechanics(unittest.TestCase):
    def test_truss(self):
        # Two bars like a roof with 10 kN on top, and one bar below that holds them together.
        joints = [(0, 0), (2, 0), (1, 1)]
        bars = [(0, 2), (1, 2), (0, 1)]
        left, right, below = mechanics.truss_forces(joints, bars, [(0, 0), (0, 0), (0, -10)], 0, 1)
        self.assertAlmostEqual(left, -5 * math.sqrt(2))
        self.assertAlmostEqual(right, left)
        self.assertAlmostEqual(below, 5)
        with self.assertRaises(ValueError):
            mechanics.truss_forces(joints, bars[:2], [(0, 0)] * 3, 0, 1)

    def test_differential_equation(self):
        path = mechanics.solve_ode(lambda t, y: [y[1], -y[0]], [1, 0], 0, math.pi)
        t, (x, v) = path[-1]
        self.assertAlmostEqual(t, math.pi)
        self.assertAlmostEqual(x, -1, places=6)
        self.assertAlmostEqual(v, 0, places=6)

    def test_exceptions_of_the_function_come_through(self):
        with self.assertRaises(ZeroDivisionError):
            mechanics.solve_ode(lambda t, y: [1 / 0], [1], 0, 1)
        with self.assertRaisesRegex(ValueError, "one number per entry"):
            mechanics.solve_ode(lambda t, y: [1, 2], [1], 0, 1)


    def test_the_longest_stable_step_of_a_spring(self):
        # Leapfrog is stable up to 2 / ω, and explicit Euler never.
        rates = [(0, 10), (0, -10)]
        self.assertAlmostEqual(mechanics.largest_step("leapfrog", rates), 0.2)
        self.assertEqual(mechanics.largest_step("euler", rates), 0)
        with self.assertRaises(ValueError):
            mechanics.largest_step("magic", rates)

    def test_friction_holds_or_slows_down(self):
        still = mechanics.slide((0, 0), (2, 0), 10, 0.01, (0.3, 0.3))
        self.assertEqual(still, [0, 0])
        vx, vy = mechanics.slide((1, 0), (0, 0), 10, 0.01, (0.3, 0.3))
        self.assertAlmostEqual(vx, 1 - 0.3 * 10 * 0.01)
        self.assertEqual(vy, 0)
        # Less friction along the grain: the motion turns towards it.
        vx, vy = mechanics.slide((1, 1), (0, 0), 10, 0.01, (0.1, 0.5))
        self.assertGreater(vx, vy)
        with self.assertRaises(ValueError):
            mechanics.slide((1, 0), (0, 0), 10, 0.01, (-0.3, 0.3))

    def test_glue_pulls_up_to_a_limit(self):
        forces = mechanics.glue_force([0, 0.05, 0.1, 0.2, 0.3, 1], strength=8, peak=0.1, reach=0.3)
        for force, expected in zip(forces, [0, 4, 8, 4, 0, 0]):
            self.assertAlmostEqual(force, expected)
        with self.assertRaises(ValueError):
            mechanics.glue_force([0], strength=8, peak=0.3, reach=0.1)

    def test_wear_follows_the_law_and_loses_nothing(self):
        soft, hard = (200, 1e-3, 0.5), (800, 1e-3, 0.5)
        pair = mechanics.Rubbing([[0.0] * 4] * 4, (12, 6), 1.0, 10.0, soft, hard)
        for _ in range(50):
            pair.slide_to(8, 1)
            pair.slide_to(0, 1)
        block, plate = pair.lost()
        self.assertAlmostEqual(block, mechanics.archard(1e-3, 10, pair.way(), 200))
        self.assertAlmostEqual(block, 4 * plate)
        self.assertAlmostEqual(block + plate, sum(pair.stuck()) + pair.debris())
        self.assertEqual((len(pair.plate_film()), len(pair.plate_film()[0])), (6, 12))
        with self.assertRaises(ValueError):
            mechanics.Rubbing([[0.0]], (0, 1), 1.0, 10.0, soft, hard)


class Fields(unittest.TestCase):
    def test_electricity(self):
        charges = [((0, 0, 0), 1e-9)]
        self.assertAlmostEqual(fields.electric_field(charges, (1, 0, 0))[0], 8.98755, places=4)
        self.assertAlmostEqual(fields.electric_potential(charges, (0, 2, 0)), 4.49378, places=4)

    def test_magnetism(self):
        # A very long wire: mu0 I / (2 pi r).
        wire = ([(0, 0, -1000), (0, 0, 1000)], 1.0)
        field = fields.magnetic_field([wire], (0.01, 0, 0))
        self.assertAlmostEqual(field[1] / 2e-5, 1, places=5)
        coil = fields.coil(radius=0.05, length=1.0, turns=200)
        middle = fields.magnetic_field([(coil, 1.0)], (0, 0, 0))
        self.assertAlmostEqual(abs(middle[0]) / (4e-7 * math.pi * 200), 1, delta=0.02)

    def test_magnets(self):
        moment = (1, 0, 0)
        near = fields.dipole_force(moment, moment, (0.1, 0, 0))[0]
        far = fields.dipole_force(moment, moment, (0.2, 0, 0))[0]
        self.assertLess(near, 0)
        self.assertAlmostEqual(near / far, 16)
        self.assertAlmostEqual(fields.dipole_field(moment, (0.1, 0, 0))[0], 2e-4)

    def test_heat_stays_in_the_plate(self):
        plate = [[0.0] * 5 for _ in range(4)]
        plate[1][2] = 100.0
        result = fields.spread_heat(plate, rate=2.0)
        self.assertAlmostEqual(sum(map(sum, result)), 100, places=2)
        self.assertLess(result[1][2], 50)

    def test_poisson(self):
        source = [[1.0] * 5 for _ in range(5)]
        u = fields.solve_poisson(source)
        self.assertEqual(u[0], [0.0] * 5)
        self.assertAlmostEqual(4 * u[2][2] - u[1][2] - u[3][2] - u[2][1] - u[2][3], 1)


class Meshes(unittest.TestCase):
    CORNERS = [(x, y, z) for x in (0, 1) for y in (0, 1) for z in (0, 1)]
    # Two triangles for each side of a cube, counterclockwise from outside.
    SIDES = [(0, 1, 3), (0, 3, 2), (4, 6, 7), (4, 7, 5), (0, 4, 5), (0, 5, 1)]
    SIDES += [(2, 3, 7), (2, 7, 6), (0, 2, 6), (0, 6, 4), (1, 5, 7), (1, 7, 3)]

    def test_boolean_operations(self):
        self.assertAlmostEqual(meshes.volume(self.CORNERS, self.SIDES), 1)
        half = [(x + 0.5, y, z) for x, y, z in self.CORNERS]
        first, second = (self.CORNERS, self.SIDES), (half, self.SIDES)
        for operation, volume in [("union", 1.5), ("intersection", 0.5), ("difference", 0.5)]:
            result = meshes.combine(first, second, operation)
            self.assertAlmostEqual(meshes.volume(*result), volume, places=6)
        with self.assertRaises(ValueError):
            meshes.combine(first, second, "both")
        with self.assertRaises(ValueError):
            meshes.combine((self.CORNERS, self.SIDES[1:]), second, "union")

    def test_ways_over_a_surface(self):
        # Between opposite corners of a cube, the shortest way crosses two sides: the square root of 5.
        length, points = meshes.path(self.CORNERS, self.SIDES, 0, 7)
        self.assertAlmostEqual(length, math.sqrt(5), places=5)
        self.assertEqual(points[0], [0, 0, 0])
        distances = meshes.distances(self.CORNERS, self.SIDES, [0])
        self.assertAlmostEqual(distances[0], 0)
        self.assertEqual(max(distances), distances[7])
        with self.assertRaises(ValueError):
            meshes.distances(self.CORNERS, self.SIDES, [99])


class Sound(unittest.TestCase):
    def test_filters(self):
        loud = lambda tone: max(map(abs, tone[2000:]))
        tone = sound.sine(6000, 4000)
        self.assertAlmostEqual(loud(tone), 1, places=2)
        self.assertLess(loud(sound.low_pass(tone, 600)), 0.02)
        self.assertGreater(loud(sound.high_pass(tone, 600)), 0.98)
        self.assertGreater(loud(sound.band_pass(tone, 6000)), 0.98)
        self.assertEqual(sound.alias(47000), 1000)
        with self.assertRaises(ValueError):
            sound.low_pass(tone, 30000)


class Circuits(unittest.TestCase):
    def test_capacitor_charges(self):
        parts = [("V", 1, 0, 5.0), ("R", 1, 2, 1000.0), ("C", 2, 0, 1e-6)]
        path = circuits.simulate(parts, duration=1e-3, steps=1000)
        self.assertAlmostEqual(path[-1][2], 5 * (1 - math.exp(-1)), places=3)
        self.assertAlmostEqual(circuits.settle(parts)[2], 5, places=6)
        with self.assertRaisesRegex(ValueError, "unknown kind"):
            circuits.settle([("X", 1, 0, 1.0)])


class Networks(unittest.TestCase):
    def test_checksums(self):
        data = bytes(range(200))
        self.assertEqual(networks.crc32(data), zlib.crc32(data))
        # The header of the example on the page of Wikipedia about this checksum.
        header = bytes.fromhex("450000730000400040110000c0a80001c0a800c7")
        self.assertEqual(networks.internet_checksum(header), 0xB861)

    def test_parse_packet(self):
        ip = bytearray.fromhex("45000021000100004011" + "0000" + "0a000001" + "0a000002")
        ip[10:12] = networks.internet_checksum(bytes(ip)).to_bytes(2, "big")
        udp = bytes.fromhex("1388" + "0035" + "000d" + "0000") + b"hello"
        frame = bytes(12) + b"\x08\x00" + bytes(ip) + udp
        protocol, source, destination, data = networks.parse_packet(frame)
        self.assertEqual((protocol, data), ("UDP", b"hello"))
        self.assertEqual((source, destination), (("10.0.0.1", 5000), ("10.0.0.2", 53)))
        with self.assertRaises(ValueError):
            networks.parse_packet(frame[:20])

    def test_the_longest_prefix_wins(self):
        table = networks.RoutingTable()
        table.add("10.0.0.0/8", 1)
        table.add("10.1.0.0/16", 2)
        self.assertEqual([table.lookup(a) for a in ("10.1.2.3", "10.2.0.1", "8.8.8.8")], [2, 1, None])
        self.assertTrue(table.remove("10.1.0.0/16"))
        self.assertEqual((table.lookup("10.1.2.3"), len(table)), (1, 1))
        with self.assertRaises(ValueError):
            table.add("10.0.0.0/33", 1)

    def test_hashes(self):
        for length in (0, 55, 56, 64, 1000):
            data = random.Random(length).randbytes(length)
            self.assertEqual(networks.sha256(data), hashlib.sha256(data).digest())
        self.assertIsNone(networks.merkle_root([]))
        one = networks.sha256(b"one")
        self.assertEqual(networks.merkle_root([one]), one)

    def test_the_first_block_of_bitcoin(self):
        header = bytes.fromhex(
            "01000000" + "00" * 32
            + "3ba3edfd7a7b12b27ac72c3e67768f617fc81bc3888a51323a9fb8aa4b1e5e4a"
            + "29ab5f49" + "ffff001d" + "1dac2b7c"
        )
        name = "000000000019d6689c085ae165831e934ff763ae46a2a6c172b3f1b60a8ce26f"
        self.assertEqual(networks.block_hash(header), name)
        nonce = int.from_bytes(header[76:], "little")
        start = header[:76] + (nonce - 100).to_bytes(4, "little")
        self.assertEqual(networks.mine(start, 200), nonce)
        self.assertIsNone(networks.mine(start, 50))


class Structures(unittest.TestCase):
    def test_compression(self):
        text = b"the cat and the dog and the bird and the fish " * 20
        for name in ("run_length", "huffman", "lz77"):
            encode = getattr(structures, f"{name}_encode")
            decode = getattr(structures, f"{name}_decode")
            for data in (text, b"", b"a", bytes(range(256))):
                self.assertEqual(decode(encode(data)), data, name)
        self.assertLess(len(structures.lz77_encode(text)), len(structures.huffman_encode(text)))
        self.assertEqual(structures.entropy(b"abababab"), 1)
        with self.assertRaises(ValueError):
            structures.huffman_decode(b"nonsense")

    def test_search_and_sort(self):
        self.assertEqual(structures.find(b"where is the word", b"word"), 13)
        self.assertIsNone(structures.find(b"where is the word", b"cat"))
        items = random.Random(1).choices(range(2**32), k=1000)
        self.assertEqual(structures.radix_sort(items), sorted(items))
        self.assertEqual(structures.fnv1a(b"a"), 0xAF63DC4C8601EC8C)

    def test_bloom_filter(self):
        seen = structures.BloomFilter(1000)
        for i in range(1000):
            seen.add(b"%d" % i)
        self.assertTrue(all(b"%d" % i in seen for i in range(1000)))
        wrong = sum(b"%d" % i in seen for i in range(1000, 11000))
        self.assertLess(wrong, 300)

    def test_index_of_a_database(self):
        index = structures.BPlusTree(page_size=128)
        for key in range(1000, 0, -1):
            index[key] = key * 7
        self.assertEqual((len(index), index.get(12), index.get(5000)), (1000, 84, None))
        self.assertEqual(index.range(3, 5), [(3, 21), (4, 28), (5, 35)])
        self.assertEqual(index.remove(4), 28)
        self.assertEqual(index.range(3, 5), [(3, 21), (5, 35)])
        self.assertGreater(index.height, 1)


if __name__ == "__main__":
    unittest.main()
