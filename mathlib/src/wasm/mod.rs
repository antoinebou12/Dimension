//! WebAssembly bindings for mathlib.
//!
//! Enable with `--features wasm`. Build with:
//! ```bash
//! wasm-pack build --target web --features wasm
//! ```
//!
//! Exposes dense matrices (f64/f32), vectors, linear solve Ax = b, damped least-squares, SVD, PCA, Cholesky, LU,
//! 3D/camera helpers, k-means, DBSCAN, distance metrics, linear SVM, simplex LP solver,
//! PSO and L-BFGS-B optimization, graph pathfinding (Dijkstra), noise (wave, Perlin, FBM),
//! and easing (lerp, distance) for use from JavaScript.
//!
//! # Exported types (index for JS discoverability)
//!
//! - **Matrices / vectors**: [`WasmMatrix`], [`WasmMatrix32`], [`WasmVector`]
//! - **Decompositions**: [`WasmSvd`], [`WasmPca`], [`WasmCholesky`], [`WasmLu`]
//! - **Camera**: [`WasmCg`], `isInView`, `clipToView`, `squeezeMatrix`
//! - **Clustering**: [`WasmKmeans`], [`WasmDbscan`]
//! - **Distance**: [`WasmDistance`]
//! - **SVM**: [`WasmSvm`], [`WasmSvmResult`]
//! - **Simplex LP**: [`WasmSimplexResult`]
//! - **Graph**: [`WasmGraph`], [`WasmDijkstraResult`], [`WasmAstarResult`], [`WasmDStarLiteResult`]
//! - **Argmin**: [`WasmPsoResult`], `psoMinimize`, `psoMinimizeWithHistory`, [`WasmLbfgsbResult`], `lbfgsbMinimize`, `lineSearchBacktracking`
//! - **Noise**: `wave2d`, `wave2dParams`, `perlin2d`, `fbm2dPerlin`
//! - **Colormap**: `heightToRgb` (elevation-style palette)
//! - **Dual quaternion**: [`WasmDualQuat`] (rigid transforms)
//! - **3D raw**: `mat3Det`, `mat3Inverse`, `mat3Mul`, `quatRotateVec`, `vec3Cross`, etc.

mod argmin;
mod bench;
mod camera;
mod clustering;
mod colormap;
mod decomposition;
mod decomposition_steps;
mod distance;
mod dual_quaternion;
mod frustum;
#[cfg(feature = "gpu")]
mod gpu;
mod graph;
mod graph_steps;
mod icp;
mod learning_steps;
mod linear_steps;
mod math3d;
mod matrix;
mod methods;
mod monte_carlo;
mod noise;
mod noise_steps;
mod numerical;
mod optimization_steps;
mod precision;
mod simplex;
#[cfg(feature = "simd")]
mod speed;
mod storage;
mod svm;
mod transform_steps;
mod transforms;
mod vector;

