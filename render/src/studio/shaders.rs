//! The WGSL modules, put together from the files in `shaders/studio`.

const VIEW: &str = include_str!("../../shaders/studio/view.wgsl");
const LIGHT: &str = include_str!("../../shaders/studio/light.wgsl");
const MESH: &str = include_str!("../../shaders/studio/mesh.wgsl");
const MESH_LIGHT: &str = include_str!("../../shaders/studio/mesh_light.wgsl");
const BALL: &str = include_str!("../../shaders/studio/ball.wgsl");
const BALL_LIGHT: &str = include_str!("../../shaders/studio/ball_light.wgsl");
const BACKGROUND: &str = include_str!("../../shaders/studio/background.wgsl");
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
            [VIEW, LIGHT, MESH, MESH_LIGHT, BALL, BALL_LIGHT, BACKGROUND].concat(),
        ),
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
            environment: next(),
            occlusion: next(),
            present: next(),
            overlay: next(),
        }
    }
}
