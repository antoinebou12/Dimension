//! WASM bindings integration test. Run with: cargo test -p kinematics --features wasm wasm

#![cfg(feature = "wasm")]

use kinematics::wasm::WasmArmature;

#[test]
fn wasm_armature_chain() {
    let arm = WasmArmature::new(4, 1.0).unwrap();
    assert_eq!(arm.num_nodes(), 4);
    let pos = arm.get_end_effector_position(3).unwrap();
    assert_eq!(pos.len(), 3);
    assert!((pos[0] - 3.0).abs() < 0.1);
}

#[test]
fn wasm_armature_ik() {
    let mut arm = WasmArmature::new(3, 1.0).unwrap();
    let err = arm.solve_jacobian_ik(2, 2.0, 0.5, 0.0, 20).unwrap();
    assert!(err < 1.0);
}

#[test]
fn every_method_reaches_the_target() {
    for method in WasmArmature::methods() {
        let mut arm = WasmArmature::new(4, 1.0).unwrap();
        arm.unpack(&[0.3, 0.4, 0.3, 0.0]);
        arm.update_kinematics();
        let left = arm.solve(&method, 3, 1.2, 0.0, 1.1, 80).unwrap();
        let tip = arm.get_end_effector_position(3).unwrap();
        let real = ((tip[0] - 1.2).powi(2) + tip[1].powi(2) + (tip[2] - 1.1).powi(2)).sqrt();
        assert!(real < 1e-2, "{method}: {real}");
        assert!(
            (left - real).abs() < 1e-3,
            "{method} reports {left}, real {real}"
        );
    }
}

#[test]
fn traces_have_the_documented_layout() {
    let arm = WasmArmature::new(4, 1.0).unwrap();
    let mut run = arm.copy();
    let trace = run.trace_fabrik(3, 1.0, 0.0, 1.5, 5).unwrap();
    let (mut i, mut kinds) = (0, Vec::new());
    while i < trace.len() {
        kinds.push(trace[i] as u32);
        i += 2 + 4 * trace[i + 1] as usize;
    }
    assert_eq!(i, trace.len());
    assert_eq!(kinds[..3], [0, 1, 2]);

    let mut run = arm.copy();
    let trace = run.trace_ccd(3, 1.0, 0.0, 1.5, 4).unwrap();
    assert_eq!(trace.len() % (1 + 3 * 4), 0);
    assert!(!trace.is_empty());
    assert_eq!(arm.parents(), [0, 0, 1, 2]);
    assert_eq!(arm.positions().len(), 12);
}

#[test]
fn hinges_respect_limits_set_from_javascript() {
    let mut arm = WasmArmature::new(3, 1.0).unwrap();
    for node in 0..3 {
        arm.set_angle_limits(node, -0.2, 0.2).unwrap();
    }
    for method in ["fabrik-sqp", "ccd", "jacobian"] {
        let mut arm = arm.copy();
        arm.solve(method, 2, 0.0, 0.0, 1.0, 50).unwrap();
        for angle in arm.pack() {
            assert!(angle.abs() <= 0.2 + 1e-4, "{method}: {angle}");
        }
    }
}
