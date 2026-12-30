//! View mode for scene rendering.

/// How scene geometry is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ViewMode {
    /// Filled triangles (default).
    #[default]
    Solid,
    /// Edges of the triangles over the surface.
    Wireframe,
    /// Corners of the triangles as small balls.
    VertexPoints,
    /// Distance to the camera as gray.
    ColorMap,
    /// Directions of the surface as colors.
    Normals,
    /// Blinn-Phong instead of microfacets.
    Phong,
}
