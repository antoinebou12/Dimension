//! Numerical terrain I/O through the same file entry points as the page.
use editor::Studio;
use parse::json::json;

fn profile(studio: &mut Studio) -> String {
    String::from_utf8(studio.export_file("profile_csv", "{}").unwrap()).unwrap()
}

fn round_trip(space: &str, kind: &str, header: &str, clear: &str) {
    let mut studio = Studio::new();
    studio
        .run_json(&json!({"type":"new_scene","space":space}).to_string())
        .unwrap();
    assert!(studio.export_file("profile_csv", "{}").is_err());
    let position = if space == "2d" {
        json!([3, 2])
    } else {
        json!([3, 2, 0])
    };
    studio
        .run_json(
            &json!({"type":"add","kind":kind,"set":{"transform.position":position}}).to_string(),
        )
        .unwrap();
    let ids = studio.state()["selection"].clone();
    let original = profile(&mut studio);
    let mut rows: Vec<_> = original.lines().map(str::to_owned).collect();
    assert_eq!(rows[0], header);
    let mid = 1 + (rows.len() - 1) / 2;
    let (grid, _) = rows[mid].rsplit_once(',').unwrap();
    rows[mid] = format!("{grid},7.123456");
    let edited = rows.join("\r\n");
    for bad in [
        edited.replace("7.123456", "NaN"),
        edited.replacen(&rows[mid], "1,2,3,4", 1),
        edited.replacen(&rows[mid], &rows[1], 1),
        edited.lines().take(mid).collect::<Vec<_>>().join("\n"),
    ] {
        let revision = studio.revision();
        assert!(studio.import_file("bad.csv", bad.as_bytes()).is_err());
        assert_eq!(studio.revision(), revision);
        assert_eq!(profile(&mut studio), original);
    }
    studio
        .import_file("test.profile.csv", edited.as_bytes())
        .unwrap();
    let check = |studio: &mut Studio| {
        let actual = profile(studio);
        assert_eq!(actual.lines().count(), rows.len());
        for (line, expected) in actual.lines().skip(1).zip(&rows[1..]) {
            let (grid, y) = line.rsplit_once(',').unwrap();
            let (want, h) = expected.rsplit_once(',').unwrap();
            assert_eq!(grid, want);
            assert!((y.parse::<f32>().unwrap() - h.parse::<f32>().unwrap()).abs() <= 1e-5);
        }
    };
    check(&mut studio);
    let glb = studio
        .export_file(
            "glb",
            r#"{"selection":true,"animation":false,"textures":false}"#,
        )
        .unwrap();
    let stage = exchange::read_glb(&glb).unwrap();
    assert!(
        stage
            .meshes
            .iter()
            .flat_map(|m| &m.positions)
            .any(|p| (p[1] - 7.123456).abs() < 1e-5)
    );
    assert!(
        stage
            .nodes
            .iter()
            .any(|n| (n.translation[0] - 3.).abs() < 1e-5 && (n.translation[1] - 2.).abs() < 1e-5)
    );
    let scene = studio.export_file("json", "{}").unwrap();
    studio.run_json(clear).unwrap();
    assert_eq!(profile(&mut studio), original);
    studio.import_file("scene.dimension.json", &scene).unwrap();
    studio
        .run_json(&json!({"type":"select","ids":ids}).to_string())
        .unwrap();
    check(&mut studio);
}

#[test]
fn hills_csv() {
    round_trip(
        "2d",
        "hills",
        "x_local_m,y_local_m",
        r#"{"type":"set_profile","samples":[]}"#,
    );
}

#[test]
fn terrain_csv() {
    round_trip(
        "3d",
        "terrain",
        "x_local_m,z_local_m,y_local_m",
        r#"{"type":"set_profile3d","heights":[]}"#,
    );
}
