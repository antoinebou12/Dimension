//! Built-in scene presets and sample URDF / USD / STL / OBJ assets.

use crate::import::{import_urdf, import_usda};
use crate::model_ops::{builtin_model, tetrahedralize_mesh};
use crate::scene::{NodeKind, SceneDoc, SceneNode};

/// Names of all built-in Studio presets.
pub const PRESET_NAMES: &[&str] = &[
    "friction-ramp",
    "soft-tet-drop",
    "water-and-thin",
    "springs-and-rods",
    "2d-playground",
    "box-stack",
    "robot-arm",
    "stick-figure",
    "voxel-booleans",
    "usd-stage",
    "sandbox",
];

/// Watertight ASCII STL wedge sample for testing STL import and tetrahedralization.
pub const SAMPLE_STL: &str = r#"solid wedge
  facet normal 0 0 -1
    outer loop
      vertex -0.5 -0.4 -0.4
      vertex  0.5 -0.4 -0.4
      vertex  0.0  0.5 -0.4
    endloop
  endfacet
  facet normal 0 0 1
    outer loop
      vertex -0.5 -0.4  0.4
      vertex  0.0  0.5  0.4
      vertex  0.5 -0.4  0.4
    endloop
  endfacet
  facet normal 0 -1 0
    outer loop
      vertex -0.5 -0.4 -0.4
      vertex -0.5 -0.4  0.4
      vertex  0.5 -0.4  0.4
    endloop
  endfacet
  facet normal 0 -1 0
    outer loop
      vertex -0.5 -0.4 -0.4
      vertex  0.5 -0.4  0.4
      vertex  0.5 -0.4 -0.4
    endloop
  endfacet
  facet normal 0.874 0.486 0
    outer loop
      vertex  0.5 -0.4 -0.4
      vertex  0.5 -0.4  0.4
      vertex  0.0  0.5  0.4
    endloop
  endfacet
  facet normal 0.874 0.486 0
    outer loop
      vertex  0.5 -0.4 -0.4
      vertex  0.0  0.5  0.4
      vertex  0.0  0.5 -0.4
    endloop
  endfacet
  facet normal -0.874 0.486 0
    outer loop
      vertex  0.0  0.5 -0.4
      vertex  0.0  0.5  0.4
      vertex -0.5 -0.4  0.4
    endloop
  endfacet
  facet normal -0.874 0.486 0
    outer loop
      vertex  0.0  0.5 -0.4
      vertex -0.5 -0.4  0.4
      vertex -0.5 -0.4 -0.4
    endloop
  endfacet
endsolid wedge"#;

/// Watertight Wavefront OBJ prism sample for testing OBJ import and tetrahedralization.
pub const SAMPLE_OBJ: &str = r#"# Watertight triangular prism
v -0.45 -0.4 -0.45
v  0.45 -0.4 -0.45
v  0.0   0.55 -0.45
v -0.45 -0.4  0.45
v  0.45 -0.4  0.45
v  0.0   0.55  0.45
f 1 3 2
f 4 5 6
f 1 2 5
f 1 5 4
f 2 3 6
f 2 6 5
f 3 1 4
f 3 4 6
"#;

