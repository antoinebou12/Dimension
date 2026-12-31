# algorithms

Classic algorithms of engineering in plain Rust: no dependencies, no `unsafe`, and no framework to learn first. Data goes in and out as slices, vectors and small structs. Every algorithm has a page that shows how it works, step by step, with this code running behind the picture.

```toml
[dependencies]
algorithms = { git = "https://github.com/antoinebou12/Dimension" }
```

```rust
use algorithms::distributed::sha256;
use algorithms::networks::routing::{RoutingTable, parse_address};
use algorithms::structures::compression::{huffman, lz77};
use algorithms::structures::morton;

// A place in 2D as one number, so that near places are near in memory.
assert_eq!(morton::encode_2d(3, 5), 39);

// Repeated text first becomes "copy from there", and then common bytes get short codes.
let text = b"to be or not to be, that is the question, to be or not to be".as_slice();
let small = huffman::encode(&lz77::encode(text));
assert_eq!(lz77::decode(&huffman::decode(&small)?)?, text);

// The fingerprint that a blockchain is made of.
let fingerprint = sha256::hex(&sha256::digest(b"abc"));
assert!(fingerprint.starts_with("ba7816bf"));

// Where does a router send a packet? The longest prefix that fits wins.
let mut table = RoutingTable::new();
table.insert("10.0.0.0/8".parse()?, 1);
table.insert("10.1.0.0/16".parse()?, 2);
let (prefix, next_hop) = table.lookup(parse_address("10.1.2.3")?).expect("a prefix fits");
assert_eq!((prefix.to_string().as_str(), next_hop), ("10.1.0.0/16", 2));
# Ok::<(), Box<dyn std::error::Error>>(())
```

## What is inside

**Rendering** (`rendering`)

