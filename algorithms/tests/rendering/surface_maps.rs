use algorithms::rendering::surface_maps::{
    RenderMode, SurfacePreset, generate_maps, normals_from_height, render_pom_view, trace_pom_ray,
};

#[test]
fn flat_height_gives_upward_tangent_normal() {
    let h = vec![0.5_f32; 16 * 16];
    let n = normals_from_height(&h, 16, 6.0);
    for &px in n.as_chunks::<3>().0 {
        assert_eq!(px, [128, 128, 255]);
    }
}

#[test]
fn generated_maps_pack_fusion_orm_and_valid_normals() {
    for preset in [
        SurfacePreset::Cobblestone,
        SurfacePreset::CrackedRock,
        SurfacePreset::WeatheredBrick,
        SurfacePreset::RuggedBark,
    ] {
        let m = generate_maps(preset, 48, 8.0);
        let count = m.size * m.size;
        assert_eq!(m.diffuse_rgb.len(), count * 3);
        assert_eq!(m.normal_rgb.len(), count * 3);
        assert_eq!(m.fusion_orm_rgb.len(), count * 3);
        for i in 0..count {
            assert_eq!(
                m.fusion_orm_rgb[i * 3],
                (m.ao[i].clamp(0.0, 1.0) * 255.0).round() as u8
            );
            assert_eq!(
                m.fusion_orm_rgb[i * 3 + 1],
                (m.roughness[i].clamp(0.0, 1.0) * 255.0).round() as u8
            );
            assert_eq!(
                m.fusion_orm_rgb[i * 3 + 2],
                (m.height[i].clamp(0.0, 1.0) * 255.0).round() as u8
            );
            let nx = f64::from(m.normal_rgb[i * 3]) / 127.5 - 1.0;
            let ny = f64::from(m.normal_rgb[i * 3 + 1]) / 127.5 - 1.0;
            let nz = f64::from(m.normal_rgb[i * 3 + 2]) / 127.5 - 1.0;
            let len = (nx * nx + ny * ny + nz * nz).sqrt();
            assert!((len - 1.0).abs() < 0.04, "normal len {len}");
            assert!(nz > 0.0, "tangent normal must point up");
        }
    }
}

#[test]
fn pom_ray_trace_shifts_at_grazing_angle_and_hits_profile() {
    let row: Vec<f32> = (0..128)
        .map(|i| {
            let u = i as f64 / 128.0;
            (0.5 + 0.35 * (u * std::f64::consts::TAU * 2.0).sin()) as f32
        })
        .collect();
    let vertical = trace_pom_ray(&row, 0.35, 0.0, 0.16, 16);
    assert!((vertical.u_hit - 0.35).abs() < 1e-9);
    let grazing = trace_pom_ray(&row, 0.35, 50.0, 0.16, 24);
    assert!(grazing.u_hit < 0.35, "grazing ray should march toward -u");
    assert!(
        grazing.height_error < 0.06,
        "interpolated hit error too large: {}",
        grazing.height_error
    );
}

#[test]
fn pom_render_modes_produce_varied_images_and_self_shadow_darkens() {
    let maps = generate_maps(SurfacePreset::Cobblestone, 64, 10.0);
    let lum = |rgba: &[u8]| -> f64 {
        rgba.as_chunks::<4>()
            .0
            .iter()
            .map(|p| f64::from(p[0]) + f64::from(p[1]) + f64::from(p[2]))
            .sum::<f64>()
            / (rgba.len() / 4) as f64
    };
    let mut prev = Vec::new();
    let mut pom_lum = 0.0;
    let mut shadow_lum = 0.0;
    for mode in [
        RenderMode::DiffuseOnly,
        RenderMode::NormalMap,
        RenderMode::PbrFusion,
        RenderMode::SimpleParallax,
        RenderMode::Pom,
        RenderMode::PomSelfShadow,
    ] {
        let img = render_pom_view(&maps, 64, 48, 28.0, 32.0, -55.0, 22.0, 0.09, 16, mode);
        assert_eq!(img.len(), 64 * 48 * 4);
        let l = lum(&img);
        if mode == RenderMode::Pom {
            pom_lum = l;
        }
        if mode == RenderMode::PomSelfShadow {
            shadow_lum = l;
        }
        if !prev.is_empty() {
            assert_ne!(img, prev, "{mode:?} matched previous mode exactly");
        }
        prev = img;
    }
    assert!(
        shadow_lum <= pom_lum,
        "self-shadow ({shadow_lum}) should not brighten over plain POM ({pom_lum})"
    );
}