/// Sample 3-link articulated URDF robot arm.
pub const SAMPLE_URDF: &str = r#"<robot name="atelier_arm">
  <link name="base">
    <visual>
      <origin xyz="0 0 0.12"/>
      <geometry><cylinder radius="0.32" length="0.24"/></geometry>
      <material name="slate"><color rgba="0.28 0.34 0.44 1"/></material>
    </visual>
    <inertial>
      <mass value="4.0"/>
      <inertia ixx="0.12" ixy="0" ixz="0" iyy="0.12" iyz="0" izz="0.20"/>
    </inertial>
  </link>
  <link name="upper_arm">
    <visual>
      <origin xyz="0 0 0.45"/>
      <geometry><box size="0.18 0.18 0.9"/></geometry>
      <material name="coral"><color rgba="0.96 0.46 0.36 1"/></material>
    </visual>
    <inertial>
      <mass value="1.6"/>
      <inertia ixx="0.11" ixy="0" ixz="0" iyy="0.11" iyz="0" izz="0.01"/>
    </inertial>
  </link>
  <link name="forearm">
    <visual>
      <origin xyz="0.35 0 0"/>
      <geometry><box size="0.72 0.13 0.13"/></geometry>
      <material name="teal"><color rgba="0.20 0.68 0.65 1"/></material>
    </visual>
    <inertial>
      <mass value="0.9"/>
      <inertia ixx="0.004" ixy="0" ixz="0" iyy="0.04" iyz="0" izz="0.04"/>
    </inertial>
  </link>
  <link name="gripper">
    <visual>
      <origin xyz="0 0 0"/>
      <geometry><sphere radius="0.14"/></geometry>
      <material name="gold"><color rgba="0.96 0.72 0.24 1"/></material>
    </visual>
    <inertial>
      <mass value="0.3"/>
      <inertia ixx="0.002" ixy="0" ixz="0" iyy="0.002" iyz="0" izz="0.002"/>
    </inertial>
  </link>
  <joint name="shoulder" type="revolute">
    <parent link="base"/>
    <child link="upper_arm"/>
    <origin xyz="0 0 0.24"/>
    <axis xyz="0 1 0"/>
    <limit lower="-1.4" upper="1.4" effort="40" velocity="2"/>
  </joint>
  <joint name="elbow" type="revolute">
    <parent link="upper_arm"/>
    <child link="forearm"/>
    <origin xyz="0 0 0.88"/>
    <axis xyz="0 1 0"/>
    <limit lower="-1.6" upper="1.6" effort="25" velocity="2"/>
  </joint>
  <joint name="wrist" type="fixed">
    <parent link="forearm"/>
    <child link="gripper"/>
    <origin xyz="0.74 0 0"/>
  </joint>
</robot>"#;

/// Sample ASCII USD (`.usda`) stage with nested transforms, colors, physics materials, and a mesh.
pub const SAMPLE_USDA: &str = r#"#usda 1.0
(
    upAxis = "Y"
)
def PhysicsScene "World" {
}
def Xform "Tabletop" {
    double3 xformOp:translate = (0, 0, 0)
    def Cube "BlockA" (prepend apiSchemas = ["PhysicsRigidBodyAPI"]) {
        double size = 0.75
        double3 xformOp:translate = (-0.85, 0.9, 0)
        color3f[] primvars:displayColor = [(0.95, 0.45, 0.42)]
        float physics:mass = 2.0
        float physics:staticFriction = 0.65
        float physics:restitution = 0.12
    }
    def Sphere "BallB" (prepend apiSchemas = ["PhysicsRigidBodyAPI"]) {
        double radius = 0.42
        double3 xformOp:translate = (0.75, 1.4, 0.1)
        color3f[] primvars:displayColor = [(0.26, 0.68, 0.92)]
        float physics:mass = 1.2
        float physics:staticFriction = 0.25
        float physics:restitution = 0.72
    }
    def Mesh "Pyramid" (prepend apiSchemas = ["PhysicsRigidBodyAPI"]) {
        double3 xformOp:translate = (0, 0.85, -0.5)
        color3f[] primvars:displayColor = [(0.56, 0.42, 0.92)]
        float physics:mass = 1.5
        float physics:staticFriction = 0.4
        point3f[] points = [(-0.45, -0.4, -0.45), (0.45, -0.4, -0.45), (0.45, -0.4, 0.45), (-0.45, -0.4, 0.45), (0, 0.55, 0)]
        int[] faceVertexCounts = [4, 3, 3, 3, 3]
        int[] faceVertexIndices = [0, 3, 2, 1, 0, 1, 4, 1, 2, 4, 2, 3, 4, 3, 0, 4]
    }
}"#;

/// Constructs a fresh [`SceneDoc`] for the named preset.
#[must_use]
pub fn preset_doc(name: &str) -> SceneDoc {
    match name {
        "soft-tet-drop" => soft_tet_drop(),
        "water-and-thin" => water_and_thin(),
        "springs-and-rods" => springs_and_rods(),
        "2d-playground" => playground_2d(),
        "box-stack" => box_stack(),
        "robot-arm" => robot_arm(),
        "stick-figure" => stick_figure_preset(),
        "voxel-booleans" => voxel_booleans(),
        "usd-stage" => usd_stage(),
        "sandbox" => sandbox(),
        _ => friction_ramp(),
    }
}

