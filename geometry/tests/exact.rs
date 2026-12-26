//! Tests for the exact kernel: its integers against a slow reference, its solids against identities
//! that hold for every shape, and its results against `CsgCut` and `InsideTest`.

use geometry::exact::{
    exact_boolean, side_of_line, ExactGrid, ExactSolid, Int256, Plane, Point, LARGEST,
};
use geometry::{CsgCut, CsgOp, GeometryError, InsideTest, TriMesh};
use std::cmp::Ordering;

const OPS: [CsgOp; 3] = [CsgOp::Union, CsgOp::Intersection, CsgOp::Difference];

/// Small generator of random numbers (splitmix64).
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// From 0 to 1.
    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1_u32 << 24) as f32
    }

    /// Numbers of all sizes, and often those where a carry goes wrong.
    fn wide(&mut self) -> i128 {
        let any = (u128::from(self.next()) << 64 | u128::from(self.next())) as i128;
        match self.below(6) {
            0 => [i128::MAX, i128::MIN, 0, 1, -1, i128::MAX - 1][self.below(6) as usize],
            1 => (1_i128 << self.below(127)).wrapping_sub(i128::from(self.below(3) as u32)),
            2 => -(1_i128 << self.below(127)),
            _ => any >> self.below(127),
        }
    }

    /// A point of the grid, up to its corners.
    fn spot(&mut self) -> [i32; 3] {
        [(); 3].map(|()| match self.below(3) {
            0 => LARGEST - self.below(2) as i32,
            1 => self.below(2) as i32 - LARGEST,
            _ => self.below(2 * LARGEST as u64 + 1) as i32 - LARGEST,
        })
    }

    fn plane(&mut self) -> Plane {
        loop {
            if let Some(plane) = Plane::through([self.spot(), self.spot(), self.spot()]) {
                return plane;
            }
        }
    }
}

/// A slow integer without a limit: digits to the base 2³², the lowest one first. Digits can have a
/// sign and be too large until `sign` puts them in order.
#[derive(Clone, Debug)]
struct Slow(Vec<i128>);

impl Slow {
    fn wide(value: i128) -> Self {
        Self::from_halves(value < 0, 0, value.unsigned_abs())
    }

    fn of(value: Int256) -> Self {
        let (high, low) = value.magnitude();
        Self::from_halves(value.sign() < 0, high, low)
    }

    fn from_halves(negative: bool, high: u128, low: u128) -> Self {
        let digits = [low, high]
            .into_iter()
            .flat_map(|half| (0..4).map(move |k| (half >> (32 * k)) as u32));
        let sign = if negative { -1 } else { 1 };
        Self(digits.map(|d| sign * i128::from(d)).collect())
    }

    fn plus(&self, other: &Self) -> Self {
        let digit = |s: &Self, k: usize| s.0.get(k).copied().unwrap_or(0);
        let n = self.0.len().max(other.0.len());
        Self((0..n).map(|k| digit(self, k) + digit(other, k)).collect())
    }

    fn times(&self, other: &Self) -> Self {
        let mut digits = vec![0; self.0.len() + other.0.len()];
        for (i, a) in self.0.iter().enumerate() {
            for (j, b) in other.0.iter().enumerate() {
                digits[i + j] += a * b;
            }
        }
        // Carry, so that the next product has small digits again.
        let mut carry = 0;
        for digit in &mut digits {
            let sum = *digit + carry;
            carry = sum >> 32;
            *digit = sum - (carry << 32);
        }
        digits.push(carry);
        Self(digits)
    }

    fn minus(&self, other: &Self) -> Self {
        self.plus(&Self(other.0.iter().map(|d| -d).collect()))
    }

    fn sign(&self) -> i32 {
        let (mut carry, mut any) = (0, false);
        for digit in &self.0 {
            let sum = digit + carry;
            carry = sum >> 32;
            any |= sum != carry << 32;
        }
        match carry.signum() {
            0 => i32::from(any),
            sign => sign as i32,
        }
    }

