use algorithms::rendering::edge_shader::{
    EdgeChannel, EdgeObject, EdgeOperator, EdgeShaderParams, ShaderView, render_edge_shader,
};

#[test]
fn cube_detects_both_silhouette_depth_and_interior_normal_edges() {
    let base = EdgeShaderParams {
        object: EdgeObject::Cube,
        yaw: 0.65,
        pitch: 0.42,
        operator: EdgeOperator::Sobel,
        channel: EdgeChannel::DepthAndNormal,
        view: ShaderView::Composite,
        depth_sens: 2.2,
        normal_sens: 1.6,
        toon_bands: 0,
        ign_dither: false,
    };
    let frame = render_edge_shader(96, 72, base);
    assert_eq!(frame.rgba.len(), 96 * 72 * 4);
    assert!(
        frame.depth_edges > 40,
        "expected silhouette edges: {}",
        frame.depth_edges
    );
    assert!(
        frame.normal_edges > 20,
        "expected crease edges: {}",
        frame.normal_edges
    );

    let d_only = render_edge_shader(
        96,
        72,
        EdgeShaderParams {
            channel: EdgeChannel::DepthOnly,
            ..base
        },
    );
    let n_only = render_edge_shader(
        96,
        72,
        EdgeShaderParams {
            channel: EdgeChannel::NormalOnly,
            ..base
        },
    );
    assert_eq!(d_only.normal_edges, 0);
    assert_eq!(n_only.depth_edges, 0);

    let torus = render_edge_shader(
        96,
        72,
        EdgeShaderParams {
            object: EdgeObject::Torus,
            operator: EdgeOperator::RobertsCross,
            ..base
        },
    );
    assert!(torus.edge_pixels > 40);

    let smooth = render_edge_shader(
        96,
        72,
        EdgeShaderParams {
            view: ShaderView::Albedo,
            toon_bands: 3,
            ign_dither: false,
            ..base
        },
    );
    let dithered = render_edge_shader(
        96,
        72,
        EdgeShaderParams {
            view: ShaderView::Albedo,
            toon_bands: 3,
            ign_dither: true,
            ..base
        },
    );
    assert_ne!(
        smooth.rgba, dithered.rgba,
        "IGN dither should vary mid-tone pixels"
    );
}
