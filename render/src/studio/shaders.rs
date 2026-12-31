//! The WGSL modules, put together from the files in `shaders/studio`.

const VIEW: &str = include_str!("../../shaders/studio/view.wgsl");
const LIGHT: &str = include_str!("../../shaders/studio/light.wgsl");
const MESH: &str = include_str!("../../shaders/studio/mesh.wgsl");
const MESH_LIGHT: &str = include_str!("../../shaders/studio/mesh_light.wgsl");
const BALL: &str = include_str!("../../shaders/studio/ball.wgsl");
const BALL_LIGHT: &str = include_str!("../../shaders/studio/ball_light.wgsl");
const STYLE: &str = include_str!("../../shaders/studio/style.wgsl");
const SKY: &str = include_str!("../../shaders/studio/sky.wgsl");
const FLUID: &str = include_str!("../../shaders/studio/fluid.wgsl");
const FLUID_LIGHT: &str = include_str!("../../shaders/studio/fluid_light.wgsl");
const VOLUME: &str = include_str!("../../shaders/studio/volume.wgsl");
const ENVIRONMENT: &str = include_str!("../../shaders/studio/environment.wgsl");
const OCCLUSION: &str = include_str!("../../shaders/studio/occlusion.wgsl");
const PRESENT: &str = include_str!("../../shaders/studio/present.wgsl");
const OVERLAY: &str = include_str!("../../shaders/studio/overlay.wgsl");

/// All shader modules of the renderer with their names, for example to check them without a
/// graphics card.
#[must_use]
pub fn shader_modules() -> Vec<(&'static str, String)> {
    vec![
        ("shape", [VIEW, MESH, BALL].concat()),
        (
            "scene",
            [VIEW, LIGHT, STYLE, SKY, MESH, MESH_LIGHT, BALL, BALL_LIGHT].concat(),
        ),
        ("fluid", [VIEW, BALL, FLUID].concat()),
        (
            "fluid light",
            [VIEW, LIGHT, STYLE, BALL, BALL_LIGHT, FLUID_LIGHT].concat(),
        ),
        ("volume", [VIEW, LIGHT, VOLUME].concat()),
        ("environment", [VIEW, ENVIRONMENT].concat()),
        ("occlusion", [VIEW, OCCLUSION].concat()),
        ("present", [VIEW, PRESENT].concat()),
        ("overlay", [VIEW, OVERLAY].concat()),
    ]
}

/// The modules on the device.
pub(super) struct Modules {
    pub shape: wgpu::ShaderModule,
    pub scene: wgpu::ShaderModule,
    pub fluid: wgpu::ShaderModule,
    pub fluid_light: wgpu::ShaderModule,
    pub volume: wgpu::ShaderModule,
    pub environment: wgpu::ShaderModule,
    pub occlusion: wgpu::ShaderModule,
    pub present: wgpu::ShaderModule,
    pub overlay: wgpu::ShaderModule,
}

impl Modules {
    pub fn new(device: &wgpu::Device) -> Self {
        let mut modules = shader_modules().into_iter().map(|(name, source)| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(name),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        });
        let mut next = || modules.next().expect("one module per name");
        Self {
            shape: next(),
            scene: next(),
            fluid: next(),
            fluid_light: next(),
            volume: next(),
            environment: next(),
            occlusion: next(),
            present: next(),
            overlay: next(),
        }
    }
}