    fn equals(&self, other: &Self) -> bool {
        self.minus(other).sign() == 0
    }
}

#[test]
fn integers_match_a_slow_reference() {
    let mut random = Random(1);
    for _ in 0..20_000 {
        let [a, b, c, d] = [(); 4].map(|()| random.wide());
        let (ab, cd) = (Int256::product(a, b), Int256::product(c, d));
        let (slow_ab, slow_cd) = (
            Slow::wide(a).times(&Slow::wide(b)),
            Slow::wide(c).times(&Slow::wide(d)),
        );
        assert!(Slow::of(ab).equals(&slow_ab), "{a} * {b}");
        assert_eq!(ab.sign(), slow_ab.sign());
        let order = slow_ab.minus(&slow_cd).sign();
        assert_eq!(ab.cmp(&cd) as i32, order, "{a} * {b} against {c} * {d}");
        // A product has at most 254 bits, so sums of two fit. Only MIN * MIN has one more.
        if [a, b, c, d].iter().all(|v| *v != i128::MIN) {
            assert!(Slow::of(ab + cd).equals(&slow_ab.plus(&slow_cd)));
            assert!(Slow::of(ab - cd).equals(&slow_ab.minus(&slow_cd)));
        }
        // Three factors, small enough together.
        let (a, b, c) = (a >> 64, b >> 44, c >> 46);
        let abc = Int256::product(a, b).times(c);
        let slow = Slow::wide(a).times(&Slow::wide(b)).times(&Slow::wide(c));
        assert!(Slow::of(abc).equals(&slow), "{a} * {b} * {c}");

        let near = abc.to_f64();
        let back = near.abs().log2().ceil();
        assert!(abc.sign() == 0 || (f64::from(abc.bits()) - back).abs() <= 1.0);
        assert!(near.signum() as i32 * i32::from(abc.sign() != 0) == abc.sign());
    }
}

#[test]
fn rounding_an_integer_changes_it_by_less_than_the_limit() {
    let mut random = Random(2);
    for _ in 0..20_000 {
        let value = Int256::product(random.wide(), random.wide());
        let near = value.to_f64();
        // 53 bits times a power of two, so the rounded number can go back into an integer.
        let exponent = (value.bits() as i32 - 53).max(0);
        let whole = (near / f64::from(exponent).exp2()) as i128;
        let mut back = Int256::from(whole);
        for _ in 0..exponent {
            back = back + back;
        }
        let (error, limit) = ((back - value).magnitude(), value.magnitude());
        // The error times 2⁵² is not larger than the number.
        let times = |half: (u128, u128)| Slow::from_halves(false, half.0, half.1);
        let scaled = times(error).times(&Slow::wide(1 << 52));
        assert!(times(limit).minus(&scaled).sign() >= 0, "{value:?}");
    }
}

#[test]
fn fractions_compare_like_products() {
    let mut random = Random(3);
    for _ in 0..20_000 {
        let mut fraction = || {
            let bottom = Int256::product(random.wide() | 1, random.wide() | 1);
            let bottom = if bottom.sign() < 0 { -bottom } else { bottom };
            [Int256::product(random.wide(), random.wide()), bottom]
        };
        let ([a, b], [c, d]) = (fraction(), fraction());
        let slow = |v| Slow::of(v);
        let order = slow(a)
            .times(&slow(d))
            .minus(&slow(c).times(&slow(b)))
            .sign();
        assert_eq!(Int256::compare_fractions([a, b], [c, d]) as i32, order);
        assert_eq!(Int256::compare_fractions([a, b], [a, b]), Ordering::Equal);
    }
}