fn add_ground(doc: &mut SceneDoc, friction: f32) -> u32 {
    let id = doc.next_id();
    let mut floor = SceneNode::new(id, "Floor", NodeKind::Ground { y: 0.0 });
    floor.color = "#dfe6f0".to_string();
    floor.role = "ground".to_string();
    floor.tags = vec!["static".to_string(), "environment".to_string()];
    floor.physics.dynamic = false;
    floor.physics.friction = friction;
    floor.physics.restitution = 0.1;
    floor.comment = "Infinite horizontal studio ground plane at y = 0 m.".to_string();
    doc.nodes.push(floor);
    id
}

fn friction_ramp() -> SceneDoc {
    let mut doc = SceneDoc {
        name: "Friction Ramp".to_string(),
        description: "Compare low, medium, and high Coulomb friction blocks sliding down a tilted ramp beside a rolling sphere.".to_string(),
        tags: vec!["friction".to_string(), "rigid-body".to_string(), "ramp".to_string()],
        ..SceneDoc::default()
    };
    doc.sim.solver = "soft-step".to_string();
    doc.sim.substeps = 6;
    doc.sim.iterations = 4;
    add_ground(&mut doc, 0.6);

    let ramp_id = doc.next_id();
    let mut ramp = SceneNode::new(
        ramp_id,
        "Ramp",
        NodeKind::Box {
            half: [3.2, 0.16, 1.9],
        },
    );
    ramp.position = [-0.2, 1.15, 0.0];
    ramp.rotation_deg = [0.0, 0.0, -21.0];
    ramp.color = "#7c8ea6".to_string();
    ramp.role = "ramp".to_string();
    ramp.tags = vec!["static".to_string(), "environment".to_string()];
    ramp.physics.dynamic = false;
    ramp.physics.friction = 0.55;
    ramp.comment = "Tilted static slab; try changing its friction or angle.".to_string();
    doc.nodes.push(ramp);

    let blocks = [
        (
            "Ice Block",
            -1.0,
            0.04,
            "#67c1f5",
            "Low friction (0.04): slides quickly down the ramp.",
        ),
        (
            "Wood Block",
            0.0,
            0.38,
            "#f5a65b",
            "Medium friction (0.38): steady controlled slide.",
        ),
        (
            "Rubber Block",
            1.0,
            0.92,
            "#ef6b73",
            "High friction (0.92): grips the tilted ramp.",
        ),
    ];
    for (name, z, friction, color, comment) in blocks {
        let id = doc.next_id();
        let mut node = SceneNode::new(
            id,
            name,
            NodeKind::Box {
                half: [0.36, 0.24, 0.36],
            },
        );
        node.position = [-2.0, 2.25, z];
        node.rotation_deg = [0.0, 0.0, -21.0];
        node.color = color.to_string();
        node.role = "sliding-block".to_string();
        node.tags = vec!["dynamic".to_string(), "friction".to_string()];
        node.physics.dynamic = true;
        node.physics.mass = 1.5;
        node.physics.friction = friction;
        node.physics.restitution = 0.05;
        node.comment = comment.to_string();
        doc.nodes.push(node);
    }

    let ball_id = doc.next_id();
    let mut ball = SceneNode::new(ball_id, "Rolling Sphere", NodeKind::Sphere { radius: 0.32 });
    ball.position = [1.8, 2.4, 0.0];
    ball.color = "#52c4a0".to_string();
    ball.role = "rolling-sphere".to_string();
    ball.tags = vec!["dynamic".to_string(), "rolling".to_string()];
    ball.physics.mass = 1.2;
    ball.physics.friction = 0.6;
    ball.physics.restitution = 0.55;
    ball.comment = "Bouncy sphere comparing rolling vs sliding.".to_string();
    ball.texture = "checker".to_string();
    doc.nodes.push(ball);

    add_studio_light_and_camera(
        &mut doc,
        [2.6, 4.4, 2.2],
        "#fff3d6",
        [5.2, 3.2, 6.4],
        [0.0, 1.1, 0.0],
    );
    doc
}

