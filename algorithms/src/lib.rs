//! Classic algorithms of engineering, written from scratch.
//!
//! The crate has no dependencies and no `unsafe` code. Each module covers one topic, and each
//! algorithm stands alone, so a project can take just the part that it needs. Data goes in and out
//! as slices, vectors and small structs, without traits to implement first.
//!
//! | Module | What is inside |
//! |---|---|
//! | [`rendering`] | Path tracing, triangle rasterization, microfacet reflection, Gaussian splatting, a shader language |
//! | [`images`] | JPEG encoder, filters and edges, noise, tiles that fit together |
//! | [`sound`] | Sampling, quantization, digital filters and the colors of noise |
//! | [`mechanics`] | Trusses, integrators and stable steps, friction, constraints, grains, adhesion, wear, muscles |
//! | [`simulation`] | Springs, damping, cloth, trampolines, ropes, shells, metal, joints, skinning, water, drops and smoke, snow and sand, thick liquids, falling sand and Game of Life |
//! | [`fields`] | Electric and magnetic fields, magnets, waves, heat, spots and stripes |
//! | [`statistic`] | Random numbers, distributions and Gaussians, confidence intervals, regression, Markov chains, Kalman filter |
//! | [`clustering`] | K-means and mixtures of Gaussians (EM) |
//! | [`optimization`] | Kelly criterion, arbitrage, Newton's method and BFGS, gradient descent, conjugate and proximal gradient, projected Gauss-Seidel, annealing, metaheuristics, games, best motions |
//! | [`shapes`] | B-spline curves and surfaces, subdivision surfaces, Delaunay triangles and Voronoi cells, FDM and resin 3D printing slicers |
//! | [`graphs`] | Ways at any angle, road maps, spanning trees, flows, groups |
//! | [`structures`] | Morton codes, trees, sorting, hashing, caches, Huffman codes, text search |
//! | [`language`] | Search with BM25, tokenizers, word vectors, a small language model |
//! | [`networks`] | IP packets, routing tables, congestion control |
//! | [`distributed`] | SHA-256, Merkle trees, a blockchain, Raft |
//! | [`circuits`] | Circuit simulation, programmable controllers, technical drawings |
//! | [`learning`] | Learning from reward: Q-learning, Sarsa, policy gradients and PPO, a pole on a cart |
//! | [`robots`] | Robots as text (URDF), forward kinematics, reach, singular poses, redundant arms, a platform on six legs, dynamics, a simulator, finding a way for an arm |
//! | [`gradients`] | Slopes of whole programs: simulations that can be steered, pictures traced back to their scene |
//! | [`linear`] | A small solver for the modules above |
//!
//! Each algorithm has a page that shows how it works, in the folder `demos/wasm-demo` of the
//! repository.
//!
//! # Security
//!
//! The cryptography is here to be read. It gives the right answers, but it has no protection
//! against attackers who measure time or memory. Use an audited library to protect real data.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

/// Runs the example of the README as a test.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

pub mod circuits;
pub mod clustering;
pub mod distributed;
pub mod fields;
pub mod gradients;
pub mod graphs;
pub mod images;
pub mod language;
pub mod learning;
pub mod linear;
pub mod mechanics;
pub mod networks;
pub mod optimization;
pub mod rendering;
pub mod robots;
pub mod shapes;
pub mod simulation;
pub mod sound;
pub mod statistic;
pub mod structures;
