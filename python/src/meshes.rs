use crate::convert::{invalid, require};
use geometry::geodesic::{HeatMethod, SurfacePaths, SurfacePoint};
use geometry::{CsgOp, TriMesh, csg_difference, csg_intersection, csg_union};
use pyo3::prelude::*;

type Points = Vec<[f32; 3]>;
type Triangles = Vec<[u32; 3]>;

/// Shapes made of triangles. A mesh is a list of points (x, y, z) and a list of triangles, which are
/// the numbers of three points each, counterclockwise as seen from outside.
#[pymodule]
pub mod meshes {
    use super::*;

    /// The distance along the surface from the nearest of some points to every point.
    ///
    /// The heat method: heat flows away from the start for a short time, and the distance grows
    /// where the heat falls. It is approximate, and more precise for small triangles.
    #[pyfunction]
    fn distances(
        py: Python<'_>,
        points: Points,
        triangles: Triangles,
        starts: Vec<usize>,
    ) -> PyResult<Vec<f64>> {
        let mesh = mesh(points, triangles)?;
        let starts: Vec<_> = starts
            .into_iter()
            .map(|start| at(&mesh, start))
            .collect::<PyResult<_>>()?;
        py.detach(|| HeatMethod::new(&mesh)?.distances(&starts))
            .map(|field| field.distance)
            .map_err(invalid)
    }

    /// A short path over the surface between two points of the mesh. Returns its length and its
    /// corners, or None if the two are not connected.
    #[pyfunction]
    fn path(
        py: Python<'_>,
        points: Points,
        triangles: Triangles,
        start: usize,
        end: usize,
    ) -> PyResult<Option<(f64, Vec<[f64; 3]>)>> {
        let mesh = mesh(points, triangles)?;
        let (start, end) = (at(&mesh, start)?, at(&mesh, end)?);
        let path = py.detach(|| {
            let distance = HeatMethod::new(&mesh)?.distances(&[start])?.distance;
            SurfacePaths::new(&mesh)?.shortest(start, end, &distance)
        });
        let path = path.map_err(invalid)?;
        Ok((!path.points.is_empty()).then_some((path.length, path.points)))
    }

    /// Joins or cuts two closed meshes. `operation` is "union", "intersection" or "difference",
    /// which is the first mesh without the second one. Returns the points and triangles.
    ///
    /// With `exact`, only the input and the result are rounded and nothing in between. Without it, a
    /// cut is about twice as fast, and it may fail if faces lie in the same plane.
    #[pyfunction]
    #[pyo3(signature = (first, second, operation, exact=true))]
    fn combine(
        py: Python<'_>,
        first: (Points, Triangles),
        second: (Points, Triangles),
        operation: &str,
        exact: bool,
    ) -> PyResult<(Points, Triangles)> {
        let op = match operation {
            "union" => CsgOp::Union,
            "intersection" => CsgOp::Intersection,
            "difference" => CsgOp::Difference,
            _ => return Err(invalid(format!("there is no operation {operation}"))),
        };
        let [a, b] = [mesh(first.0, first.1)?, mesh(second.0, second.1)?];
        let result = py.detach(|| match op {
            _ if exact => geometry::exact::exact_boolean(&a, &b, op),
            CsgOp::Union => csg_union(&a, &b),
            CsgOp::Intersection => csg_intersection(&a, &b),
            CsgOp::Difference => csg_difference(&a, &b),
        });
        let result = result.map_err(invalid)?;
        Ok((result.positions, result.indices))
    }

    /// The volume inside of a closed mesh.
    #[pyfunction]
    fn volume(points: Points, triangles: Triangles) -> PyResult<f32> {
        Ok(mesh(points, triangles)?.volume())
    }

    fn mesh(points: Points, triangles: Triangles) -> PyResult<TriMesh> {
        let finite = points.iter().flatten().all(|v| v.is_finite());
        require(finite, "a coordinate is not a number")?;
        TriMesh::from_positions_and_indices(points, triangles).map_err(invalid)
    }

    fn at(mesh: &TriMesh, point: usize) -> PyResult<SurfacePoint> {
        SurfacePoint::at_vertex(mesh, point)
            .ok_or_else(|| invalid(format!("no triangle has the point {point}")))
    }
}
