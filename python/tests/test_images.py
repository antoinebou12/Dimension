"""Tests of `dimension.images` and `dimension.rendering`."""

import unittest

from dimension import images, rendering


class Images(unittest.TestCase):
    def test_jpeg_gets_smaller_with_less_quality(self):
        photo = images.lighthouse(64, 48)
        self.assertEqual(len(photo), 64 * 48 * 3)
        good, bad = (images.encode_jpeg(photo, 64, 48, quality) for quality in (90, 10))
        self.assertIsInstance(good, bytes)
        self.assertEqual((good[:2], good[-2:]), (b"\xff\xd8", b"\xff\xd9"))
        self.assertLess(len(bad), len(good))
        with self.assertRaisesRegex(ValueError, "quality"):
            images.encode_jpeg(photo, 64, 48, 0)
        with self.assertRaisesRegex(ValueError, "expected 9216 bytes"):
            images.encode_jpeg(photo[1:], 64, 48)

    def test_filters(self):
        dot = [[0.0] * 9 for _ in range(9)]
        dot[4][4] = 100.0
        smooth = images.blur(dot, 1.0)
        self.assertAlmostEqual(sum(map(sum, smooth)), 100, delta=0.1)
        self.assertGreater(smooth[4][4], smooth[4][3])
        self.assertEqual(images.median(dot), [[0.0] * 9 for _ in range(9)])
        with self.assertRaises(ValueError):
            images.blur([])

    def test_an_edge_is_one_pixel_wide(self):
        halves = [[0.0] * 4 + [255.0] * 4 for _ in range(8)]
        edges = images.find_edges(halves)
        self.assertEqual([sum(row) for row in edges], [1] * 8)


class Rendering(unittest.TestCase):
    def test_a_lamp_lights_the_room(self):
        photo = rendering.trace_room(16, 16, paths=4)
        self.assertEqual(len(photo), 16 * 16 * 3)
        self.assertGreater(max(photo), 200)
        self.assertEqual(photo, rendering.trace_room(16, 16, paths=4))

    def test_pixels_of_shapes(self):
        line = rendering.draw_line((0, 0), (5, 2))
        self.assertEqual(line, [(0, 0), (1, 0), (2, 1), (3, 1), (4, 2), (5, 2)])
        # Two halves of a square share no pixel and leave no hole.
        a = rendering.fill_triangle([(0, 0), (4, 0), (0, 4)], 4, 4)
        b = rendering.fill_triangle([(4, 0), (4, 4), (0, 4)], 4, 4)
        self.assertEqual(sorted(a + b), [(x, y) for x in range(4) for y in range(4)])

    def test_the_nearest_blob_covers_the_others(self):
        def blob(z, color):
            return (0, 0, z), (0.3, 0.3, 0.3), (1, 0, 0, 0), color, 1.0

        # The camera is at z = 5. The red blob is closer to it, but comes first in the list.
        blobs = [blob(1, (1, 0, 0)), blob(-1, (0, 0, 1))]
        photo = rendering.draw_blobs(blobs, 65, 65, yaw=0, pitch=0)
        self.assertEqual(len(photo), 65 * 65 * 3)
        middle = 3 * (32 * 65 + 32)
        red, _, blue = photo[middle : middle + 3]
        self.assertGreater(red, 240)
        self.assertLess(blue, 15)
        self.assertEqual(photo[:3], bytes([255, 255, 255]))
        self.assertGreater(len(rendering.island()), 5000)
        with self.assertRaises(ValueError):
            rendering.draw_blobs([blob(float("nan"), (1, 0, 0))], 8, 8)

    def test_glass_reflects_four_percent(self):
        self.assertAlmostEqual(rendering.fresnel(1.0, 1 / 1.5), 0.04)


if __name__ == "__main__":
    unittest.main()