fn soft_tet_drop() -> SceneDoc {
    let mut doc = SceneDoc {
        name: "Soft Tet Drop (FEM)".to_string(),
        description: "Pre-tetrahedralized torus and CAD L-bracket simulated as deformable Neo-Hookean soft bodies with live tet wireframe.".to_string(),
        tags: vec!["tetrahedralization".to_string(), "fem".to_string(), "soft-body".to_string(), "geometry".to_string()],
        ..SceneDoc::default()
    };
    doc.sim.solver = "soft-step".to_string();
    doc.sim.soft_solver = "vbd".to_string();
    doc.sim.substeps = 4;
    doc.sim.iterations = 6;
    doc.render.show_tets = true;
    add_ground(&mut doc, 0.5);

    let ramp_id = doc.next_id();
    let mut wedge = SceneNode::new(
        ramp_id,
        "Deflector Slab",
        NodeKind::Box {
            half: [1.6, 0.14, 1.3],
        },
    );
    wedge.position = [0.0, 0.55, 0.0];
    wedge.rotation_deg = [0.0, 0.0, 14.0];
    wedge.color = "#64748b".to_string();
    wedge.role = "environment".to_string();
    wedge.tags = vec!["static".to_string()];
    wedge.physics.dynamic = false;
    doc.nodes.push(wedge);

    if let Ok((verts, tris)) = builtin_model("torus") {
        let (tet_vertices, tets) = tetrahedralize_mesh(&verts, &tris, 6)
            .map(|(tv, ts, _)| (tv, ts))
            .unwrap_or_default();
        let id = doc.next_id();
        let mut torus = SceneNode::new(
            id,
            "Soft Torus",
            NodeKind::Mesh {
                vertices: verts,
                indices: tris,
                tet_vertices,
                tets,
                simulate_soft: true,
                young: 62_000.0,
                poisson: 0.34,
            },
        );
        torus.position = [-0.65, 2.05, 0.0];
        torus.rotation_deg = [28.0, 15.0, 0.0];
        torus.color = "#38bdf8".to_string();
        torus.source = Some("builtin".to_string());
        torus.role = "soft-specimen".to_string();
        torus.tags = vec!["torus".to_string(), "tet".to_string(), "soft".to_string()];
        torus.comment =
            "Tetrahedralized in-app with geometry::TetMesh::tetrahedralize_surface.".to_string();
        doc.nodes.push(torus);
    }

    if let Ok((verts, tris)) = builtin_model("l-bracket") {
        let (tet_vertices, tets) = tetrahedralize_mesh(&verts, &tris, 5)
            .map(|(tv, ts, _)| (tv, ts))
            .unwrap_or_default();
        let id = doc.next_id();
        let mut bracket = SceneNode::new(
            id,
            "Soft L-Bracket",
            NodeKind::Mesh {
                vertices: verts,
                indices: tris,
                tet_vertices,
                tets,
                simulate_soft: true,
                young: 72_000.0,
                poisson: 0.32,
            },
        );
        bracket.position = [0.95, 1.9, 0.0];
        bracket.rotation_deg = [0.0, 12.0, -18.0];
        bracket.color = "#f472b6".to_string();
        bracket.source = Some("builtin".to_string());
        bracket.role = "soft-specimen".to_string();
        bracket.tags = vec!["cad".to_string(), "tet".to_string(), "soft".to_string()];
        bracket.comment = "Edit resolution or Young's modulus in the Model & Tet tab.".to_string();
        doc.nodes.push(bracket);
    }

    doc
}