#[test]
fn sides_are_right_up_to_the_corners_of_the_grid() {
    let mut random = Random(4);
    let mut bits = [0; 3];
    let mut zeros = 0;
    for round in 0..20_000 {
        let planes = [random.plane(), random.plane(), random.plane()];
        let Some(point) = Point::crossing([&planes[0], &planes[1], &planes[2]]) else {
            continue;
        };
        // Sometimes a plane through the point, where only the exact sum can give zero.
        let test = if round % 4 == 0 {
            planes[round % 3]
        } else {
            random.plane()
        };
        let [x, y, z, w] = point.numbers().map(Slow::of);
        let [a, b, c] = test.normal().map(|v| Slow::wide(i128::from(v)));
        let offset = test.exact_sum(&Point::on_grid([0; 3]));
        let slow = a
            .times(&x)
            .plus(&b.times(&y))
            .plus(&c.times(&z))
            .plus(&Slow::of(offset).times(&w));
        assert!(Slow::of(test.exact_sum(&point)).equals(&slow));
        assert_eq!(test.side(&point), slow.sign());
        zeros += usize::from(slow.sign() == 0);
        let [x, y, z, w] = point.numbers().map(Int256::bits);
        let sum = test.exact_sum(&point).bits();
        for (most, new) in bits.iter_mut().zip([w, x.max(y).max(z), sum]) {
            *most = new.max(*most);
        }
    }
    assert!(zeros > 4_000, "{zeros}");
    // The limits of the table at `Plane`, without the two bits for planes that are subtracted.
    let limits = [165, 193, 249];
    assert!(
        bits.iter().zip(limits).all(|(most, limit)| *most <= limit),
        "{bits:?}"
    );
    // They are not far too careful either.
    assert!(
        bits.iter()
            .zip(limits)
            .all(|(most, limit)| *most + 6 > limit),
        "{bits:?}"
    );
}

#[test]
fn the_side_of_a_line_is_right_where_f64_is_not() {
    // From a to b it is n steps to the right and n - 1 up. A point t steps back from b in both
    // directions is on the right side, and the exact value is just -t.
    let (a, b) = ([i32::MIN; 2], [i32::MAX, i32::MAX - 1]);
    let mut wrong = 0;
    for t in 0..3000 {
        let p = [b[0] - t, b[1] - t];
        assert_eq!(side_of_line(a, b, p), -t.signum());
        assert_eq!(side_of_line(b, a, p), t.signum());
        let [ax, ay, bx, by, px, py] = [a[0], a[1], b[0], b[1], p[0], p[1]].map(f64::from);
        let rounded = (bx - ax) * (py - ay) - (by - ay) * (px - ax);
        wrong += usize::from(t > 0 && rounded >= 0.0);
    }
    assert!(wrong > 100, "{wrong}");
}

/// Numbers modulo the prime 2⁶¹ - 1. A fraction has a value there too, so sums of fractions can be
/// compared without rounding and without long numbers. Two different sums almost never agree.
const PRIME: u128 = (1 << 61) - 1;

fn modulo(value: Int256) -> u128 {
    let (high, low) = value.magnitude();
    let rest =
        ((high % PRIME) * ((1 << 64) % PRIME) % PRIME * ((1 << 64) % PRIME) + low % PRIME) % PRIME;
    if value.sign() < 0 {
        (PRIME - rest) % PRIME
    } else {
        rest
    }
}

fn inverse(value: u128) -> u128 {
    let (mut result, mut power, mut exponent) = (1, value, PRIME - 2);
    while exponent > 0 {
        if exponent % 2 == 1 {
            result = result * power % PRIME;
        }
        power = power * power % PRIME;
        exponent /= 2;
    }
    result
}

/// Six times the volume, modulo the prime.
fn volume_mod(solid: &ExactSolid) -> u128 {
    let mut sum = 0;
    for face in solid.faces() {
        let corners: Vec<[u128; 3]> = face
            .iter()
            .map(|point| {
                let [x, y, z, w] = point.numbers().map(modulo);
                let one = inverse(w);
                [x, y, z].map(|v| v * one % PRIME)
            })
            .collect();
        for k in 1..corners.len() - 1 {
            let [a, b, c] = [corners[0], corners[k], corners[k + 1]];
            for (i, first) in a.into_iter().enumerate() {
                let (j, k) = ((i + 1) % 3, (i + 2) % 3);
                let plus = b[j] * c[k] % PRIME;
                let minus = b[k] * c[j] % PRIME;
                sum = (sum + first * ((plus + PRIME - minus) % PRIME)) % PRIME;
            }
        }
    }
    sum
}

