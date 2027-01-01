import { controls, h } from "./ui.js";

// Keep preferences across rebuilds. Only touch a subsystem when its inputs change.
export function worldControls(root, rebuild) {
  let world;
  let parts;
  let pending = 0;
  const playback = controls(root);
  const speed = playback.select("Speed", [["1", "Normal"], ["0.25", "¼ speed"], ["0", "Paused"]], "1", () => { pending = 0; });
  playback.button("Step", () => {
    speed.value = "0";
    pending++;
  });
  playback.button("Start again", rebuild);
  const contacts = playback.toggle("Show contacts", false);
  const gravity = playback.slider("Gravity (m/s²)", { min: 0, max: 20, step: 0.01, value: 9.81 }, applyGravity);

  const methods = controls(root);
  const rigid = methods.select("Rigid bodies", [["soft-step", "Soft step"], ["xpbd", "XPBD"], ["avbd", "AVBD"]], "soft-step", applyMethods);
  const soft = methods.select("Soft bodies", [["vbd", "VBD"], ["xpbd", "XPBD"], ["neural", "Neural (NeDO)"]], "vbd", applyMethods);
  const joints = methods.select("Ball joints", [["direct", "Direct"], ["pgs", "PGS"], ["cg", "CG"]], "direct", applyMethods);
  const substeps = methods.slider("Substeps", { min: 1, max: 12, value: 4 }, applyBudget);
  const iterations = methods.slider("Iterations", { min: 1, max: 32, value: 2 }, applyBudget);
  const budgets = new Map();
  let active;
  let neural = false;

  const details = h("details", {}, h("summary", {}, "Materials and motion"));
  root.append(details);
  const materials = controls(details);
  const friction = materials.slider("Friction", { min: 0, max: 2, step: 0.05, value: 1 }, applyMaterial);
  const bounce = materials.slider("Restitution", { min: 0, max: 1, step: 0.05, value: 0 }, applyMaterial);
  const sleep = materials.toggle("Allow sleep", true, (on) => world.setSleeping(on));
  const damping = materials.slider("Soft damping", { min: 0, max: 5, step: 0.1, value: 0 }, applyDamping);
  const motor = materials.slider("Motor (rad/s)", { min: -6, max: 6, step: 0.1, value: 2.5 }, applyMotor);
  const liquids = [
    ["plain", "Water (basic)", 1000], ["oil", "Oil", 915], ["honey", "Honey", 1420],
    ["ketchup", "Ketchup", 1150], ["starch", "Starch", 1250], ["lava", "Lava", 2600],
  ];
  const liquid = materials.select("Liquid (restarts scene)", liquids, "plain", rebuild);
  const cooling = materials.slider("Lava cooling", { min: 0, max: 2, step: 0.05, value: 0.3 }, applyCooling);

  function applyGravity() {
    world.setGravity([0, -gravity.value, 0]);
  }

  function applyMethods() {
    world.solver = rigid.value;
    joints.disabled = !parts.ballJoints || rigid.value !== "soft-step";
    world.jointSolver = joints.disabled ? "direct" : joints.value;
    world.softSolver = parts.softBodies ? soft.value : "vbd";
    const useNeural = world.softSolver === "neural";
    if (active && !neural) budgets.set(active, [substeps.value, iterations.value]);
    active = rigid.value;
    neural = useNeural;
    // The Rust solver setter supplies each method's default budget.
    const normal = budgets.get(active) ?? [world.substeps, world.iterations];
    [substeps.value, iterations.value] = neural ? [2, 8] : normal;
    substeps.input.disabled = iterations.input.disabled = neural;
    applyBudget();
  }

  function applyBudget() {
    world.substeps = substeps.value;
    world.iterations = iterations.value;
  }

  function applyMaterial() {
    for (let i = 0; i < world.bodyCount; i++) world.setMaterial(i, friction.value, bounce.value);
  }

  function applyDamping() {
    for (let i = 0; i < (parts.softBodies ?? 0); i++) world.setSoftDamping(i, damping.value);
  }

  function applyMotor() {
    if (parts.motor != null) world.setMotorSpeed(parts.motor, motor.value);
  }

  function applyCooling() {
    if (!cooling.input.disabled) {
      for (let i = 0; i < parts.fluids; i++) world.setCooling(i, cooling.value);
    }
  }

  return {
    get density() { return liquids.find(([id]) => id === liquid.value)[2]; },
    get showContacts() { return contacts.checked; },
    bind(next, scene) {
      world = next;
      parts = scene;
      pending = 0;
      soft.disabled = damping.input.disabled = !parts.softBodies;
      motor.input.disabled = parts.motor == null;
      liquid.disabled = !parts.fluids;
      cooling.input.disabled = !parts.fluids || liquid.value !== "lava";
      if (parts.fluids && liquid.value !== "plain") {
        for (let i = 0; i < parts.fluids; i++) world.fillFluid(i, liquid.value);
      }
      applyMethods();
      applyGravity();
      world.setSleeping(sleep.checked);
      applyMaterial();
      applyDamping();
      applyMotor();
      applyCooling();
    },
    advance(dt, beforeStep) {
      if (pending > 0) {
        pending--;
        beforeStep?.();
        world.step(1 / 60);
        return 1;
      }
      if (speed.value === "0") return 0;
      beforeStep?.();
      return world.advance(dt * Number(speed.value));
    },
  };
}
