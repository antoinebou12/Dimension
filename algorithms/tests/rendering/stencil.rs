use algorithms::rendering::stencil::{StencilScene, StencilStage, render_stencil_scene};

#[test]
fn stencil_scenes_populate_mask_and_pass2() {
    for scene in [
        StencilScene::Outline,
        StencilScene::Portal,
        StencilScene::Mirror,
        StencilScene::ShadowVolume,
    ] {
        let pass1 = render_stencil_scene(scene, StencilStage::Pass1Mask, 80, 60, 0.0, 0.4);
        assert!(pass1.nonzero_stencil_pixels > 50, "{scene:?} empty mask");
        assert_eq!(
            pass1.passed_pass2_pixels, 0,
            "{scene:?} pass1 should not run pass2"
        );

        let final_f = render_stencil_scene(scene, StencilStage::Final, 80, 60, 0.0, 0.4);
        assert!(
            final_f.passed_pass2_pixels > 20,
            "{scene:?} pass2 produced too few pixels: {}",
            final_f.passed_pass2_pixels
        );
        assert_ne!(
            pass1.rgba, final_f.rgba,
            "{scene:?} pass2 had no visual effect"
        );
    }
}