fn water_and_thin() -> SceneDoc {
    let mut doc = SceneDoc {
        name: "Water & Thin Soft Sheet".to_string(),
        description:
            "PBF fluid particle block crashing beside a cuttable thin deformable jelly sheet."
                .to_string(),
        tags: vec![
            "fluid".to_string(),
            "soft-body".to_string(),
            "cutting".to_string(),
        ],
        ..SceneDoc::default()
    };
    doc.sim.solver = "soft-step".to_string();
    doc.sim.soft_solver = "vbd".to_string();
    doc.sim.substeps = 4;
    doc.sim.iterations = 6;
    add_ground(&mut doc, 0.45);

    let water_id = doc.next_id();
    let mut water = SceneNode::new(
        water_id,
        "Splash Water",
        NodeKind::Water {
            count: [6, 5, 4],
            spacing: 0.2,
            density: 1000.0,
        },
    );
    water.position = [-1.1, 1.3, 0.0];
    water.color = "#38bdf8".to_string();
    water.role = "fluid-emitter".to_string();
    water.comment = "Fluid particle block (PBF/SPH). Try adding more water!".to_string();
    doc.nodes.push(water);

    let thin_id = doc.next_id();
    let mut thin = SceneNode::new(
        thin_id,
        "Cuttable Thin Sheet",
        NodeKind::Thin {
            cols: 5,
            rows: 4,
            spacing: 0.32,
            young: 22_000.0,
        },
    );
    thin.position = [1.3, 1.75, 0.0];
    thin.color = "#f472b6".to_string();
    thin.role = "cuttable-sheet".to_string();
    thin.comment = "Switch to Cut tool and drag across this thin jelly sheet!".to_string();
    doc.nodes.push(thin);

    let ball_id = doc.next_id();
    let mut ball = SceneNode::new(ball_id, "Drop Ball", NodeKind::Sphere { radius: 0.38 });
    ball.position = [1.2, 3.0, 0.0];
    ball.color = "#f5a65b".to_string();
    ball.physics.mass = 2.0;
    ball.physics.restitution = 0.4;
    doc.nodes.push(ball);

    doc
}

fn springs_and_rods() -> SceneDoc {
    let mut doc = SceneDoc {
        name: "2D Springs & Rods".to_string(),
        description:
            "Cuttable Hookean spring, articulated capsule rod chain, and thin 2D jelly ribbon."
                .to_string(),
        tags: vec![
            "2d".to_string(),
            "springs".to_string(),
            "rods".to_string(),
            "cutting".to_string(),
        ],
        mode: "2d".to_string(),
        ..SceneDoc::default()
    };
    doc.sim.dim2 = true;
    doc.sim.solver = "xpbd".to_string();
    doc.sim.substeps = 8;
    doc.sim.iterations = 6;
    add_ground(&mut doc, 0.5);

    let sp_id = doc.next_id();
    let mut spring = SceneNode::new(
        sp_id,
        "Bouncy Spring",
        NodeKind::Spring {
            rest_length: 1.5,
            stiffness: 42.0,
            damping: 0.9,
            bob_radius: 0.32,
        },
    );
    spring.position = [-1.6, 3.2, 0.0];
    spring.color = "#52c4a0".to_string();
    spring.role = "spring".to_string();
    spring.physics.mass = 2.0;
    spring.comment = "Use Cut tool across the coil to snap the spring!".to_string();
    doc.nodes.push(spring);

    let rod_id = doc.next_id();
    let mut rod = SceneNode::new(
        rod_id,
        "Flexible Rod",
        NodeKind::Rod {
            segments: 6,
            length: 2.3,
            radius: 0.1,
        },
    );
    rod.position = [0.6, 3.3, 0.0];
    rod.color = "#f5a65b".to_string();
    rod.role = "rod".to_string();
    rod.comment = "Linked capsule chain; drag Cut tool through any link to break it.".to_string();
    doc.nodes.push(rod);

    let thin_id = doc.next_id();
    let mut thin = SceneNode::new(
        thin_id,
        "Thin Ribbon",
        NodeKind::Thin {
            cols: 4,
            rows: 3,
            spacing: 0.3,
            young: 18_000.0,
        },
    );
    thin.position = [2.2, 2.0, 0.0];
    thin.color = "#9f7aea".to_string();
    thin.role = "cuttable-sheet".to_string();
    thin.comment = "2D soft deformable slab you can slice live.".to_string();
    doc.nodes.push(thin);

    doc
}

