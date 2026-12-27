"""The functions of mathlib, called from Python."""

import math
import unittest
from array import array

import dimension
from dimension import learning, linear, numerical


class Input(unittest.TestCase):
    def test_lists_tuples_and_arrays_give_the_same(self):
        expected = [1.0, 2.0]
        for right in ([4, 7], (4.0, 7.0), array("d", [4, 7]), array("i", [4, 7])):
            x = linear.solve([[2, 1], [1, 3]], right)
            for got, want in zip(x, expected, strict=True):
                self.assertAlmostEqual(got, want)

    def test_wrong_input_raises(self):
        with self.assertRaisesRegex(ValueError, "square"):
            linear.solve([[1, 2]], [1])
        with self.assertRaisesRegex(ValueError, "same length"):
            linear.determinant([[1, 2], [3]])
        with self.assertRaises(ValueError):
            linear.solve([[1, 2], [2, 4]], [1, 1])
        with self.assertRaises(TypeError):
            linear.solve([["a"]], [1])

    def test_modules_can_be_imported_by_name(self):
        self.assertIs(dimension.linear, linear)
        self.assertIn("LU decomposition", linear.solve.__doc__)


class Linear(unittest.TestCase):
    A = [[4.0, 1.0, 2.0], [1.0, 3.0, 0.0], [2.0, 0.0, 5.0]]

    def close(self, a, b):
        self.assertEqual(len(a), len(b))
        for left, right in zip(a, b, strict=True):
            for x, y in zip(left, right, strict=True):
                self.assertAlmostEqual(x, y, places=9)

    def test_decompositions_multiply_back(self):
        q, r = linear.qr(self.A)
        self.close(linear.multiply(q, r), self.A)
        low = linear.cholesky(self.A)
        self.close(linear.multiply(low, list(zip(*low, strict=True))), self.A)
        for a in (self.A, self.A[:2], [row[:2] for row in self.A]):
            u, values, v = linear.svd(a)
            self.assertEqual(values, sorted(values, reverse=True))
            scaled = [[x * s for x, s in zip(row, values, strict=True)] for row in u]
            self.close(linear.multiply(scaled, list(zip(*v, strict=True))), a)

    def test_determinant(self):
        self.assertAlmostEqual(linear.determinant(self.A), 43.0)
        self.assertEqual(linear.determinant([[1, 2], [2, 4]]), 0.0)

    def test_line_through_points(self):
        slope, start = linear.least_squares([[0, 1], [1, 1], [2, 1]], [1, 3, 5])
        self.assertAlmostEqual(slope, 2.0)
        self.assertAlmostEqual(start, 1.0)

    def test_conjugate_gradient(self):
        b = [1.0, -2.0, 0.5]
        x, steps = linear.conjugate_gradient(self.A, b)
        self.close([x], [linear.solve(self.A, b)])
        self.assertLessEqual(steps, 4)
        self.assertEqual(linear.conjugate_gradient(self.A, [0, 0, 0]), ([0, 0, 0], 0))
        with self.assertRaisesRegex(ValueError, "symmetric"):
            linear.conjugate_gradient([[1, 2], [0, 1]], [1, 1])
        with self.assertRaises(ValueError):
            linear.conjugate_gradient([[1, 0], [0, -1]], [1, 2])

    def test_lasso(self):
        # Without a connection between the columns, each number moves towards 0 by the price.
        self.close([linear.lasso([[1, 0], [0, 1]], [3, -0.5], 1)], [[2, 0]])
        a = [[1, 2], [3, 4], [5, 7]]
        self.close([linear.lasso(a, [1, 2, 4], 0)], [linear.least_squares(a, [1, 2, 4])])
        with self.assertRaises(ValueError):
            linear.lasso(a, [1, 2, 4], -1)

    def test_solve_bounded(self):
        b = [1.0, -2.0, 0.5]
        free = [math.inf] * 3
        x = linear.solve_bounded(self.A, b, [-math.inf] * 3, free)
        self.close([x], [linear.solve(self.A, b)])
        x = linear.solve_bounded(self.A, b, [0] * 3, free)
        self.assertEqual(x[1], 0)
        self.assertGreaterEqual(min(x), 0)
        with self.assertRaises(ValueError):
            linear.solve_bounded(self.A, b, [1] * 3, [0] * 3)

    def test_linear_program(self):
        # The largest 3x + 5y with x ≤ 4, 2y ≤ 12, 3x + 2y ≤ 18, and one spare variable per limit.
        a = [[1, 0, 1, 0, 0], [0, 2, 0, 1, 0], [3, 2, 0, 0, 1]]
        x, cost = linear.linear_program([-3, -5, 0, 0, 0], a, [4, 12, 18])
        self.assertAlmostEqual(cost, -36.0)
        self.assertAlmostEqual(x[0], 2.0)
        self.assertAlmostEqual(x[1], 6.0)


class Numerical(unittest.TestCase):
    def test_functions_from_python(self):
        self.assertAlmostEqual(numerical.root(lambda x: x * x - 2, 0, 2), math.sqrt(2))
        self.assertAlmostEqual(numerical.integrate(math.sin, 0, math.pi), 2.0)
        self.assertAlmostEqual(numerical.derivative(math.exp, 1.0), math.e, places=6)

    def test_the_first_exception_comes_back(self):
        calls = []

        def broken(x):
            calls.append(x)
            raise KeyError("mine")

        with self.assertRaisesRegex(KeyError, "mine"):
            numerical.integrate(broken, 0, 1)
        self.assertEqual(len(calls), 1)
        with self.assertRaises(ValueError):
            numerical.root(lambda x: 1.0, 0, 1)


class Learning(unittest.TestCase):
    POINTS = [[0, 0], [5, 5], [0, 1], [5, 6], [1, 0], [6, 5], [50, 50]]

    def test_groups(self):
        labels, centers = learning.kmeans(self.POINTS[:-1], 2)
        self.assertEqual(labels, [0, 1, 0, 1, 0, 1])
        self.assertAlmostEqual(centers[0][0], 1 / 3)
        self.assertEqual(learning.dbscan(self.POINTS, 1.5, 3), [0, 1, 0, 1, 0, 1, None])

    def test_soft_groups(self):
        weights, means, shapes, shares = learning.gaussian_mixture(self.POINTS[:-1], 2)
        self.assertAlmostEqual(sum(weights), 1)
        self.assertAlmostEqual(min(means)[0], 1 / 3, places=3)
        self.assertEqual((len(shapes), len(shapes[0]), len(shapes[0][0])), (2, 2, 2))
        self.assertAlmostEqual(sum(shares[0]), 1)
        with self.assertRaises(ValueError):
            learning.gaussian_mixture(self.POINTS, 8)

    def test_main_direction(self):
        mean, directions, variance = learning.pca([[0, 0], [1, 2], [2, 4]])
        self.assertAlmostEqual(mean[1], 2.0)
        self.assertAlmostEqual(abs(directions[0][1] / directions[0][0]), 2.0)
        self.assertGreater(variance[0], 100 * abs(variance[1]))


if __name__ == "__main__":
    unittest.main()