/// Checks everything that must hold for two solids, whatever they look like.
fn check_all(name: &str, a: &ExactSolid, b: &ExactSolid) {
    let [union, both, rest] = OPS.map(|op| a.combine(b, op).unwrap());
    let other_rest = b.combine(a, CsgOp::Difference).unwrap();
    for solid in [&union, &both, &rest, &other_rest] {
        assert_eq!(solid.open_edges(), 0, "{name}");
        let mesh = solid.to_mesh();
        assert_eq!(mesh.open_edges(), 0, "{name}");
        let (exact, rounded) = (solid.volume(), f64::from(mesh.volume()));
        assert!(
            (exact - rounded).abs() < 1e-4 * (1.0 + exact),
            "{name}: {exact} {rounded}"
        );
    }
    let [va, vb, vu, vi, vr, vo] = [a, b, &union, &both, &rest, &other_rest].map(volume_mod);
    assert_eq!((vu + vi) % PRIME, (va + vb) % PRIME, "{name}");
    assert_eq!((vr + vi) % PRIME, va, "{name}");
    assert_eq!((vo + vi) % PRIME, vb, "{name}");
    // Glued together again, the pieces give the same solids.
    let glued = rest.combine(&both, CsgOp::Union).unwrap();
    assert_same(name, &glued, a);
    let all = glued.combine(&other_rest, CsgOp::Union).unwrap();
    assert_same(name, &all, &union);
}

/// The same solid, whatever its faces look like: neither one goes beyond the other.
fn assert_same(name: &str, a: &ExactSolid, b: &ExactSolid) {
    assert_eq!(volume_mod(a), volume_mod(b), "{name}");
    assert!(
        a.combine(b, CsgOp::Difference).unwrap().is_empty(),
        "{name}"
    );
    assert!(
        b.combine(a, CsgOp::Difference).unwrap().is_empty(),
        "{name}"
    );
}

fn turned(mesh: &TriMesh, angle: f32, move_by: [f32; 3]) -> TriMesh {
    let ((s, c), (t, d)) = (angle.sin_cos(), (0.7 * angle).sin_cos());
    mesh.map_positions(|[x, y, z]| {
        let [x, y] = [c * x - s * y, s * x + c * y];
        let [y, z] = [d * y - t * z, t * y + d * z];
        [x + move_by[0], y + move_by[1], z + move_by[2]]
    })
}

fn grid() -> ExactGrid {
    ExactGrid::new([0.0; 3], 4.0).unwrap()
}

fn solid(mesh: &TriMesh) -> ExactSolid {
    ExactSolid::new(mesh, &grid()).unwrap()
}

#[test]
fn random_solids_keep_every_identity() {
    let mut random = Random(5);
    for round in 0..40 {
        let [a, b] = [0, 1].map(|_| {
            let mesh = match random.below(4) {
                0 => TriMesh::cuboid([0.6, 0.9, 0.7]),
                1 => TriMesh::icosphere(0.8, 1 + random.below(2) as u32),
                2 => TriMesh::torus(0.7, 0.3, 14, 9),
                _ => TriMesh::cuboid([1.2, 0.05, 1.2]),
            };
            let place = [(); 3].map(|()| 0.8 * random.unit() - 0.4);
            solid(&turned(&mesh, 6.0 * random.unit(), place))
        });
        check_all(&format!("round {round}"), &a, &b);
    }
}

