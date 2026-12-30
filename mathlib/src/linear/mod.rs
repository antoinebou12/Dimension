//! Linear algebra: solvers and decompositions (LU, Cholesky, QR, solve, QZ, Schur) and the kernel of
//! the matrix product.

pub mod chol;
pub mod chol_steps;
pub mod combination;
pub mod damped;
pub mod elimination;
pub mod householder;
pub mod lu;
pub mod product;
pub mod qr;
pub mod qz;
pub mod schur;
pub mod solve;
pub mod tiled;
