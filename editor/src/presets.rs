//! Built-in scene presets and sample URDF / USD assets.

use crate::import::{import_urdf, import_usda};
use crate::scene::{GraphEdge, GraphVertex, NodeKind, SceneDoc, SceneNode};

/// Names of all built-in editor presets.
pub const PRESET_NAMES: &[&str] = &[
    "friction-ramp",
    "water-and-thin",
    "springs-and-rods",
    "graph-lab",
    "box-stack",
    "robot-arm",
    "usd-stage",
    "sandbox",
];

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

/// Populates a friendly 7-node weighted sample graph on the XY plane.
pub fn sample_graph(doc: &mut SceneDoc) {
    let verts = [
        (1, "A", -3.0, 1.2),
        (2, "B", -1.2, 2.4),
        (3, "C", -1.0, 0.1),
        (4, "D", 1.0, 2.5),
        (5, "E", 1.2, 0.4),
        (6, "F", 3.0, 1.6),
        (7, "G", 0.2, 1.4),
    ];
    doc.graph.nodes = verts
        .into_iter()
        .map(|(id, label, x, y)| GraphVertex {
            id,
            label: label.to_string(),
            x,
            y,
        })
        .collect();
    let edges = [
        (1, 2, 3.0),
        (1, 3, 2.0),
        (2, 7, 1.8),
        (3, 7, 1.6),
        (2, 4, 2.5),
        (3, 5, 3.2),
        (7, 4, 1.5),
        (7, 5, 1.4),
        (4, 6, 2.2),
        (5, 6, 2.6),
    ];
    doc.graph.edges = edges
        .into_iter()
        .map(|(from, to, weight)| GraphEdge { from, to, weight })
        .collect();
    doc.graph.algo = "dijkstra".to_string();
    doc.graph.start = 1;
    doc.graph.goal = 6;
}

/// Constructs a fresh [`SceneDoc`] for the named preset.
#[must_use]
pub fn preset_doc(name: &str) -> SceneDoc {
    match name {
        "water-and-thin" => water_and_thin(),
        "springs-and-rods" => springs_and_rods(),
        "graph-lab" => graph_lab(),
        "box-stack" => box_stack(),
        "robot-arm" => robot_arm(),
        "usd-stage" => usd_stage(),
        "sandbox" => sandbox(),
        _ => friction_ramp(),
    }
}

fn add_ground(doc: &mut SceneDoc, friction: f32) -> u32 {
    let id = doc.next_id();
    let mut floor = SceneNode::new(id, "Floor", NodeKind::Ground { y: 0.0 });
    floor.color = "#dfe6f0".to_string();
    floor.physics.dynamic = false;
    floor.physics.friction = friction;
    floor.physics.restitution = 0.1;
    doc.nodes.push(floor);
    id
}

fn friction_ramp() -> SceneDoc {
    let mut doc = SceneDoc {
        name: "Friction Ramp".to_string(),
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
            "Low friction: slides fast.",
        ),
        (
            "Wood Block",
            0.0,
            0.38,
            "#f5a65b",
            "Medium friction: steady slide.",
        ),
        (
            "Rubber Block",
            1.0,
            0.92,
            "#ef6b73",
            "High friction: grips the ramp.",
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
    ball.physics.mass = 1.2;
    ball.physics.friction = 0.6;
    ball.physics.restitution = 0.55;
    ball.comment = "Bouncy sphere comparing rolling vs sliding.".to_string();
    doc.nodes.push(ball);

    doc
}

fn water_and_thin() -> SceneDoc {
    let mut doc = SceneDoc {
        name: "Water & Thin Soft Sheet".to_string(),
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
    thin.comment = "2D soft deformable slab you can slice live.".to_string();
    doc.nodes.push(thin);

    doc
}

fn graph_lab() -> SceneDoc {
    let mut doc = SceneDoc {
        name: "2D Graph Lab".to_string(),
        mode: "2d".to_string(),
        ..SceneDoc::default()
    };
    doc.sim.dim2 = true;
    add_ground(&mut doc, 0.5);
    sample_graph(&mut doc);
    doc
}

fn box_stack() -> SceneDoc {
    let mut doc = SceneDoc {
        name: "Box Stack".to_string(),
        ..SceneDoc::default()
    };
    doc.sim.solver = "avbd".to_string();
    doc.sim.substeps = 6;
    doc.sim.iterations = 6;
    add_ground(&mut doc, 0.75);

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
            let x = (col as f32 - 0.5 * (count as f32 - 1.0)) * 0.72;
            let y = 0.35 + layer as f32 * 0.7;
            node.position = [x, y, 0.0];
            node.color = colors[(layer + col) % colors.len()].to_string();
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
        ..SceneDoc::default()
    };
    doc.sim.solver = "xpbd".to_string();
    doc.sim.substeps = 8;
    doc.sim.iterations = 6;
    add_ground(&mut doc, 0.65);
    let _ = import_urdf(&mut doc, SAMPLE_URDF, [0.0, 0.0, 0.0]);
    doc
}

fn usd_stage() -> SceneDoc {
    let mut doc = SceneDoc {
        name: "USD Stage".to_string(),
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
    cube.physics.mass = 1.5;
    cube.comment = "Click + Water, + Spring, + Rod, + Thin, or + Graph to build!".to_string();
    doc.nodes.push(cube);
    doc
}