#[test]
fn faces_in_the_same_plane_need_no_trick() {
    // Boxes with corners on a small lattice share planes, edges and corners all the time.
    let mut random = Random(6);
    for round in 0..60 {
        let [a, b] = [0, 1].map(|_| {
            let half = [(); 3].map(|()| 0.25 * (1 + random.below(4)) as f32);
            let place = [(); 3].map(|()| 0.25 * random.below(5) as f32 - 0.5);
            let mesh = TriMesh::cuboid(half);
            (
                half,
                place,
                mesh.map_positions(|p| [0, 1, 2].map(|k| p[k] + place[k])),
            )
        });
        let inside: f32 = (0..3)
            .map(|k| {
                let low = (a.1[k] - a.0[k]).max(b.1[k] - b.0[k]);
                let high = (a.1[k] + a.0[k]).min(b.1[k] + b.0[k]);
                (high - low).max(0.0)
            })
            .product();
        let (a, b) = (solid(&a.2), solid(&b.2));
        let both = a.combine(&b, CsgOp::Intersection).unwrap();
        // These volumes have few binary digits, so not even `f64` rounds.
        assert_eq!(both.volume(), f64::from(inside), "round {round}");
        assert_eq!(both.is_empty(), inside == 0.0, "round {round}");
        check_all(&format!("round {round}"), &a, &b);
    }
}

#[test]
fn special_positions_work() {
    let cube = TriMesh::cuboid([0.5; 3]);
    let moved = |by: [f32; 3]| solid(&turned(&cube, 0.0, by));
    let a = moved([0.0; 3]);
    let ball = solid(&TriMesh::icosphere(1.0, 2));
    for (name, b, faces_of_union) in [
        ("the same", moved([0.0; 3]), Some(12)),
        ("a common face", moved([1.0, 0.0, 0.0]), Some(20)),
        ("a common edge", moved([1.0, 1.0, 0.0]), Some(24)),
        ("a common corner", moved([1.0; 3]), Some(24)),
        (
            "one step of the grid apart",
            moved([1.0 + 1e-7, 0.0, 0.0]),
            Some(24),
        ),
        ("a ball around it", ball, None),
        (
            "a corner in a face",
            solid(&turned(&cube, 0.8, [0.0, 0.0, 1.1])),
            None,
        ),
    ] {
        if let Some(count) = faces_of_union {
            let union = a.combine(&b, CsgOp::Union).unwrap();
            assert_eq!(union.face_count(), count, "{name}");
        }
        check_all(name, &a, &b);
        check_all(name, &b, &a);
    }
    // The outermost corners of the grid, where the numbers are largest.
    let all = ExactGrid::new([0.0; 3], 1.0).unwrap();
    let at_limit = |mesh: &TriMesh| ExactSolid::new(mesh, &all).unwrap();
    let whole = at_limit(&TriMesh::cuboid([1.0; 3]));
    let wedge = TriMesh {
        positions: vec![
            [-1.0; 3],
            [1.0, -0.999_999_9, 1.0],
            [1.0, 1.0, -1.0],
            [-0.999_999_9, 1.0, 1.0],
        ],
        indices: vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
        normals: None,
    };
    check_all("limit", &whole, &at_limit(&wedge));
    check_all(
        "limit",
        &at_limit(&wedge),
        &at_limit(
            &turned(&wedge, std::f32::consts::PI, [0.0; 3])
                .map_positions(|p| p.map(|v| v.clamp(-1.0, 1.0))),
        ),
    );
}

#[test]
fn planes_that_are_almost_the_same_work() {
    let cube = TriMesh::cuboid([1.0; 3]);
    for angle in [1e-3, 1e-5, 1e-6, 1e-7, 3e-8] {
        let tool = turned(&cube, angle, [0.0; 3]);
        check_all(&format!("angle {angle}"), &solid(&cube), &solid(&tool));
        let tool = turned(&cube, angle, [0.5, 1.9999999, 0.0]);
        check_all(
            &format!("angle {angle}, touching"),
            &solid(&cube),
            &solid(&tool),
        );
    }
}

