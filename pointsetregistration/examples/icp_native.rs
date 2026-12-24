//! Native example: run ICP to align two 3D point clouds and print result.
//!
//! Run with: `cargo run -p pointsetregistration --example icp_native`

use pointsetregistration::IcpDemoState;

fn main() {
    let mut state = IcpDemoState::new();

    // Reference cloud: points on a helix
    let n = 100_usize;
    let mut ref_data = Vec::with_capacity(3 * n);
    for i in 0..n {
        let t = (i as f64) * 0.2;
        ref_data.push(t.cos());
        ref_data.push(t.sin());
        ref_data.push(t * 0.1);
    }

    // Source: same helix translated by (0.5, 0.2, 0.1)
    let mut src_data = ref_data.clone();
    for i in (0..src_data.len()).step_by(3) {
        src_data[i] += 0.5;
        src_data[i + 1] += 0.2;
        src_data[i + 2] += 0.1;
    }

    state.set_reference(n, &ref_data);
    state.set_source(n, &src_data);

    let (err, iters) = state.run(1e-6, 100);
    println!("ICP run: final error = {:.6}, iterations = {}", err, iters);

    let mut t = [0.0_f64; 16];
    state.get_transform(&mut t);
    println!(
        "Transform translation (column 3): ({:.4}, {:.4}, {:.4})",
        t[12], t[13], t[14]
    );
}
