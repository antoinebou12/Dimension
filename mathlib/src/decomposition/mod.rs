//! Matrix decompositions: SVD, PCA (PCA via SVD), t-SNE, UMAP, Procrustes, ICP.

pub mod icp;
pub mod pca;
pub mod procrustes;
pub mod svd;
pub mod svd_steps;
pub mod tsne;
pub mod umap;

pub use icp::{best_fit_rigid, error, icp_run, icp_step, nearest_neighbor, transform_points3};
pub use pca::{Pca, pca, spread_along};
pub use procrustes::procrustes_orthogonal;
pub use svd::{Svd, SvdEcon, pinv, svd_econ};
pub use tsne::{TsneOptions, tsne};
pub use umap::{UmapOptions, umap};