#[test]
fn a_chain_of_cuts_stays_closed_and_its_numbers_do_not_grow() {
    let mut rest = solid(&TriMesh::cuboid([1.0; 3]));
    let tool = TriMesh::cuboid([0.55; 3]);
    let mut last = rest.volume();
    let mut most_bits = Vec::new();
    for step in 0..24 {
        let angle = 0.13 * step as f32;
        let place = [angle.cos(), angle.sin(), 1.0 - 0.05 * step as f32];
        rest = rest
            .combine(&solid(&turned(&tool, angle, place)), CsgOp::Difference)
            .unwrap();
        assert_eq!(rest.open_edges(), 0, "step {step}");
        assert_eq!(rest.to_mesh().open_edges(), 0, "step {step}");
        let volume = rest.volume();
        assert!(
            volume < last && volume > 0.0,
            "step {step}: {volume} after {last}"
        );
        last = volume;
        let bits = rest
            .faces()
            .flatten()
            .flat_map(|point| point.numbers().map(Int256::bits))
            .max();
        most_bits.push(bits.unwrap());
    }
    assert!(most_bits.iter().all(|bits| *bits <= 193), "{most_bits:?}");
}

#[test]
fn a_chain_of_cuts_and_glueing_gives_the_same_solid() {
    let ball = solid(&TriMesh::icosphere(1.0, 2));
    let mut current = ball.clone();
    for step in 0..12 {
        let angle = 0.4 * step as f32;
        let tool = turned(&TriMesh::icosphere(1.0, 1), angle, [0.3, 0.2, 0.1]);
        let tool = solid(&tool);
        let rest = current.combine(&tool, CsgOp::Difference).unwrap();
        let piece = current.combine(&tool, CsgOp::Intersection).unwrap();
        current = rest.combine(&piece, CsgOp::Union).unwrap();
        assert_eq!(volume_mod(&current), volume_mod(&ball), "step {step}");
    }
    assert_same("after the chain", &current, &ball);
}

#[test]
fn results_agree_with_the_other_boolean_operations_and_the_inside_test() {
    let mut random = Random(7);
    let a = TriMesh::icosphere(1.0, 3);
    for step in 0..6 {
        let place = [0.7 * random.unit(), 0.7 * random.unit(), 0.5];
        let b = turned(&TriMesh::torus(0.8, 0.35, 32, 16), step as f32, place);
        let cut = CsgCut::new(&a, &b).unwrap();
        let (in_a, in_b) = (InsideTest::new(&a), InsideTest::new(&b));
        for op in OPS {
            let exact = exact_boolean(&a, &b, op).unwrap();
            let rounded = cut.result(op);
            assert!(exact.is_closed() && rounded.is_closed());
            let (v, w) = (exact.volume(), rounded.volume());
            assert!((v - w).abs() < 2e-4, "{op:?}: {v} {w}");
            let in_result = InsideTest::new(&exact);
            for _ in 0..200 {
                let p = [(); 3].map(|()| 3.0 * random.unit() - 1.5);
                let expected = match op {
                    CsgOp::Union => in_a.contains(p) || in_b.contains(p),
                    CsgOp::Intersection => in_a.contains(p) && in_b.contains(p),
                    CsgOp::Difference => in_a.contains(p) && !in_b.contains(p),
                };
                assert_eq!(in_result.contains(p), expected, "{op:?} at {p:?}");
            }
        }
    }
}

#[test]
fn loose_parts_and_hollow_solids_work() {
    let ball = |radius| TriMesh::icosphere(radius, 2);
    // A shell: the inner surface is turned around.
    let shell = solid(&ball(1.0))
        .combine(&solid(&ball(0.6)), CsgOp::Difference)
        .unwrap();
    assert_eq!(shell.face_count(), 2 * 320);
    let shell_again = solid(&shell.to_mesh());
    let bar = solid(&TriMesh::cuboid([0.2, 0.2, 2.0]));
    check_all("bar through a shell", &shell_again, &bar);
    // The bar only sticks out at two ends, and one piece is in the hollow.
    let pieces = bar.combine(&shell, CsgOp::Difference).unwrap().to_mesh();
    assert_eq!(geometry::loose_parts(&pieces).len(), 3);
}

#[test]
fn a_mesh_that_is_inside_out_is_turned() {
    let mut mesh = TriMesh::cuboid([0.5; 3]);
    mesh.indices.iter_mut().for_each(|t| t.swap(0, 1));
    assert_eq!(solid(&mesh).volume(), 1.0);
}