fn box_stack() -> SceneDoc {
    let mut doc = SceneDoc {
        name: "Box Stack".to_string(),
        description: "5-layer pyramid of rigid boxes struck by a heavy sphere solved with AVBD."
            .to_string(),
        tags: vec![
            "stacking".to_string(),
            "avbd".to_string(),
            "impact".to_string(),
        ],
        ..SceneDoc::default()
    };
    doc.sim.solver = "avbd".to_string();
    doc.sim.substeps = 6;
    doc.sim.iterations = 6;
    add_ground(&mut doc, 0.75);

    let stack_group_id = doc.next_id();
    let mut group = SceneNode::new(stack_group_id, "Pyramid Stack", NodeKind::Group);
    group.role = "assembly".to_string();
    group.physics.dynamic = false;
    group.comment = "Container group for the 15-box target pyramid.".to_string();
    doc.nodes.push(group);

    let colors = [
        "#f47272", "#fb9f5c", "#facc56", "#4cc3a1", "#5a9cf5", "#9f7aea",
    ];
    for layer in 0..5 {
        let count = 5 - layer;
        for col in 0..count {
            let id = doc.next_id();
            let mut node = SceneNode::new(
                id,
                format!("Box {layer}-{col}"),
                NodeKind::Box {
                    half: [0.34, 0.34, 0.34],
                },
            );
            node.parent = Some(stack_group_id);
            let x = (col as f32 - 0.5 * (count as f32 - 1.0)) * 0.72;
            let y = 0.35 + layer as f32 * 0.7;
            node.position = [x, y, 0.0];
            node.color = colors[(layer + col) % colors.len()].to_string();
            node.role = "brick".to_string();
            node.physics.mass = 1.2 + layer as f32 * 0.2;
            node.physics.friction = 0.7;
            node.physics.restitution = 0.05;
            doc.nodes.push(node);
        }
    }

    let striker_id = doc.next_id();
    let mut striker = SceneNode::new(striker_id, "Heavy Ball", NodeKind::Sphere { radius: 0.48 });
    striker.position = [-3.6, 1.5, 0.0];
    striker.color = "#3b4252".to_string();
    striker.role = "projectile".to_string();
    striker.physics.mass = 8.0;
    striker.physics.friction = 0.4;
    striker.physics.restitution = 0.3;
    striker.physics.velocity = [6.2, 0.4, 0.0];
    doc.nodes.push(striker);

    doc
}

fn robot_arm() -> SceneDoc {
    let mut doc = SceneDoc {
        name: "URDF Robot Arm".to_string(),
        description: "Stiff PD-stabilized 4-link URDF robot arm following an editable 3D pick-and-place waypoint path.".to_string(),
        tags: vec!["urdf".to_string(), "robotics".to_string(), "kinematics".to_string(), "path".to_string()],
        ..SceneDoc::default()
    };
    doc.sim.solver = "xpbd".to_string();
    doc.sim.substeps = 8;
    doc.sim.iterations = 6;
    doc.robot_control.stiff_pd = true;
    doc.robot_control.kinematic_path = true;
    doc.robot_control.path_speed = 0.65;
    doc.robot_control.waypoints = vec![
        [0.85, 0.95, 0.0],
        [0.62, 1.48, 0.25],
        [0.18, 1.32, 0.45],
        [0.72, 0.72, -0.25],
    ];
    add_ground(&mut doc, 0.65);
    let _ = import_urdf(&mut doc, SAMPLE_URDF, [0.0, 0.0, 0.0]);
    add_studio_light_and_camera(
        &mut doc,
        [2.0, 3.2, 2.0],
        "#fff7e6",
        [2.8, 1.8, 3.2],
        [0.25, 0.75, 0.0],
    );
    doc
}

fn add_studio_light_and_camera(
    doc: &mut SceneDoc,
    light_pos: [f32; 3],
    light_color: &str,
    cam_pos: [f32; 3],
    cam_target: [f32; 3],
) {
    let lid = doc.next_id();
    let mut light = SceneNode::new(
        lid,
        "Key Light",
        NodeKind::Light {
            kind: "point".to_string(),
            intensity: 1.65,
            range: 18.0,
        },
    );
    light.position = light_pos;
    light.color = light_color.to_string();
    light.physics.dynamic = false;
    light.role = "light".to_string();
    light.comment =
        "Placeable studio key light used in viewport and offline Mist render.".to_string();
    doc.nodes.push(light);

    let cid = doc.next_id();
    let mut cam = SceneNode::new(
        cid,
        "Studio Camera",
        NodeKind::Camera {
            fov_deg: 45.0,
            target: cam_target,
            active: true,
        },
    );
    cam.position = cam_pos;
    cam.color = "#38bdf8".to_string();
    cam.physics.dynamic = false;
    cam.role = "camera".to_string();
    cam.comment = "Placeable camera; click Look Through Camera in the Object tab.".to_string();
    doc.nodes.push(cam);
}