pub use self::transforms::{
    apply_window_wasm, blackman_wasm, conv_1d_same_wasm, conv_1d_wasm, dct2_forward_wasm,
    dct2_inverse_wasm, dwt_db4_forward_wasm, dwt_db4_inverse_wasm, dwt_haar_forward_wasm,
    dwt_haar_inverse_wasm, dwt_haar_multilevel_forward_wasm, dwt_haar_multilevel_inverse_wasm,
    fft_forward_real_wasm, fft_inverse_wasm, hamming_wasm, hann_wasm, tukey_wasm,
};
pub use argmin::{
    WasmLbfgsbResult, WasmLmResult, WasmPsoResult, WasmPsoResultWithHistory, lbfgsb_minimize,
    line_search_backtracking, lm_minimize, pso_minimize, pso_minimize_with_history,
};
pub use bench::BenchJob;
pub use camera::WasmCg;
pub use clustering::{WasmDbscan, WasmKmeans, dbscan_noise_label};
pub use colormap::height_to_rgb_wasm;
pub use decomposition::{WasmCholesky, WasmLu, WasmPca, WasmQr};
pub use decomposition_steps::{
    WasmCholeskySteps, WasmDampedSteps, WasmHouseholderSteps, WasmLayers, WasmSvdSteps,
    bowl_axes_wasm, damped_gain_wasm, damped_trade_off, least_squares_errors_wasm,
    normal_points_wasm, singular_directions, turn_stretch_turn_wasm, two_link_arm,
};
pub use distance::WasmDistance;
pub use dual_quaternion::WasmDualQuat;
pub use frustum::{
    between_lenses_wasm, clip_to_view_wasm, cube_to_world_wasm, depth_step_wasm, distance_at_wasm,
    is_in_view_wasm, project_points_wasm, squeeze_matrix_wasm,
};
pub use graph::{
    WasmAstarResult, WasmBfsResult, WasmDStarLiteResult, WasmDijkstraResult, WasmGraph,
};
pub use graph_steps::{
    WasmColoringSteps, WasmDijkstraSteps, WasmRepairSteps, WasmRobotPlan, WasmTraversalSteps,
};
pub use icp::{icp_run_wasm, icp_step_wasm};
pub use learning_steps::{WasmCloud, WasmDbscanSteps, WasmSvmSteps, dbscan_for_radii_wasm};
pub use linear_steps::{
    column_steps_wasm, condition_number_wasm, determinant_wasm, dot_steps_wasm, lu_steps_wasm,
    lu_work_wasm, shadow_wasm, solve_answer_wasm, solve_corners_wasm, solve_steps_wasm,
};
pub use math3d::{
    mat3_det_wasm, mat3_inverse_wasm, mat3_mul_vec_wasm, mat3_mul_wasm, quat_rotate_vec_wasm,
    quat_to_mat3_wasm, vec3_cross_wasm, vec3_dot_wasm,
};
pub use matrix::{WasmMatrix, WasmMatrix32, WasmSvd};
pub use methods::{
    Curve, OdeLab, OdePath, cable_height, cable_length, curve_through, fitted_slopes, gauss_rule,
    measured_area, normal_errors, orbit_place, pump_work, shot_path,
};
pub use monte_carlo::{
    WasmMonteCarlo, estimate_pi_wasm, grid_and_chance, integrate_x_squared_wasm,
    monte_carlo_function,
};
pub use noise::{fbm2d_perlin, perlin2d, wave2d, wave2d_params};
pub use noise_steps::{WasmHeightMap, WasmPerlin, fbm_picture, perlin_fade_wasm};
pub use numerical::{
    WasmOdeResult, WasmRootResult, bisection_result_wasm, bisection_wasm, brent_wasm,
    diff_central_wasm, euler_wasm, gauss_legendre_wasm, newton_wasm, rk4_wasm, secant_wasm,
    simpson_wasm, trapezoidal_wasm,
};
pub use optimization_steps::{
    WasmFit, WasmLandscape, WasmSwarm, particle_steps_wasm, simplex_steps_wasm, tight_net_wasm,
};
pub use precision::{WasmFrameClock, earth_drop, number_bits, stored_number, wheel_rim};
pub use simplex::WasmSimplexResult;
#[cfg(feature = "simd")]
pub use speed::{SpeedJob, TiledSteps, lane_rounds};
pub use storage::{SparseLab, product_misses_wasm, product_steps, storage_walk};
pub use svm::{WasmSvm, WasmSvmRbf, WasmSvmRbfResult, WasmSvmResult};
pub use transform_steps::{
    arrow_chain_wasm, arrow_sum_wasm, dct2_products_wasm, drop_small_details_wasm,
    dwt_db4_multilevel_forward_wasm, dwt_db4_multilevel_inverse_wasm, fft_trace_wasm,
    fourier_arrows_wasm, haar_steps_wasm, keep_largest_wasm, noise_limit_wasm, winding_wasm,
};
pub use vector::{WasmVector, dot_f32};

#[cfg(feature = "gpu")]
pub use gpu::{
    add_f32_gpu_async, dot_f32_gpu_async, gpu_available, gpu_last_error, gpu_matmul_available,
    init_gpu_async, matmul_f32_gpu_async, matvec_f32_gpu_async, norm_f32_gpu_async,
    scale_f32_gpu_async,
};
#[cfg(all(feature = "simd", feature = "gpu"))]
pub use speed::gpu_trip;
