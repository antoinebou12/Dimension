use algorithms::learning::recommender::*;

const ALL: [Method; 3] = [Method::People, Method::Things, Method::Tags];

/// Two people who like the first two things, two who like the last two, and one empty cell each.
#[rustfmt::skip]
fn table() -> Ratings {
    let stars = [
        5.0, 0.0, 1.0, 2.0,
        5.0, 4.0, 1.0, 0.0,
        1.0, 2.0, 5.0, 4.0,
        0.0, 1.0, 4.0, 5.0,
    ];
    let tags = vec![1.0, 0.0,  1.0, 0.0,  0.0, 1.0,  0.0, 1.0];
    Ratings::new(4, stars.map(|s| (s > 0.0).then_some(s)).to_vec(), tags).unwrap()
}

/// By hand: the averages are 8/3 and 10/3, and the common things are 0 and 2.
#[test]
fn the_similarity_of_people_follows_the_formula() {
    let a = [5.0 - 8.0 / 3.0, 1.0 - 8.0 / 3.0];
    let b = [5.0 - 10.0 / 3.0, 1.0 - 10.0 / 3.0];
    let cosine = (a[0] * b[0] + a[1] * b[1]) / (f64::hypot(a[0], a[1]) * f64::hypot(b[0], b[1]));
    assert!((table().alike_people(0, 1) - cosine * 2.0 / 4.0).abs() < 1e-12);
    assert!(table().alike_people(0, 2) < 0.0, "opposite tastes");
}

/// The numbers are from a second program that was written from the formulas alone.
#[test]
fn hiding_each_rating_once_gives_the_error_of_a_second_program() {
    let ratings = table();
    let near = |error: f64, expected: f64| assert!((error - expected).abs() < 1e-12, "{error}");
    near(ratings.error_of_average(), 82.0 / 39.0);
    near(ratings.error(Method::People, 10), 59.0 / 39.0);
    near(ratings.error(Method::Things, 10), 41.0 / 26.0);
    near(ratings.error(Method::Tags, 10), 41.0 / 26.0);
}

#[test]
fn only_the_tags_know_a_thing_that_nobody_has_rated() {
    let mut ratings = table();
    (0..4).for_each(|person| ratings.set(person, 1, None));
    for method in [Method::People, Method::Things] {
        let guess = ratings.guess(0, 1, method, 10);
        assert_eq!(guess.stars, guess.average);
    }
    assert!(ratings.guess(0, 1, Method::Tags, 10).stars > 4.0);
    assert!(ratings.guess(2, 1, Method::Tags, 10).stars < 2.0);
}

#[test]
fn a_guess_never_sees_the_rating_of_its_own_cell() {
    let mut ratings = table();
    for method in ALL {
        let before = ratings.guess(1, 1, method, 10);
        ratings.set(1, 1, Some(1.0));
        assert_eq!(ratings.guess(1, 1, method, 10), before, "{method:?}");
        ratings.set(1, 1, Some(4.0));
    }
}