| Algorithm | Code | Page |
|---|---|---|
| Path tracing with direct light and Russian roulette | [`path_tracing`](src/rendering/path_tracing.rs) | [path-tracing](https://antoinebou12.github.io/Dimension/demos/path-tracing/) |
| Multiple importance sampling: two ways to find light, with a weight for each | [`mis`](src/rendering/path_tracing/mis.rs) | [mis](https://antoinebou12.github.io/Dimension/demos/mis/) |
| Photon mapping, also with a radius that shrinks | [`photon_mapping`](src/rendering/photon_mapping.rs) | [photon-mapping](https://antoinebou12.github.io/Dimension/demos/photon-mapping/) |
| Four ways to paint the same scene, in small steps | [`light_methods`](src/rendering/light_methods.rs) | [offline-rendering](https://antoinebou12.github.io/Dimension/demos/offline-rendering/) |
| Particles for real-time pictures: birth, forces, sorting, and pictures of puffs | [`particles`](src/rendering/particles.rs) | [particles](https://antoinebou12.github.io/Dimension/demos/particles/) |
| Styles of drawing: cartoon, pen strokes, printed dots, oil paint, large pixels | [`styles`](src/rendering/styles.rs) | [render-styles](https://antoinebou12.github.io/Dimension/demos/render-styles/) |
| Clouds: a cube of noise, and the light along a ray | [`clouds`](src/rendering/clouds.rs) | [clouds](https://antoinebou12.github.io/Dimension/demos/clouds/) |
| What light does in metal, glass, milk, marble, skin, soap film and clear coat | [`path_tracing/materials`](src/rendering/path_tracing/materials.rs) | [materials](https://antoinebou12.github.io/Dimension/demos/materials/) |
| Triangles, depth buffer, anti-aliasing, Bresenham lines | [`rasterizer`](src/rendering/rasterizer.rs), [`line`](src/rendering/line.rs) | [rasterizer](https://antoinebou12.github.io/Dimension/demos/rasterizer/) |
| Light from a picture of the sky: HDR files, computed skies, spherical harmonics, the sun, rays by brightness, curves from light to screen | [`sky`](src/rendering/sky.rs), [`tone`](src/rendering/tone.rs) | [hdr-lighting](https://antoinebou12.github.io/Dimension/demos/hdr-lighting/), [3D scenes](https://antoinebou12.github.io/Dimension/render/) |
| Path tracer for meshes: textures, metal, glass, coat, lamps, photon mapping, motion blur, denoiser | [`mesh_tracing`](src/rendering/mesh_tracing.rs) | [hdr-lighting](https://antoinebou12.github.io/Dimension/demos/hdr-lighting/) |
| Reflection on rough surfaces (GGX) | [`microfacet`](src/rendering/microfacet.rs) | [microfacet](https://antoinebou12.github.io/Dimension/demos/microfacet/) |
| 3D Gaussian splatting, and learning splats from a picture | [`gaussian_splatting`](src/rendering/gaussian_splatting.rs), [`splat_fitting`](src/rendering/splat_fitting.rs), [`splat_scene`](src/rendering/splat_scene.rs) | [gaussian-splatting](https://antoinebou12.github.io/Dimension/demos/gaussian-splatting/) |
| Work for a graphics card: groups, shared memory, sums in pairs | [`compute`](src/rendering/compute.rs) | [compute-shaders](https://antoinebou12.github.io/Dimension/demos/compute-shaders/) |
| Decals: pictures on any surface, projected or as clipped triangles | [`decals`](src/rendering/decals.rs) | [decals](https://antoinebou12.github.io/Dimension/demos/decals/) |
| One surface from the particles of a liquid: smooth distances with sharp borders | [`fluid_surface`](src/rendering/fluid_surface.rs) | [water-surface](https://antoinebou12.github.io/Dimension/demos/water-surface/) |
| Blue sky, red sun and clouds: air that scatters light once and many times | [`sky/air`](src/rendering/sky/air.rs), [`sky/clouds`](src/rendering/sky/clouds.rs) | [sky](https://antoinebou12.github.io/Dimension/demos/sky/) |
| Letters from pen strokes, and their distances in one texture | [`lettering`](src/rendering/lettering.rs) | [lettering](https://antoinebou12.github.io/Dimension/demos/lettering/) |
| Ink lines from color, distance and normals (Sobel, Roberts cross) | [`edge_shader`](src/rendering/edge_shader.rs) | [edge-shader](https://antoinebou12.github.io/Dimension/demos/edge-shader/) |
| A shader language: words, tree, and 128 pixels at a time | [`shader`](src/rendering/shader) | [shaders](https://antoinebou12.github.io/Dimension/demos/shaders/) |
| Tiles, mirrors, twists and warped clouds in a shader | [`shader`](src/rendering/shader) | [shader-patterns](https://antoinebou12.github.io/Dimension/demos/shader-patterns/) |

**Images** (`images`)

| Algorithm | Code | Page |
|---|---|---|
| JPEG encoder: DCT, quantization, Huffman codes | [`jpeg`](src/images/jpeg.rs) | [jpeg](https://antoinebou12.github.io/Dimension/demos/jpeg/) |
| Blur, median and the edge detector of Canny | [`filters`](src/images/filters.rs), [`edges`](src/images/edges.rs) | [edges](https://antoinebou12.github.io/Dimension/demos/edges/) |
| Perlin, simplex, cell and Gabor noise, in layers, and marble and wood from them | [`noise`](src/images/noise.rs) | [noise-kinds](https://antoinebou12.github.io/Dimension/demos/noise-kinds/) |
| Mountains worn down by rain | [`erosion`](src/images/erosion.rs) | [erosion](https://antoinebou12.github.io/Dimension/demos/erosion/) |
| Curl noise: swirls for smoke, also around a ball | [`curl_noise`](src/images/curl_noise.rs) | [curl-noise](https://antoinebou12.github.io/Dimension/demos/curl-noise/) |
| Blue noise: Poisson disk points, void-and-cluster tiles, dithering | [`blue_noise`](src/images/blue_noise.rs) | [blue-noise](https://antoinebou12.github.io/Dimension/demos/blue-noise/) |
| Dithering: error diffusion, ordered patterns and gradient noise | [`dithering`](src/images/dithering.rs) | [dithering](https://antoinebou12.github.io/Dimension/demos/dithering/) |
| Wave function collapse: tiles that fit, with choices taken back | [`tiles`](src/images/tiles.rs) | [wave-collapse](https://antoinebou12.github.io/Dimension/demos/wave-collapse/) |

**Shapes** (`shapes`)

| Algorithm | Code | Page |
|---|---|---|
| Modeling with distances: a tree of shapes, and its shader | [`field_modeling`](src/shapes/field_modeling.rs) | [sdf-modeling](https://antoinebou12.github.io/Dimension/demos/sdf-modeling/) |
| Elastic sculpting | [`kelvinlets`](src/shapes/kelvinlets.rs) | [kelvinlets](https://antoinebou12.github.io/Dimension/demos/kelvinlets/) |
| B-spline curves and surfaces with weights (Bézier, NURBS) | [`b_spline`](src/shapes/b_spline.rs) | [b-spline](https://antoinebou12.github.io/Dimension/demos/b-spline/) |
| Subdivision surfaces of Catmull and Clark, with sharp edges | [`subdivision`](src/shapes/subdivision.rs) | [subdivision](https://antoinebou12.github.io/Dimension/demos/subdivision/) |
| Delaunay triangles, Voronoi cells, and signs without rounding | [`delaunay`](src/shapes/delaunay.rs), [`predicates`](src/shapes/predicates.rs), points to try in [`scatter`](src/shapes/scatter.rs) | [delaunay](https://antoinebou12.github.io/Dimension/demos/delaunay/) |
| Slicers for 3D printers: layers of a mesh, then paths of a nozzle or pictures of light | [`slicing`](src/shapes/slicing/mod.rs), [`filament`](src/shapes/slicing/filament.rs), [`resin`](src/shapes/slicing/resin.rs) | [slicing](https://antoinebou12.github.io/Dimension/demos/slicing/), [resin-slicing](https://antoinebou12.github.io/Dimension/demos/resin-slicing/) |

**Sound** (`sound`)

| Algorithm | Code | Page |
|---|---|---|
| Sampling, aliasing, quantization, digital filters | [`sampling`](src/sound/sampling.rs), [`filters`](src/sound/filters.rs) | [filters](https://antoinebou12.github.io/Dimension/demos/filters/) |
| Wavelets of Haar and Daubechies, scalogram, and removing hiss | [`wavelet`](src/sound/wavelet.rs) | [sound-wavelet](https://antoinebou12.github.io/Dimension/demos/sound-wavelet/) |
| White, pink, brown, blue and violet noise, and their spectrum | [`noise_colors`](src/sound/noise_colors.rs) | [noise-colors](https://antoinebou12.github.io/Dimension/demos/noise-colors/) |

**Mechanics** (`mechanics`)

| Algorithm | Code | Page |
|---|---|---|
| Forces in the bars of a truss | [`truss`](src/mechanics/truss.rs) | [truss](https://antoinebou12.github.io/Dimension/demos/truss/) |
| Euler, leapfrog and Runge-Kutta | [`integrators`](src/mechanics/integrators.rs) | [integrators](https://antoinebou12.github.io/Dimension/demos/integrators/) |
| Four contacts that hold a body like all of them, and patches of contacts that push the same way | [`manifolds`](src/mechanics/manifolds.rs) | [contact-reduction](https://antoinebou12.github.io/Dimension/demos/contact-reduction/), [contact-clustering](https://antoinebou12.github.io/Dimension/demos/contact-clustering/) |
| Bodies that fall, stack and sleep in islands | [`pile`](src/mechanics/pile.rs), [`manifolds`](src/mechanics/manifolds.rs) | [islands](https://antoinebou12.github.io/Dimension/demos/islands/) |
| Implicit steps for stiff equations: BDF1, trapezoid rule and BDF2 | [`bdf2`](src/mechanics/bdf2.rs) | [bdf2](https://antoinebou12.github.io/Dimension/demos/bdf2/) |
| Friction: static, kinetic, with a direction, stick-slip, pucks that turn in place, and the heat they leave | [`friction`](src/mechanics/friction.rs), [`friction_heat`](src/mechanics/friction_heat.rs) | [friction](https://antoinebou12.github.io/Dimension/demos/friction/) |
| Which time steps are stable | [`stability`](src/mechanics/stability.rs) | [stability](https://antoinebou12.github.io/Dimension/demos/stability/) |
| Adhesion: tape that peels, a soft block, glue that slides | [`adhesion`](src/mechanics/adhesion.rs), [`sticky_block`](src/mechanics/sticky_block.rs) | [adhesion](https://antoinebou12.github.io/Dimension/demos/adhesion/) |
| Wear of two bodies, and material that sticks | [`wear`](src/mechanics/wear.rs) | [wear](https://antoinebou12.github.io/Dimension/demos/wear/) |
| Pairs that may touch, by sorting (sweep and prune) | [`sweep_prune`](src/mechanics/sweep_prune.rs) | [sweep-prune](https://antoinebou12.github.io/Dimension/demos/sweep-prune/) |
| Collisions between two steps of time (CCD) | [`ccd`](src/mechanics/ccd.rs) | [ccd](https://antoinebou12.github.io/Dimension/demos/ccd/) |
| Rolling, slipping and rolling friction | [`rolling`](src/mechanics/rolling.rs) | [rolling](https://antoinebou12.github.io/Dimension/demos/rolling/) |
| Wear at the peaks that really touch, and paint on them | [`micro_wear`](src/mechanics/micro_wear.rs) | [decal-wear](https://antoinebou12.github.io/Dimension/demos/decal-wear/) |
| Contact of rough surfaces (Hertz, Greenwood and Williamson) | [`rough_contact`](src/mechanics/rough_contact.rs) | [rough-contact](https://antoinebou12.github.io/Dimension/demos/rough-contact/) |
| Orbits, a flight to Mars, and three bodies | [`orbits`](src/mechanics/orbits.rs) | [orbits](https://antoinebou12.github.io/Dimension/demos/orbits/) |
| Vertex block descent (VBD) | [`vbd`](src/mechanics/vbd.rs) | [vbd](https://antoinebou12.github.io/Dimension/demos/vbd/) |
| Threads and cloth that never cross (offset geometric contact) | [`ogc`](src/mechanics/ogc.rs), [`ogc_3d`](src/mechanics/ogc_3d.rs) | [ogc](https://antoinebou12.github.io/Dimension/demos/ogc/) |
| A pad on a film of oil, in 2D and in 3D (Reynolds, Stribeck) | [`lubrication`](src/mechanics/lubrication.rs) | [lubrication](https://antoinebou12.github.io/Dimension/demos/lubrication/) |
| A shaft that turns in a hole with oil: the journal bearing | [`journal`](src/mechanics/journal.rs) | [lubrication](https://antoinebou12.github.io/Dimension/demos/lubrication/) |
| Balls on a floor with a map of its bounciness | [`restitution`](src/mechanics/restitution.rs) | [restitution](https://antoinebou12.github.io/Dimension/demos/restitution/) |
| Wind that pushes a flag and tips over boxes | [`wind`](src/mechanics/wind.rs) | [wind](https://antoinebou12.github.io/Dimension/demos/wind/) |
| Air around any shape on a grid, with drag, lift and a vortex street (CFD) | [`wind_tunnel`](src/simulation/wind_tunnel.rs) | [wind-tunnel](https://antoinebou12.github.io/Dimension/demos/wind-tunnel/) |
| A suction cup that leaks and opens from one side | [`suction_cup`](src/mechanics/suction_cup.rs) | [suction-cup](https://antoinebou12.github.io/Dimension/demos/suction-cup/) |
| Finite elements: a rubber bar out of triangles | [`fem`](src/mechanics/fem.rs) | [fem](https://antoinebou12.github.io/Dimension/demos/fem/) |
| Grains in a funnel (discrete element method) | [`dem`](src/mechanics/dem.rs) | [dem](https://antoinebou12.github.io/Dimension/demos/dem/) |
| Grains in 3D: heaps, an hourglass and a shaken box | [`dem_3d`](src/mechanics/dem_3d.rs) | [dem-3d](https://antoinebou12.github.io/Dimension/demos/dem-3d/) |
| Muscles on a skeleton: an arm that lifts weights, a soft muscle that bulges, and slanted fibers | [`muscle`](src/mechanics/muscle.rs), [`arm`](src/mechanics/muscle/arm.rs), [`flesh`](src/mechanics/muscle/flesh.rs), [`pennate`](src/mechanics/muscle/pennate.rs) | [muscles](https://antoinebou12.github.io/Dimension/demos/muscles/) |
| Muscles with elastic tendons: a biceps against a triceps in space, and how they get tired | [`tendon`](src/mechanics/muscle/tendon.rs), [`elbow`](src/mechanics/muscle/elbow.rs), [`fatigue`](src/mechanics/muscle/fatigue.rs) | [muscle-tendon](https://antoinebou12.github.io/Dimension/demos/muscle-tendon/) |
| Constraints of rigid bodies: joints, contacts with friction, rounds and the exact forces | [`constraints`](src/mechanics/constraints.rs) | [constraints](https://antoinebou12.github.io/Dimension/demos/constraints/) |
| Size of grains: mixtures, packing, flow out of a hole and the price | [`grain_size`](src/mechanics/grain_size.rs) | [grain-size](https://antoinebou12.github.io/Dimension/demos/grain-size/) |

**Simulation** (`simulation`)

| Algorithm | Code | Page |
|---|---|---|
| Springs and masses | [`springs`](src/simulation/springs.rs) | [springs](https://antoinebou12.github.io/Dimension/demos/springs/) |
| Damping that stops a wobble but not the flight: drag, between neighbors (Laplacian), along springs | [`damping`](src/simulation/damping.rs) | [damping](https://antoinebou12.github.io/Dimension/demos/damping/) |
| Cloth with self-collision, and Verlet cloth | [`cloth`](src/simulation/cloth.rs), [`hash_grid`](src/simulation/hash_grid.rs), [`verlet`](src/simulation/verlet.rs) | [cloth](https://antoinebou12.github.io/Dimension/demos/cloth/) |
| A heavy ball on cloth that pushes back (two-way coupling) | [`trampoline`](src/simulation/trampoline.rs) | [trampoline](https://antoinebou12.github.io/Dimension/demos/trampoline/) |
| Balloons: gas in a skin of rubber (neo-Hookean) | [`balloon`](src/simulation/balloon.rs) | [balloon](https://antoinebou12.github.io/Dimension/demos/balloon/) |
| Tearing and plastic threads | [`tearing`](src/simulation/tearing.rs) | [tearing](https://antoinebou12.github.io/Dimension/demos/tearing/) |
| Water that soaks into cloth | [`wet_cloth`](src/simulation/wet_cloth.rs) | [wet-cloth](https://antoinebou12.github.io/Dimension/demos/wet-cloth/) |
| Joints: ten kinds, gears, a machine and a puppet | [`joints`](src/simulation/joints.rs), [`gears`](src/simulation/joints/gears.rs), [`collision`](src/simulation/joints/collision.rs) | [joints](https://antoinebou12.github.io/Dimension/demos/joints/) |
| Ropes and capsules that feel themselves | [`rope`](src/simulation/rope.rs), [`capsules`](src/simulation/capsules.rs) | [self-collision](https://antoinebou12.github.io/Dimension/demos/self-collision/) |
| Rods that bend and twist (Cosserat) | [`rod`](src/simulation/rod.rs) | [rods](https://antoinebou12.github.io/Dimension/demos/rods/) |
| Thin shells: sheets that resist bending | [`shell`](src/simulation/shell.rs) | [shells](https://antoinebou12.github.io/Dimension/demos/shells/) |
| Metal that stays bent (von Mises): a tube under a press, and balls that hit cans | [`shell`](src/simulation/shell.rs), [`impact`](src/simulation/impact.rs), [`rigid_body`](src/mechanics/rigid_body.rs) | [metal](https://antoinebou12.github.io/Dimension/demos/metal/) |
| The tip of a crack: opening, sliding, tearing, and the energy of Griffith | [`modes`](src/mechanics/fracture/modes.rs) | [fracture](https://antoinebou12.github.io/Dimension/demos/fracture/#modes) |
| Cracks in glass, wood and brick walls, spring by spring | [`patterns`](src/mechanics/fracture/patterns.rs) | [fracture](https://antoinebou12.github.io/Dimension/demos/fracture/#patterns) |
| Things that break: glued pieces with a price for each crack, a testing machine and Mohr's circle | [`fracture`](src/mechanics/fracture.rs), [`pieces`](src/mechanics/fracture/pieces.rs), [`crash`](src/mechanics/fracture/crash.rs), [`testing`](src/mechanics/fracture/testing.rs) | [fracture](https://antoinebou12.github.io/Dimension/demos/fracture/) |
| Skin on a skeleton: linear blending, and eight ways on the same arm | [`skinning`](src/simulation/skinning.rs), [`skinning/arm`](src/simulation/skinning/arm.rs) | [skinning](https://antoinebou12.github.io/Dimension/demos/skinning/) |
| Skin that moves on circles, with and without a bulge | [`DualQuaternion`](src/simulation/skinning.rs) | [dual-quaternions](https://antoinebou12.github.io/Dimension/demos/dual-quaternions/) |
| Skin with a center of rotation for each point | [`centers`](src/simulation/skinning/centers.rs) | [rotation-centers](https://antoinebou12.github.io/Dimension/demos/rotation-centers/) |
| Skin that is smoothed and gets its details back, also prepared in advance | [`mush`](src/simulation/skinning/mush.rs) | [delta-mush](https://antoinebou12.github.io/Dimension/demos/delta-mush/) |
| Skin with one rule for the twist and one for the bend, and a helper bone | [`twist`](src/simulation/skinning/twist.rs), [`rig`](src/simulation/skinning/rig.rs) | [twist-bend](https://antoinebou12.github.io/Dimension/demos/twist-bend/) |
| Soft flesh between bone and skin | [`flesh`](src/simulation/flesh.rs) | [soft-skin](https://antoinebou12.github.io/Dimension/demos/soft-skin/) |
| One beam with points, a grid, energies and constraints | [`methods`](src/simulation/methods.rs), [`points`](src/simulation/methods/points.rs), [`hybrid`](src/simulation/methods/hybrid.rs), [`energy`](src/simulation/methods/energy.rs), [`constraints`](src/simulation/methods/constraints.rs) | [simulation-methods](https://antoinebou12.github.io/Dimension/demos/simulation-methods/) |
| Sand as a map of heights, with heaps, tracks and a rake | [`sand_map`](src/simulation/sand_map.rs) | [sand-height-map](https://antoinebou12.github.io/Dimension/demos/sand-height-map/) |
| Mud from dry sand to slurry: yield stress, viscosity, slopes, wheels and boots | [`mud`](src/simulation/mud.rs), [`mud_map`](src/simulation/mud_map.rs) | [mud](https://antoinebou12.github.io/Dimension/demos/mud/) |
| Water as a height field | [`height_field`](src/simulation/height_field.rs) | [height-field](https://antoinebou12.github.io/Dimension/demos/height-field/) |
| Shallow water: dam breaks, floods and tsunamis (finite volumes) | [`shallow_water`](src/simulation/shallow_water.rs) | [shallow-water](https://antoinebou12.github.io/Dimension/demos/shallow-water/) |
| Burning wood in 2D and 3D | [`burning`](src/simulation/burning.rs) | [burning-wood](https://antoinebou12.github.io/Dimension/demos/burning-wood/) |
| Wildfire | [`wildfire`](src/simulation/wildfire.rs) | [wildfire](https://antoinebou12.github.io/Dimension/demos/wildfire/) |
| Clouds and rain | [`weather`](src/simulation/weather.rs) | [weather](https://antoinebou12.github.io/Dimension/demos/weather/) |
| Stable fluids: smoke on a grid | [`stable_fluids`](src/simulation/stable_fluids.rs) | [stable-fluids](https://antoinebou12.github.io/Dimension/demos/stable-fluids/) |
| Covector fluids | [`stable_fluids`](src/simulation/stable_fluids.rs) | [covector-fluids](https://antoinebou12.github.io/Dimension/demos/covector-fluids/) |
| Smoothing kernels and particle water | [`kernels`](src/simulation/kernels.rs), [`particle_fluid`](src/simulation/particle_fluid.rs) | [kernels](https://antoinebou12.github.io/Dimension/demos/kernels/) |
| Water that is not squeezed: plain SPH, and the pressure solvers IISPH and DFSPH | [`sph`](src/simulation/sph.rs), [`iisph`](src/simulation/iisph.rs), [`dfsph`](src/simulation/dfsph.rs) | [firm-water](https://antoinebou12.github.io/Dimension/demos/firm-water/) |
| FLIP: water from particles and a grid | [`flip`](src/simulation/flip.rs) | [flip](https://antoinebou12.github.io/Dimension/demos/flip/) |
| Jelly, snow, sand, paste and water with the material point method (MPM) | [`mpm`](src/simulation/mpm.rs) | [mpm](https://antoinebou12.github.io/Dimension/demos/mpm/) |
| The same in 3D, with hard balls that sink, float or bounce | [`mpm3`](src/simulation/mpm3.rs) | [mpm](https://antoinebou12.github.io/Dimension/demos/mpm/) |
| Flow of thick liquids in layers, and balls that sink | [`viscosity`](src/simulation/viscosity.rs) | [viscosity](https://antoinebou12.github.io/Dimension/demos/viscosity/) |
| Clothes sewn from flat pieces, with a constant matrix and conjugate gradients | [`garment`](src/simulation/garment.rs), [`pattern`](src/simulation/garment/pattern.rs), [`form`](src/simulation/garment/form.rs) | [sewn-clothes](https://antoinebou12.github.io/Dimension/demos/sewn-clothes/) |
| Drops and thin tubes: lattice Boltzmann with surface tension | [`drops`](src/simulation/drops.rs) | [drops](https://antoinebou12.github.io/Dimension/demos/drops/) |
| Worlds of cells: falling sand, and the Game of Life | [`cellular`](src/simulation/cellular.rs) | [falling-sand](https://antoinebou12.github.io/Dimension/demos/falling-sand/), [game-of-life](https://antoinebou12.github.io/Dimension/demos/game-of-life/) |

**Fields and waves** (`fields`)

| Algorithm | Code | Page |
|---|---|---|
| Lightning | [`lightning`](src/fields/lightning.rs) | [lightning](https://antoinebou12.github.io/Dimension/demos/lightning/) |
| Electric field of point charges | [`electric`](src/fields/electric.rs), [`lines`](src/fields/lines.rs) | [electric-field](https://antoinebou12.github.io/Dimension/demos/electric-field/) |
| Magnetic field of wires, and a charge in it (Boris) | [`magnetic`](src/fields/magnetic.rs), [`boris`](src/fields/boris.rs) | [magnetic-field](https://antoinebou12.github.io/Dimension/demos/magnetic-field/) |
| Magnets that pull and turn each other | [`magnets`](src/fields/magnets.rs), [`iron`](src/fields/iron.rs) | [magnets](https://antoinebou12.github.io/Dimension/demos/magnets/) |
| The wave equation in 1D and 2D | [`waves`](src/fields/waves.rs) | [waves](https://antoinebou12.github.io/Dimension/demos/waves/) |
| Heat and Poisson: conjugate gradients, multigrid, photo montage | [`diffusion`](src/fields/diffusion.rs), [`multigrid`](src/fields/multigrid.rs), [`blending`](src/fields/blending.rs) | [diffusion](https://antoinebou12.github.io/Dimension/demos/diffusion/) |
| Spots and stripes from two substances (Gray and Scott, Turing) | [`reaction_diffusion`](src/fields/reaction_diffusion.rs) | [reaction-diffusion](https://antoinebou12.github.io/Dimension/demos/reaction-diffusion/) |

**Chance** (`statistic`)

| Algorithm | Code | Page |
|---|---|---|
| Intervals, t-test, line fit | [`statistics`](src/statistic/statistics.rs), [`distributions`](src/statistic/distributions.rs) | [statistics](https://antoinebou12.github.io/Dimension/demos/statistics/) |
| The bell curve in one, two and three dimensions | [`gaussian`](src/statistic/gaussian.rs) | [gaussian](https://antoinebou12.github.io/Dimension/demos/gaussian/) |
| Markov chains and Metropolis sampling | [`markov`](src/statistic/markov.rs), [`metropolis`](src/statistic/metropolis.rs) | [markov](https://antoinebou12.github.io/Dimension/demos/markov/) |
| Chains that end: average time and where they stop | [`absorbing`](src/statistic/absorbing.rs) | [absorbing](https://antoinebou12.github.io/Dimension/demos/absorbing/) |
| Hidden Markov models: forward-backward, Viterbi, Baum-Welch | [`hidden_markov`](src/statistic/hidden_markov.rs) | [hidden-markov](https://antoinebou12.github.io/Dimension/demos/hidden-markov/) |
| Finding a memory in data, and guessing the next choice | [`memory`](src/statistic/memory.rs) | [memory](https://antoinebou12.github.io/Dimension/demos/memory/) |
| PageRank | [`pagerank`](src/statistic/pagerank.rs) | [pagerank](https://antoinebou12.github.io/Dimension/demos/pagerank/) |
| Random numbers (PCG) | [`random`](src/statistic/random.rs) |  |
| Kalman filter for any number of values | [`kalman`](src/statistic/kalman.rs) | [kalman](https://antoinebou12.github.io/Dimension/demos/kalman/) |

**Optimization** (`optimization`)

| Algorithm | Code | Page |
|---|---|---|
| Gradient descent and momentum | [`descent`](src/optimization/descent.rs), [`landscape`](src/optimization/landscape.rs) | [gradient-descent](https://antoinebou12.github.io/Dimension/demos/gradient-descent/) |
| Adam, and RMSprop as a part of it | [`adam`](src/optimization/adam.rs) | [adam](https://antoinebou12.github.io/Dimension/demos/adam/) |
| Newton's method, a safe version, and BFGS | [`newton`](src/optimization/newton.rs) | [newton](https://antoinebou12.github.io/Dimension/demos/newton/) |
| Trust region: Newton's method on a leash | [`trust_region`](src/optimization/trust_region.rs) | [trust-region](https://antoinebou12.github.io/Dimension/demos/trust-region/) |
| Quasi-Newton: SR1, DFP, BFGS and L-BFGS | [`quasi_newton`](src/optimization/quasi_newton.rs) | [quasi-newton](https://antoinebou12.github.io/Dimension/demos/quasi-newton/) |
| Nelder and Mead: downhill without slopes | [`nelder_mead`](src/optimization/nelder_mead.rs) | [nelder-mead](https://antoinebou12.github.io/Dimension/demos/nelder-mead/) |
| Interior point for linear programs, next to the walk along the corners | [`interior_point`](src/optimization/interior_point.rs), [`corner_walk`](src/optimization/corner_walk.rs) | [interior-point](https://antoinebou12.github.io/Dimension/demos/interior-point/) |
| Conjugate gradient | [`conjugate_gradient`](src/optimization/conjugate_gradient.rs) | [conjugate-gradient](https://antoinebou12.github.io/Dimension/demos/conjugate-gradient/) |
| Proximal gradient and the lasso | [`proximal`](src/optimization/proximal.rs) | [proximal](https://antoinebou12.github.io/Dimension/demos/proximal/) |
| Projected Gauss-Seidel, and forces in a stack of boxes | [`pgs`](src/optimization/pgs.rs) | [pgs](https://antoinebou12.github.io/Dimension/demos/pgs/) |
| Simulated annealing for round trips, and the exact best tour | [`annealing`](src/optimization/annealing.rs) | [annealing](https://antoinebou12.github.io/Dimension/demos/annealing/) |
| Tabu search for machines in rooms, and the exact best plan | [`tabu`](src/optimization/tabu.rs) | [tabu-search](https://antoinebou12.github.io/Dimension/demos/tabu-search/) |
| Ant colony for round trips, and ants on two ways | [`ant_colony`](src/optimization/ant_colony.rs) | [ant-colony](https://antoinebou12.github.io/Dimension/demos/ant-colony/) |
| Genetic algorithm, and the exact best backpack | [`genetic`](src/optimization/genetic.rs) | [genetic](https://antoinebou12.github.io/Dimension/demos/genetic/) |
| Differential evolution | [`differential_evolution`](src/optimization/differential_evolution.rs) | [differential-evolution](https://antoinebou12.github.io/Dimension/demos/differential-evolution/) |
| Particle swarm, a climber and guessing on six terrains | [`swarm`](src/optimization/swarm.rs), [`guessing`](src/optimization/guessing.rs), [`terrain`](src/optimization/terrain.rs) | [metaheuristics](https://antoinebou12.github.io/Dimension/demos/metaheuristics/) |
| Kelly criterion: how much to stake | [`kelly`](src/optimization/kelly.rs) | [kelly](https://antoinebou12.github.io/Dimension/demos/kelly/) |
| Arbitrage: loops in prices (Bellman and Ford) | [`arbitrage`](src/optimization/arbitrage.rs) | [arbitrage](https://antoinebou12.github.io/Dimension/demos/arbitrage/) |
| Games in which both choose at once: minimax and learning from regret | [`minimax`](src/optimization/minimax.rs) | [minimax](https://antoinebou12.github.io/Dimension/demos/minimax/) |
| Looking ahead with alpha-beta pruning, step by step and for a small chess | [`game_tree`](src/optimization/game_tree.rs), [`games`](src/optimization/games.rs) | [alpha-beta](https://antoinebou12.github.io/Dimension/demos/alpha-beta/) |
| Sudoku by trying and taking back | [`sudoku`](src/optimization/sudoku.rs) | [sudoku](https://antoinebou12.github.io/Dimension/demos/sudoku/) |
| Best motion with limits: iterative LQR and prices | [`trajectory`](src/optimization/trajectory.rs) | [trajectory](https://antoinebou12.github.io/Dimension/demos/trajectory/) |

**Robots** (`robots`)

| Algorithm | Code | Page |
|---|---|---|
| Forward kinematics: Denavit and Hartenberg, and the product of exponentials | [`chain`](src/robots/chain.rs) | [forward-kinematics](https://antoinebou12.github.io/Dimension/demos/forward-kinematics/) |
| What an arm can reach, and from which sides | [`workspace`](src/robots/workspace.rs) | [workspace](https://antoinebou12.github.io/Dimension/demos/workspace/) |
| Ellipsoids of speed and force, and damping near singular poses | [`manipulability`](src/robots/manipulability.rs) | [manipulability](https://antoinebou12.github.io/Dimension/demos/manipulability/) |
| Seven joints: a second task that the hand does not feel | [`redundancy`](src/robots/redundancy.rs) | [redundancy](https://antoinebou12.github.io/Dimension/demos/redundancy/) |
| A plate on six legs: lengths from the pose, and all poses from the lengths | [`parallel`](src/robots/parallel.rs) | [parallel-robot](https://antoinebou12.github.io/Dimension/demos/parallel-robot/) |
| Robots as text: a small XML reader, links, joints and checks | [`urdf`](src/robots/urdf.rs), [`xml`](src/robots/xml.rs), [`pose`](src/robots/pose.rs) | [urdf](https://antoinebou12.github.io/Dimension/demos/urdf/) |
| Robot simulator: dynamics of a tree of joints, motors, friction, and a model that fits the real robot | [`dynamics`](src/robots/dynamics.rs), [`simulator`](src/robots/simulator.rs), [`sim_to_real`](src/robots/sim_to_real.rs) | [robot-sim](https://antoinebou12.github.io/Dimension/demos/robot-sim/) |
| SLAM: a map of an unknown place from a laser and wheels that slip. Scan matching, an occupancy grid, a pose graph | [`slam`](src/robots/slam.rs), [`matching`](src/robots/slam/matching.rs), [`map`](src/robots/slam/map.rs), [`graph`](src/robots/slam/graph.rs) | [slam](https://antoinebou12.github.io/Dimension/demos/slam/) |
| A way for an arm around obstacles: RRT-Connect, shortcuts, and planning on a rule | [`planning`](src/robots/planning.rs) | [config-space](https://antoinebou12.github.io/Dimension/demos/config-space/) |

**Learning from reward** (`learning`)

| Algorithm | Code | Page |
|---|---|---|
| Q-learning, Sarsa and value iteration in worlds of square cells | [`q_learning`](src/learning/q_learning.rs), [`grid_world`](src/learning/grid_world.rs) | [q-learning](https://antoinebou12.github.io/Dimension/demos/q-learning/) |
| Policy gradients: REINFORCE, a baseline, and PPO, for a pole on a cart | [`policy_gradient`](src/learning/policy_gradient.rs), [`network`](src/learning/network.rs), [`log_trick`](src/learning/log_trick.rs), [`cart_pole`](src/learning/cart_pole.rs) | [policy-gradient](https://antoinebou12.github.io/Dimension/demos/policy-gradient/) |
| A toy model that makes 3D shapes from a word: codes, a decoder for distances, and a flow | [`shape_model`](src/learning/shape_model.rs) | [mesh-generation](https://antoinebou12.github.io/Dimension/demos/mesh-generation/) |

**Slopes of programs** (`gradients`)

| Algorithm | Code | Page |
|---|---|---|
| Slopes of a program on a tape, throws that find their target or the wind, and a bounce with a wrong slope | [`tape`](src/gradients/tape.rs), [`simulation`](src/gradients/simulation.rs) | [diff-simulation](https://antoinebou12.github.io/Dimension/demos/diff-simulation/) |
| A creature of springs that learns to walk, with checkpoints to save memory | [`walker`](src/gradients/walker.rs) | [learning-to-walk](https://antoinebou12.github.io/Dimension/demos/learning-to-walk/) |
| Light and material from a picture, corners of a shape from its edges, and a relief from photos | [`shading`](src/gradients/shading.rs), [`outline`](src/gradients/outline.rs), [`photometric`](src/gradients/photometric.rs) | [inverse-rendering](https://antoinebou12.github.io/Dimension/demos/inverse-rendering/) |

**Clustering** (`clustering`)

| Algorithm | Code | Page |
|---|---|---|
| k-means with a good start | [`kmeans`](src/clustering/kmeans.rs), points to try in [`samples`](src/clustering/samples.rs) | [kmeans](https://antoinebou12.github.io/Dimension/demos/kmeans/) |
| Recommendations from similar people, similar ratings, or tags | [`recommender`](src/learning/recommender.rs) | [recommender](https://antoinebou12.github.io/Dimension/demos/recommender/) |
| Gaussian mixtures with EM | [`mixture`](src/clustering/mixture.rs) | [gaussian-mixture](https://antoinebou12.github.io/Dimension/demos/gaussian-mixture/) |

**Language** (`language`)

| Algorithm | Code | Page |
|---|---|---|
| Search with BM25 | [`bm25`](src/language/bm25.rs) | [bm25](https://antoinebou12.github.io/Dimension/demos/bm25/) |
| Byte pair tokenizer | [`tokenizer`](src/language/tokenizer.rs) | [tokenizer](https://antoinebou12.github.io/Dimension/demos/tokenizer/) |
| Word vectors (skip-gram) | [`word_vectors`](src/language/word_vectors.rs) | [word-vectors](https://antoinebou12.github.io/Dimension/demos/word-vectors/) |
| Attention with rotary positions | [`attention`](src/language/attention.rs) | [attention](https://antoinebou12.github.io/Dimension/demos/attention/) |
| A small GPT with training and sampling | [`language_model`](src/language/language_model.rs), [`adam`](src/language/adam.rs), [`sampling`](src/language/sampling.rs) | [language-model](https://antoinebou12.github.io/Dimension/demos/language-model/) |
| Retrieval-augmented generation: chunks, two searches, merged rankings, and a prompt with sources | [`rag`](src/learning/rag.rs) | [rag](https://antoinebou12.github.io/Dimension/demos/rag/) |
| Edit distance and spelling suggestions | [`edit_distance`](src/language/edit_distance.rs) | [edit-distance](https://antoinebou12.github.io/Dimension/demos/edit-distance/) |
| Naive Bayes for spam | [`bayes`](src/language/bayes.rs) | [naive-bayes](https://antoinebou12.github.io/Dimension/demos/naive-bayes/) |
| N-grams: what usually comes next | [`ngrams`](src/language/ngrams.rs) | [n-grams](https://antoinebou12.github.io/Dimension/demos/n-grams/) |

**Data structures** (`structures`)

| Algorithm | Code | Page |
|---|---|---|
| Morton and Hilbert codes | [`morton`](src/structures/morton.rs) | [morton](https://antoinebou12.github.io/Dimension/demos/morton/) |
| Quadtree with moving boxes, and a loose one | [`quadtree`](src/structures/quadtree.rs) | [quadtree](https://antoinebou12.github.io/Dimension/demos/quadtree/) |
| Sorting: from insertion sort to radix sort | [`sorting`](src/structures/sorting.rs) | [sorting](https://antoinebou12.github.io/Dimension/demos/sorting/) |
| Balanced search tree (AVL) | [`search_tree`](src/structures/search_tree.rs) | [balanced-tree](https://antoinebou12.github.io/Dimension/demos/balanced-tree/) |
| B+ tree in pages, like a database index | [`b_plus_tree`](src/structures/b_plus_tree.rs) | [b-tree](https://antoinebou12.github.io/Dimension/demos/b-tree/) |
| Robin Hood hash table, hash functions | [`hash_table`](src/structures/hash_table.rs), [`hashing`](src/structures/hashing.rs) | [hash-table](https://antoinebou12.github.io/Dimension/demos/hash-table/) |
| Bloom filter | [`bloom_filter`](src/structures/bloom_filter.rs) | [bloom-filter](https://antoinebou12.github.io/Dimension/demos/bloom-filter/) |
| A simulated memory cache | [`cache`](src/structures/cache.rs) | [cache](https://antoinebou12.github.io/Dimension/demos/cache/) |
| Run-length, Huffman, LZ77 and DEFLATE compression | [`compression`](src/structures/compression) | [compression](https://antoinebou12.github.io/Dimension/demos/compression/) |
| Text search: KMP, Boyer-Moore-Horspool, Rabin-Karp | [`string_search`](src/structures/string_search.rs) | [string-search](https://antoinebou12.github.io/Dimension/demos/string-search/) |
| A* search on a map, with four guesses | [`astar`](src/structures/astar.rs) | [astar](https://antoinebou12.github.io/Dimension/demos/astar/) |

**Graphs** (`graphs`)

| Algorithm | Code | Page |
|---|---|---|
| Shortest ways in any direction: Theta*, Zeta* and nested ellipses | [`any_angle`](src/graphs/any_angle.rs) | [any-angle](https://antoinebou12.github.io/Dimension/demos/any-angle/) |
| Jump point search: A* that runs over open ground | [`jump_points`](src/graphs/jump_points.rs) | [jump-points](https://antoinebou12.github.io/Dimension/demos/jump-points/) |
| Shortest ways in a road map: Dijkstra, both sides, contraction hierarchies | [`road_maps`](src/graphs/road_maps.rs), a random map in [`country`](src/graphs/country.rs) | [road-maps](https://antoinebou12.github.io/Dimension/demos/road-maps/) |
| RRT, RRT* and RRT* in an ellipse: ways without a grid | [`informed_trees`](src/graphs/informed_trees.rs) | [informed-trees](https://antoinebou12.github.io/Dimension/demos/informed-trees/) |
| Minimum spanning trees (Kruskal, Prim), groups and mazes | [`spanning_tree`](src/graphs/spanning_tree.rs) | [spanning-tree](https://antoinebou12.github.io/Dimension/demos/spanning-tree/) |
| Largest flow and smallest cut (Dinic), and cutting out of a picture | [`max_flow`](src/graphs/max_flow.rs) | [max-flow](https://antoinebou12.github.io/Dimension/demos/max-flow/) |
| Strong components (Tarjan), order and plan of tasks | [`components`](src/graphs/components.rs) | [components](https://antoinebou12.github.io/Dimension/demos/components/) |
| Groups in a network (Louvain), and a picture of it | [`communities`](src/graphs/communities.rs), [`layout`](src/graphs/layout.rs) | [communities](https://antoinebou12.github.io/Dimension/demos/communities/) |

**Networks** (`networks`)

| Algorithm | Code | Page |
|---|---|---|
| Ethernet, IPv4, UDP, TCP and DNS packets | [`packets`](src/networks/packets.rs), [`fields`](src/networks/fields.rs) | [packets](https://antoinebou12.github.io/Dimension/demos/packets/) |
| Longest prefix match, link state, distance vector | [`routing`](src/networks/routing.rs), [`link_state`](src/networks/link_state.rs), [`distance_vector`](src/networks/distance_vector.rs) | [routing](https://antoinebou12.github.io/Dimension/demos/routing/) |
| TCP Reno: windows, loss, congestion | [`tcp`](src/networks/tcp.rs) | [tcp](https://antoinebou12.github.io/Dimension/demos/tcp/) |
| UDP: datagrams that may get lost, and what a call does about it | [`udp`](src/networks/udp.rs) | [udp](https://antoinebou12.github.io/Dimension/demos/udp/) |
| NAT traversal: STUN, hole punching and relays | [`nat`](src/networks/nat.rs) | [nat-traversal](https://antoinebou12.github.io/Dimension/demos/nat-traversal/) |
| Gossip: news without anybody in charge | [`gossip`](src/networks/gossip.rs) | [p2p](https://antoinebou12.github.io/Dimension/demos/p2p/) |
| Distributed hash table (Kademlia) | [`kademlia`](src/networks/kademlia.rs) | [dht](https://antoinebou12.github.io/Dimension/demos/dht/) |
| QR codes with Reed-Solomon repair | [`qr`](src/networks/qr.rs) | [qr-code](https://antoinebou12.github.io/Dimension/demos/qr-code/) |

**Distributed systems** (`distributed`)

| Algorithm | Code | Page |
|---|---|---|
| SHA-256 | [`sha256`](src/distributed/sha256.rs) | [sha256](https://antoinebou12.github.io/Dimension/demos/sha256/) |
| Merkle trees, proof of work, the longest chain | [`merkle`](src/distributed/merkle.rs), [`blockchain`](src/distributed/blockchain.rs), [`forks`](src/distributed/forks.rs) | [blockchain](https://antoinebou12.github.io/Dimension/demos/blockchain/) |
| Raft: elections and a shared log | [`raft`](src/distributed/raft.rs) | [raft](https://antoinebou12.github.io/Dimension/demos/raft/) |

**Circuits and machines** (`circuits`)

| Algorithm | Code | Page |
|---|---|---|
| Circuit simulation (modified nodal analysis) | [`nodal`](src/circuits/nodal.rs) | [circuit](https://antoinebou12.github.io/Dimension/demos/circuit/) |
| Ladder logic of programmable controllers | [`ladder`](src/circuits/ladder.rs), with a motor, a conveyor and a tank to run in [`machines`](src/circuits/machines.rs) | [plc](https://antoinebou12.github.io/Dimension/demos/plc/) |
| Technical drawings from a solid | [`drawing`](src/circuits/drawing.rs), parts to draw in [`solids`](src/circuits/solids.rs) | [drawing](https://antoinebou12.github.io/Dimension/demos/drawing/) |

## Rules of this crate

- **It stands alone.** The standard library is enough, so you can copy one file into another project. The larger crates of this repository, like `mathlib` and `physics`, are for work where speed and robustness count more than short code.
- **Short, but not slow.** Each file takes the method that is known to be fast and writes it without tricks: flat lists instead of linked ones, no new memory inside a loop, and fixed-size arrays where the size is known. `cargo bench -p algorithms` measures the ones that matter.
- **Wrong input is an error, not a crash.** Functions that read data from outside, such as packets or compressed bytes, return a `Result`.
- **Tests compare with something independent**: a formula, a published example, or a simple version that tries everything.

The cryptography is here to be read. It gives the right answers, but it has no protection against attackers who measure time or memory. Use an audited library to protect real data.

## Adding an algorithm

1. Write it in the module that fits, with a doc comment that says what it does and where it comes from.
2. Add tests in `tests/<module>/`.
3. Show it: add bindings in [`demos/src/topics/`](../demos/src/topics) and a page as described in [demos/README.md](../demos/README.md#adding-an-algorithm).