fn playground_2d() -> SceneDoc {
    let mut doc = SceneDoc {
        name: "2D Drag & Friction Lab".to_string(),
        description: "True 2D XY-plane physics scene with live Drag constraint, asymmetric friction slider, bouncy ramp, and draggable block stack.".to_string(),
        tags: vec!["2d".to_string(), "drag".to_string(), "asymmetric-friction".to_string()],
        mode: "2d".to_string(),
        ..SceneDoc::default()
    };
    doc.sim.dim2 = true;
    doc.sim.solver = "pbd".to_string();
    doc.sim.substeps = 10;
    doc.sim.iterations = 6;
    doc.sim.asymmetric_friction = false;
    add_ground(&mut doc, 0.55);

    let slider_id = doc.next_id();
    let mut slider = SceneNode::new(
        slider_id,
        "Ratchet Slider",
        NodeKind::Box {
            half: [0.46, 0.25, 0.35],
        },
    );
    slider.position = [-2.1, 0.55, 0.0];
    slider.color = "#f97316".to_string();
    slider.texture = "wood".to_string();
    slider.physics.mass = 1.8;
    slider.physics.velocity = [3.6, 0.0, 0.0];
    slider.physics.asymmetric_friction = true;
    slider.physics.mu_forward = 0.08;
    slider.physics.mu_backward = 0.92;
    slider.role = "asymmetric-slider".to_string();
    slider.comment =
        "Slides easily forward (+X, mu=0.08) and grips hard backward (-X, mu=0.92).".to_string();
    doc.nodes.push(slider);

    for layer in 0..3 {
        let id = doc.next_id();
        let mut bx = SceneNode::new(
            id,
            format!("Drag Block {}", layer + 1),
            NodeKind::Box {
                half: [0.34, 0.34, 0.34],
            },
        );
        bx.position = [1.4, 0.38 + layer as f32 * 0.72, 0.0];
        bx.color = ["#6366f1", "#14b8a6", "#ec4899"][layer].to_string();
        bx.texture = ["checker", "grid", "brick"][layer].to_string();
        bx.physics.mass = 1.2;
        bx.physics.friction = 0.65;
        bx.comment = "Switch to Drag 2D tool and grab this block live!".to_string();
        doc.nodes.push(bx);
    }

    let sp_id = doc.next_id();
    let mut sp = SceneNode::new(
        sp_id,
        "Pendulum Spring",
        NodeKind::Spring {
            rest_length: 1.35,
            stiffness: 38.0,
            damping: 0.7,
            bob_radius: 0.3,
        },
    );
    sp.position = [-0.4, 3.3, 0.0];
    sp.color = "#10b981".to_string();
    sp.physics.mass = 1.6;
    doc.nodes.push(sp);
    doc
}

fn stick_figure_preset() -> SceneDoc {
    let mut doc = SceneDoc {
        name: "Muscle Stick Figure".to_string(),
        description: "Articulated stick figure with active arm and leg muscle drivers plus studio lighting and camera.".to_string(),
        tags: vec!["stick-figure".to_string(), "muscles".to_string(), "articulated".to_string()],
        ..SceneDoc::default()
    };
    doc.sim.solver = "xpbd".to_string();
    doc.sim.substeps = 8;
    doc.sim.iterations = 6;
    add_ground(&mut doc, 0.65);

    let fid = doc.next_id();
    let mut fig = SceneNode::new(
        fid,
        "Muscle Runner",
        NodeKind::StickFigure {
            muscle_arm: 0.55,
            muscle_leg: 0.25,
            stiffness: 42.0,
        },
    );
    fig.position = [0.0, 1.35, 0.0];
    fig.color = "#06b6d4".to_string();
    fig.texture = "grid".to_string();
    fig.role = "stick-figure".to_string();
    fig.comment = "Adjust Arm Muscle, Leg Muscle, and Stiffness in the Object tab.".to_string();
    doc.nodes.push(fig);

    add_studio_light_and_camera(
        &mut doc,
        [2.2, 3.8, 2.5],
        "#fef3c7",
        [3.6, 2.1, 4.6],
        [0.0, 1.15, 0.0],
    );
    doc
}

