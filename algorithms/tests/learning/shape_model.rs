use algorithms::learning::shape_model::{EXAMPLES, ShapeModel, WORDS};
use algorithms::statistic::Pcg32;

#[test]
fn the_shapes_get_better_with_each_lesson() {
    let mut model = ShapeModel::new(1);
    let mut lesson = |count: u32| {
        let errors: f32 = (0..count).map(|_| model.study_shapes()).sum();
        errors / count as f32
    };
    let first = lesson(10);
    lesson(250);
    let last = lesson(20);
    assert!(last < 0.6 * first, "{first} {last}");
}

#[test]
fn the_flow_leads_to_the_codes_of_the_word() {
    // The codes of a new model already form one group for each word.
    let mut model = ShapeModel::new(3);
    for _ in 0..1500 {
        model.study_flow();
    }
    let middles: Vec<[f32; 2]> = (model.codes().chunks(EXAMPLES))
        .map(|codes| [0, 1].map(|k| codes.iter().map(|c| c[k]).sum::<f32>() / EXAMPLES as f32))
        .collect();
    let mut right = 0;
    for i in 0..200 {
        let start = model.noise();
        let word = i % WORDS.len();
        let end = *model.generate(word, start, 12).last().unwrap();
        let far = |m: &[f32; 2]| (m[0] - end[0]).hypot(m[1] - end[1]);
        let nearest =
            (0..WORDS.len()).min_by(|&a, &b| far(&middles[a]).total_cmp(&far(&middles[b])));
        right += usize::from(nearest == Some(word));
    }
    assert!(right > 185, "{right} of 200");
}

#[test]
fn the_grid_saves_work_and_is_right_near_the_surface() {
    let mut model = ShapeModel::new(1);
    for _ in 0..150 {
        model.study_shapes();
    }
    let cells = 24;
    let code = model.codes()[0];
    let (values, asked) = model.grid(code, cells);
    assert_eq!(values.len(), 25_usize.pow(3));
    assert!(asked < values.len());
    let mut random = Pcg32::new(2);
    for _ in 0..2000 {
        let p = [0; 3].map(|_| random.below(25) as usize);
        let place = p.map(|v| 2.0 * v as f32 / cells as f32 - 1.0);
        let exact = model.distance(code, place);
        let found = values[p[0] + 25 * (p[1] + 25 * p[2])];
        if exact.abs() < 0.03 {
            assert!((found - exact).abs() < 2e-3, "{p:?} {found} {exact}");
        }
    }
}

#[test]
fn a_stored_model_answers_the_same() {
    let mut model = ShapeModel::new(9);
    model.study_shapes();
    model.study_flow();
    let bytes = model.store();
    let again = ShapeModel::load(&bytes).unwrap();
    let place = [0.2, -0.4, 0.6];
    for (i, code) in model.codes().iter().enumerate().step_by(7) {
        assert_eq!(again.codes()[i], *code);
        assert_eq!(again.distance(*code, place), model.distance(*code, place));
    }
    assert_eq!(
        again.velocity(2, [0.1, 0.2], 0.3),
        model.velocity(2, [0.1, 0.2], 0.3)
    );
    assert!(ShapeModel::load(&bytes[4..]).is_none());
}