#[test]
fn unusable_input_gives_an_error() {
    let cube = TriMesh::cuboid([1.0; 3]);
    let is_parameter = |e| matches!(e, GeometryError::InvalidParameter(_));
    for radius in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert!(is_parameter(ExactGrid::new([0.0; 3], radius).unwrap_err()));
    }
    assert!(is_parameter(
        ExactGrid::new([f32::NAN, 0.0, 0.0], 1.0).unwrap_err()
    ));
    assert!(ExactGrid::new([1e30, 0.0, 0.0], 1e-30).is_ok());
    let empty = TriMesh::default();
    assert!(matches!(
        ExactGrid::around(&[&empty]),
        Err(GeometryError::EmptyInput)
    ));
    assert!(matches!(
        ExactSolid::new(&empty, &grid()),
        Err(GeometryError::EmptyInput)
    ));

    let mut open = cube.clone();
    open.indices.pop();
    assert!(matches!(
        ExactSolid::new(&open, &grid()),
        Err(GeometryError::NonManifold(_))
    ));
    let mut wrong = cube.clone();
    wrong.indices[3][1] = 99;
    assert!(matches!(
        ExactSolid::new(&wrong, &grid()),
        Err(GeometryError::InvalidTopology(_))
    ));
    let far = cube.map_positions(|p| p.map(|v| v + 9.0));
    assert!(is_parameter(ExactSolid::new(&far, &grid()).unwrap_err()));
    let broken = cube.map_positions(|_| [f32::NAN; 3]);
    assert!(is_parameter(ExactSolid::new(&broken, &grid()).unwrap_err()));

    let other = ExactGrid::new([0.0; 3], 3.0).unwrap();
    let (a, b) = (solid(&cube), ExactSolid::new(&cube, &other).unwrap());
    // Radius 3 and 4 give the same step, radius 9 does not.
    assert!(a.combine(&b, CsgOp::Union).is_ok());
    let other = ExactGrid::new([0.0; 3], 9.0).unwrap();
    let b = ExactSolid::new(&cube, &other).unwrap();
    assert!(is_parameter(a.combine(&b, CsgOp::Union).unwrap_err()));

    // Three points on a line have no plane, and neither have points outside of the grid.
    assert!(Plane::through([[0; 3], [1; 3], [2; 3]]).is_none());
    assert!(Plane::through([[0; 3], [LARGEST + 1, 0, 0], [0, 1, 0]]).is_none());
    assert!(Plane::through([[0; 3], [i32::MIN, 0, 0], [0, 1, 0]]).is_none());
}

#[test]
fn a_solid_without_volume_disappears() {
    // Flat after the rounding to the grid: the front and the back are in the same place.
    let flat = TriMesh::cuboid([1.0, 1e-9, 1.0]);
    let flat = solid(&flat);
    let cube = solid(&TriMesh::cuboid([0.5; 3]));
    let rest = cube.combine(&flat, CsgOp::Difference).unwrap();
    assert_eq!(rest.volume(), 1.0);
    assert_eq!(rest.to_mesh().open_edges(), 0);
}

#[test]
fn a_mesh_that_crosses_itself_does_not_panic() {
    let ball = TriMesh::icosphere(1.0, 1);
    let mut twice = ball.clone();
    let count = ball.positions.len() as u32;
    let shifted = turned(&ball, 0.3, [0.5, 0.2, 0.0]);
    twice.positions.extend(shifted.positions);
    twice
        .indices
        .extend(shifted.indices.iter().map(|t| t.map(|v| v + count)));
    let (a, b) = (solid(&twice), solid(&TriMesh::cuboid([0.4, 0.4, 2.0])));
    for op in OPS {
        for (x, y) in [(&a, &b), (&b, &a)] {
            let mesh = x.combine(y, op).unwrap().to_mesh();
            assert!(mesh.positions.iter().flatten().all(|v| v.is_finite()));
        }
    }
}