fn voxel_booleans() -> SceneDoc {
    let mut doc = SceneDoc {
        name: "Voxel CSG Booleans".to_string(),
        description: "Fast 16x16x16 voxel boolean solids with smoothing. Select a solid and click Convert to Soft Tet to simulate it as FEM jelly.".to_string(),
        tags: vec!["voxels".to_string(), "csg".to_string(), "boolean".to_string(), "tetrahedralization".to_string()],
        ..SceneDoc::default()
    };
    doc.sim.solver = "soft-step".to_string();
    doc.sim.substeps = 4;
    doc.sim.iterations = 6;
    add_ground(&mut doc, 0.55);

    let id_sub = doc.next_id();
    let mut carved = SceneNode::new(
        id_sub,
        "Carved Cube (A-B)",
        NodeKind::VoxelCsg {
            op: "subtract".to_string(),
            shape_a: "box".to_string(),
            shape_b: "sphere".to_string(),
            smooth_passes: 0,
            voxel_size: 0.09,
        },
    );
    carved.position = [-1.05, 1.25, 0.0];
    carved.color = "#8b5cf6".to_string();
    carved.texture = "grid".to_string();
    carved.role = "voxel-csg".to_string();
    carved.comment =
        "Boolean subtract (box minus sphere); try smoothing or converting to Soft Tet.".to_string();
    doc.nodes.push(carved);

    let id_union = doc.next_id();
    let mut fused = SceneNode::new(
        id_union,
        "Smoothed Union",
        NodeKind::VoxelCsg {
            op: "union".to_string(),
            shape_a: "torus".to_string(),
            shape_b: "cylinder".to_string(),
            smooth_passes: 1,
            voxel_size: 0.09,
        },
    );
    fused.position = [1.05, 1.4, 0.0];
    fused.color = "#14b8a6".to_string();
    fused.texture = "noise".to_string();
    fused.role = "voxel-csg".to_string();
    fused.comment =
        "Smoothed boolean union (torus plus cylinder) built with algorithms::shapes::fast_voxels."
            .to_string();
    doc.nodes.push(fused);

    add_studio_light_and_camera(
        &mut doc,
        [2.5, 4.0, 2.8],
        "#fff5e1",
        [4.2, 2.5, 5.2],
        [0.0, 0.9, 0.0],
    );
    doc
}

fn usd_stage() -> SceneDoc {
    let mut doc = SceneDoc {
        name: "USD Stage".to_string(),
        description: "Imported ASCII USDA stage with nested Xform hierarchy, physics materials, and a custom mesh.".to_string(),
        tags: vec!["usd".to_string(), "usda".to_string(), "hierarchy".to_string()],
        ..SceneDoc::default()
    };
    doc.sim.solver = "soft-step".to_string();
    add_ground(&mut doc, 0.55);
    let _ = import_usda(&mut doc, SAMPLE_USDA, [0.0, 0.0, 0.0]);
    doc
}

fn sandbox() -> SceneDoc {
    let mut doc = SceneDoc {
        name: "Empty Sandbox".to_string(),
        description:
            "Minimal workspace with a ground plane and starter cube for building custom scenes."
                .to_string(),
        tags: vec!["sandbox".to_string()],
        ..SceneDoc::default()
    };
    add_ground(&mut doc, 0.5);
    let id = doc.next_id();
    let mut cube = SceneNode::new(
        id,
        "Starter Cube",
        NodeKind::Box {
            half: [0.45, 0.45, 0.45],
        },
    );
    cube.position = [0.0, 1.4, 0.0];
    cube.color = "#5b8def".to_string();
    cube.role = "starter-box".to_string();
    cube.physics.mass = 1.5;
    cube.comment =
        "Use + Add in the tree or the Model & Tet tab to load STL/OBJ or built-in models."
            .to_string();
    doc.nodes.push(cube);
    doc
}
