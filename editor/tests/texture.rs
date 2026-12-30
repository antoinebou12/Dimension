//! Recipes of textures: their controls, what they refuse, and that the pictures repeat.

use editor::texture::{Recipe, catalog};
use exchange::stage::Texture;
use parse::json::{FromJson, ToJson, Value, json};

#[test]
fn controls_match_the_recipe() {
    let read = |json: &Value| Recipe::from_json(json.clone()).map_err(|e| e.to_string());
    let all = catalog();
    assert_eq!(all.len(), 22);
    for kind in &all {
        let json = kind.recipe.to_json();
        assert_eq!(read(&json).as_ref(), Ok(&kind.recipe));
        assert_eq!(read(&json!({ "kind": kind.id })).as_ref(), Ok(&kind.recipe));
        for field in &kind.fields {
            let place = format!("/{}", field.path.replace('.', "/"));
            assert_eq!(
                json.pointer(&place),
                field.default.as_ref(),
                "{place} of {}",
                kind.id
            );
            let mut recipe = kind.recipe.clone();
            for good in [field.min, field.max].into_iter().flatten() {
                recipe.set(&field.path, &json!(good)).unwrap();
            }
            for option in &field.options {
                recipe.set(&field.path, &json!(option.value)).unwrap();
            }
            let bad = field.max.map_or(json!("red"), |most| json!(most + 1.0));
            assert!(recipe.set(&field.path, &bad).is_err());
        }
    }
    let error = |json: Value| read(&json).unwrap_err();
    let wood = |key: &str, value: Value| error(json!({ "kind": "wood", key: value }));
    assert_eq!(
        wood("scale", json!(900)),
        "scale: 900 is not between 1 and 16"
    );
    assert_eq!(wood("seed", json!(1.5)), "seed: 1.5 is not a whole number");
    assert_eq!(
        wood("number", json!(1)),
        "number is not a value of the texture “wood”"
    );
    assert!(wood("style", json!("oak")).contains("boards, veneer"));
    assert!(wood("colors", json!(["#ffffff", "white"])).starts_with("colors.1"));
    assert!(error(json!({ "kind": "gold" })).contains("gold"));
    assert!(error(json!([])).contains("needs a kind"));

    let mut odd = Recipe {
        kind: "gold".into(),
        scale: f32::NAN,
        ..all[3].recipe.clone()
    };
    odd.colors = vec!["red".into(); 9];
    odd.sanitize();
    assert_eq!(read(&odd.to_json()), Ok(odd));
}

/// How much two rows or columns differ on average.
fn difference(picture: &Texture, a: usize, b: usize, rows: bool) -> f32 {
    let size = picture.width as usize;
    let at = |line: usize, i: usize| {
        if rows {
            line * size + i
        } else {
            i * size + line
        }
    };
    let value = |line, i, c| f32::from(picture.rgba[4 * at(line, i) + c]);
    let all = (0..size).flat_map(|i| (0..4).map(move |c| (i, c)));
    all.map(|(i, c)| (value(a, i, c) - value(b, i, c)).abs())
        .sum::<f32>()
        / size as f32
}

#[test]
fn pictures_repeat_and_signs_are_transparent() {
    const SIZE: usize = 128;
    for kind in catalog() {
        let maps = kind.recipe.bake(SIZE as u32);
        assert_eq!(kind.recipe.preview(SIZE as u32), maps.base.rgba);
        let clear = maps
            .base
            .rgba
            .iter()
            .skip(3)
            .step_by(4)
            .any(|&alpha| alpha == 0);
        assert_eq!(clear, kind.decal, "{}", kind.id);
        if kind.decal {
            continue;
        }
        for picture in [&maps.base, &maps.normal, &maps.orm] {
            for rows in [false, true] {
                let inside = (1..SIZE).map(|i| difference(picture, i - 1, i, rows));
                let most = inside.fold(1.0, f32::max);
                let seam = difference(picture, SIZE - 1, 0, rows);
                assert!(
                    seam < 1.5 * most,
                    "{} has a seam: {seam} against {most}",
                    picture.name
                );
            }
        }
    }
}
