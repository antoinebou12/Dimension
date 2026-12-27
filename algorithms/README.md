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
| Path tracing with direct light and Russian roulette | [`path_tracing`](src/rendering/path_tracing.rs) | [path-tracing](https://antoinebou12.github.io/Dimension/learn/path-tracing/) |
| Triangles, depth buffer, anti-aliasing, Bresenham lines | [`rasterizer`](src/rendering/rasterizer.rs), [`line`](src/rendering/line.rs) | [rasterizer](https://antoinebou12.github.io/Dimension/learn/rasterizer/) |
| Reflection on rough surfaces (GGX) | [`microfacet`](src/rendering/microfacet.rs) | [microfacet](https://antoinebou12.github.io/Dimension/learn/microfacet/) |
| 3D Gaussian splatting, and learning splats from a picture | [`gaussian_splatting`](src/rendering/gaussian_splatting.rs), [`splat_fitting`](src/rendering/splat_fitting.rs), [`splat_scene`](src/rendering/splat_scene.rs) | [gaussian-splatting](https://antoinebou12.github.io/Dimension/learn/gaussian-splatting/) |
| Work for a graphics card: groups, shared memory, sums in pairs | [`compute`](src/rendering/compute.rs) | [compute-shaders](https://antoinebou12.github.io/Dimension/learn/compute-shaders/) |
| A shader language: words, tree, and 128 pixels at a time | [`shader`](src/rendering/shader) | [shaders](https://antoinebou12.github.io/Dimension/learn/shaders/) |
| Tiles, mirrors, twists and warped clouds in a shader | [`shader`](src/rendering/shader) | [shader-patterns](https://antoinebou12.github.io/Dimension/learn/shader-patterns/) |

**Images** (`images`)

| Algorithm | Code | Page |
|---|---|---|
| JPEG encoder: DCT, quantization, Huffman codes | [`jpeg`](src/images/jpeg.rs) | [jpeg](https://antoinebou12.github.io/Dimension/learn/jpeg/) |
| Blur, median and the edge detector of Canny | [`filters`](src/images/filters.rs), [`edges`](src/images/edges.rs) | [edges](https://antoinebou12.github.io/Dimension/learn/edges/) |
| Perlin, simplex, cell and Gabor noise, in layers, and marble and wood from them | [`noise`](src/images/noise.rs) | [noise-kinds](https://antoinebou12.github.io/Dimension/learn/noise-kinds/) |
| Mountains worn down by rain | [`erosion`](src/images/erosion.rs) | [erosion](https://antoinebou12.github.io/Dimension/learn/erosion/) |
| Curl noise: swirls for smoke, also around a ball | [`curl_noise`](src/images/curl_noise.rs) | [curl-noise](https://antoinebou12.github.io/Dimension/learn/curl-noise/) |
| Blue noise: Poisson disk points, void-and-cluster tiles, dithering | [`blue_noise`](src/images/blue_noise.rs) | [blue-noise](https://antoinebou12.github.io/Dimension/learn/blue-noise/) |
| Wave function collapse: tiles that fit, with choices taken back | [`tiles`](src/images/tiles.rs) | [wave-collapse](https://antoinebou12.github.io/Dimension/learn/wave-collapse/) |

**Shapes** (`shapes`)

| Algorithm | Code | Page |
|---|---|---|
| B-spline curves and surfaces with weights (Bézier, NURBS) | [`b_spline`](src/shapes/b_spline.rs) | [b-spline](https://antoinebou12.github.io/Dimension/learn/b-spline/) |
| Subdivision surfaces of Catmull and Clark, with sharp edges | [`subdivision`](src/shapes/subdivision.rs) | [subdivision](https://antoinebou12.github.io/Dimension/learn/subdivision/) |
| Delaunay triangles, Voronoi cells, and signs without rounding | [`delaunay`](src/shapes/delaunay.rs), [`predicates`](src/shapes/predicates.rs) | [delaunay](https://antoinebou12.github.io/Dimension/learn/delaunay/) |

**Sound** (`sound`)

| Algorithm | Code | Page |
|---|---|---|
| Sampling, aliasing, quantization, digital filters | [`sampling`](src/sound/sampling.rs), [`filters`](src/sound/filters.rs) | [filters](https://antoinebou12.github.io/Dimension/learn/filters/) |
| White, pink, brown, blue and violet noise, and their spectrum | [`noise_colors`](src/sound/noise_colors.rs) | [noise-colors](https://antoinebou12.github.io/Dimension/learn/noise-colors/) |

**Mechanics** (`mechanics`)

| Algorithm | Code | Page |
|---|---|---|
| Forces in the bars of a truss | [`truss`](src/mechanics/truss.rs) | [truss](https://antoinebou12.github.io/Dimension/learn/truss/) |
| Euler, leapfrog and Runge-Kutta | [`integrators`](src/mechanics/integrators.rs) | [integrators](https://antoinebou12.github.io/Dimension/learn/integrators/) |
| Friction: static, kinetic, with a direction, stick-slip, pucks that turn in place, and the heat they leave | [`friction`](src/mechanics/friction.rs), [`friction_heat`](src/mechanics/friction_heat.rs) | [friction](https://antoinebou12.github.io/Dimension/learn/friction/) |
| Which time steps are stable | [`stability`](src/mechanics/stability.rs) | [stability](https://antoinebou12.github.io/Dimension/learn/stability/) |
| Adhesion: tape that peels, a soft block, glue that slides | [`adhesion`](src/mechanics/adhesion.rs), [`sticky_block`](src/mechanics/sticky_block.rs) | [adhesion](https://antoinebou12.github.io/Dimension/learn/adhesion/) |
| Wear of two bodies, and material that sticks | [`wear`](src/mechanics/wear.rs) | [wear](https://antoinebou12.github.io/Dimension/learn/wear/) |
| Collisions between two steps of time (CCD) | [`ccd`](src/mechanics/ccd.rs) | [ccd](https://antoinebou12.github.io/Dimension/learn/ccd/) |
| Rolling, slipping and rolling friction | [`rolling`](src/mechanics/rolling.rs) | [rolling](https://antoinebou12.github.io/Dimension/learn/rolling/) |
| Contact of rough surfaces (Hertz, Greenwood and Williamson) | [`rough_contact`](src/mechanics/rough_contact.rs) | [rough-contact](https://antoinebou12.github.io/Dimension/learn/rough-contact/) |
| Orbits, a flight to Mars, and three bodies | [`orbits`](src/mechanics/orbits.rs) | [orbits](https://antoinebou12.github.io/Dimension/learn/orbits/) |
| Vertex block descent (VBD) | [`vbd`](src/mechanics/vbd.rs) | [vbd](https://antoinebou12.github.io/Dimension/learn/vbd/) |
| Threads that never cross (offset geometric contact) | [`ogc`](src/mechanics/ogc.rs) | [ogc](https://antoinebou12.github.io/Dimension/learn/ogc/) |
| Finite elements: a rubber bar out of triangles | [`fem`](src/mechanics/fem.rs) | [fem](https://antoinebou12.github.io/Dimension/learn/fem/) |
| Grains in a funnel (discrete element method) | [`dem`](src/mechanics/dem.rs) | [dem](https://antoinebou12.github.io/Dimension/learn/dem/) |
| Grains in 3D: heaps, an hourglass and a shaken box | [`dem_3d`](src/mechanics/dem_3d.rs) | [dem-3d](https://antoinebou12.github.io/Dimension/learn/dem-3d/) |
| Muscles on a skeleton: an arm that lifts weights, and a soft muscle that bulges | [`muscle`](src/mechanics/muscle.rs) | [muscles](https://antoinebou12.github.io/Dimension/learn/muscles/) |
| Constraints of rigid bodies: joints, contacts with friction, rounds and the exact forces | [`constraints`](src/mechanics/constraints.rs) | [constraints](https://antoinebou12.github.io/Dimension/learn/constraints/) |
| Size of grains: mixtures, packing, flow out of a hole and the price | [`grain_size`](src/mechanics/grain_size.rs) | [grain-size](https://antoinebou12.github.io/Dimension/learn/grain-size/) |

**Simulation** (`simulation`)

| Algorithm | Code | Page |
|---|---|---|
| Springs and masses | [`springs`](src/simulation/springs.rs) | [springs](https://antoinebou12.github.io/Dimension/learn/springs/) |
| Cloth with self-collision, and Verlet cloth | [`cloth`](src/simulation/cloth.rs), [`hash_grid`](src/simulation/hash_grid.rs), [`verlet`](src/simulation/verlet.rs) | [cloth](https://antoinebou12.github.io/Dimension/learn/cloth/) |
| Tearing and plastic threads | [`tearing`](src/simulation/tearing.rs) | [tearing](https://antoinebou12.github.io/Dimension/learn/tearing/) |
| Water that soaks into cloth | [`wet_cloth`](src/simulation/wet_cloth.rs) | [wet-cloth](https://antoinebou12.github.io/Dimension/learn/wet-cloth/) |
| Joints: ten kinds, gears, a machine and a puppet | [`joints`](src/simulation/joints.rs), [`gears`](src/simulation/joints/gears.rs), [`collision`](src/simulation/joints/collision.rs) | [joints](https://antoinebou12.github.io/Dimension/learn/joints/) |
| Ropes and capsules that feel themselves | [`rope`](src/simulation/rope.rs), [`capsules`](src/simulation/capsules.rs) | [self-collision](https://antoinebou12.github.io/Dimension/learn/self-collision/) |
| Rods that bend and twist (Cosserat) | [`rod`](src/simulation/rod.rs) | [rods](https://antoinebou12.github.io/Dimension/learn/rods/) |
| Thin shells: sheets that resist bending | [`shell`](src/simulation/shell.rs) | [shells](https://antoinebou12.github.io/Dimension/learn/shells/) |
| Metal that stays bent (von Mises), and a tube under a press | [`shell`](src/simulation/shell.rs) | [metal](https://antoinebou12.github.io/Dimension/learn/metal/) |
| Skin on a skeleton: linear blending, dual quaternions, and soft flesh | [`skinning`](src/simulation/skinning.rs), [`flesh`](src/simulation/flesh.rs) | [skinning](https://antoinebou12.github.io/Dimension/learn/skinning/) |
| One beam with points, a grid, energies and constraints | [`methods`](src/simulation/methods.rs), [`points`](src/simulation/methods/points.rs), [`hybrid`](src/simulation/methods/hybrid.rs), [`energy`](src/simulation/methods/energy.rs), [`constraints`](src/simulation/methods/constraints.rs) | [simulation-methods](https://antoinebou12.github.io/Dimension/learn/simulation-methods/) |
| Water as a height field | [`height_field`](src/simulation/height_field.rs) | [height-field](https://antoinebou12.github.io/Dimension/learn/height-field/) |
| Shallow water: dam breaks, floods and tsunamis (finite volumes) | [`shallow_water`](src/simulation/shallow_water.rs) | [shallow-water](https://antoinebou12.github.io/Dimension/learn/shallow-water/) |
| Stable fluids: smoke on a grid | [`stable_fluids`](src/simulation/stable_fluids.rs) | [stable-fluids](https://antoinebou12.github.io/Dimension/learn/stable-fluids/) |
| Smoothing kernels and particle water | [`kernels`](src/simulation/kernels.rs), [`particle_fluid`](src/simulation/particle_fluid.rs) | [kernels](https://antoinebou12.github.io/Dimension/learn/kernels/) |
| FLIP: water from particles and a grid | [`flip`](src/simulation/flip.rs) | [flip](https://antoinebou12.github.io/Dimension/learn/flip/) |
| Jelly, snow, sand, paste and water with the material point method (MPM) | [`mpm`](src/simulation/mpm.rs) | [mpm](https://antoinebou12.github.io/Dimension/learn/mpm/) |
| Flow of thick liquids in layers, and balls that sink | [`viscosity`](src/simulation/viscosity.rs) | [viscosity](https://antoinebou12.github.io/Dimension/learn/viscosity/) |
| Clothes sewn from flat pieces, with a constant matrix and conjugate gradients | [`garment`](src/simulation/garment.rs), [`pattern`](src/simulation/garment/pattern.rs), [`form`](src/simulation/garment/form.rs) | [sewn-clothes](https://antoinebou12.github.io/Dimension/learn/sewn-clothes/) |
| Drops and thin tubes: lattice Boltzmann with surface tension | [`drops`](src/simulation/drops.rs) | [drops](https://antoinebou12.github.io/Dimension/learn/drops/) |

**Fields and waves** (`fields`)

| Algorithm | Code | Page |
|---|---|---|
| Electric field of point charges | [`electric`](src/fields/electric.rs), [`lines`](src/fields/lines.rs) | [electric-field](https://antoinebou12.github.io/Dimension/learn/electric-field/) |
| Magnetic field of wires, and a charge in it (Boris) | [`magnetic`](src/fields/magnetic.rs), [`boris`](src/fields/boris.rs) | [magnetic-field](https://antoinebou12.github.io/Dimension/learn/magnetic-field/) |
| Magnets that pull and turn each other | [`magnets`](src/fields/magnets.rs) | [magnets](https://antoinebou12.github.io/Dimension/learn/magnets/) |
| The wave equation in 1D and 2D | [`waves`](src/fields/waves.rs) | [waves](https://antoinebou12.github.io/Dimension/learn/waves/) |
| Heat and Poisson: conjugate gradients, multigrid, photo montage | [`diffusion`](src/fields/diffusion.rs), [`multigrid`](src/fields/multigrid.rs), [`blending`](src/fields/blending.rs) | [diffusion](https://antoinebou12.github.io/Dimension/learn/diffusion/) |
| Spots and stripes from two substances (Gray and Scott, Turing) | [`reaction_diffusion`](src/fields/reaction_diffusion.rs) | [reaction-diffusion](https://antoinebou12.github.io/Dimension/learn/reaction-diffusion/) |

**Chance** (`chance`)

| Algorithm | Code | Page |
|---|---|---|
| Intervals, t-test, line fit | [`statistics`](src/chance/statistics.rs), [`distributions`](src/chance/distributions.rs) | [statistics](https://antoinebou12.github.io/Dimension/learn/statistics/) |
| The bell curve in one, two and three dimensions | [`gaussian`](src/chance/gaussian.rs) | [gaussian](https://antoinebou12.github.io/Dimension/learn/gaussian/) |
| Markov chains and Metropolis sampling | [`markov`](src/chance/markov.rs), [`metropolis`](src/chance/metropolis.rs) | [markov](https://antoinebou12.github.io/Dimension/learn/markov/) |
| Chains that end: average time and where they stop | [`absorbing`](src/chance/absorbing.rs) | [absorbing](https://antoinebou12.github.io/Dimension/learn/absorbing/) |
| Hidden Markov models: forward-backward, Viterbi, Baum-Welch | [`hidden_markov`](src/chance/hidden_markov.rs) | [hidden-markov](https://antoinebou12.github.io/Dimension/learn/hidden-markov/) |
| Finding a memory in data, and guessing the next choice | [`memory`](src/chance/memory.rs) | [memory](https://antoinebou12.github.io/Dimension/learn/memory/) |
| PageRank | [`pagerank`](src/chance/pagerank.rs) | [pagerank](https://antoinebou12.github.io/Dimension/learn/pagerank/) |
| Random numbers (PCG) | [`random`](src/chance/random.rs) |  |
| Kalman filter for any number of values | [`kalman`](src/chance/kalman.rs) | [kalman](https://antoinebou12.github.io/Dimension/learn/kalman/) |

**Optimization** (`optimization`)

| Algorithm | Code | Page |
|---|---|---|
| Gradient descent, momentum and Adam | [`descent`](src/optimization/descent.rs), [`landscape`](src/optimization/landscape.rs) | [gradient-descent](https://antoinebou12.github.io/Dimension/learn/gradient-descent/) |
| Newton's method, a safe version, and BFGS | [`newton`](src/optimization/newton.rs) | [newton](https://antoinebou12.github.io/Dimension/learn/newton/) |
| Conjugate gradient | [`conjugate_gradient`](src/optimization/conjugate_gradient.rs) | [conjugate-gradient](https://antoinebou12.github.io/Dimension/learn/conjugate-gradient/) |
| Proximal gradient and the lasso | [`proximal`](src/optimization/proximal.rs) | [proximal](https://antoinebou12.github.io/Dimension/learn/proximal/) |
| Projected Gauss-Seidel, and forces in a stack of boxes | [`pgs`](src/optimization/pgs.rs) | [pgs](https://antoinebou12.github.io/Dimension/learn/pgs/) |
| Simulated annealing for round trips, and the exact best tour | [`annealing`](src/optimization/annealing.rs) | [annealing](https://antoinebou12.github.io/Dimension/learn/annealing/) |
| Tabu search for machines in rooms, and the exact best plan | [`tabu`](src/optimization/tabu.rs) | [tabu-search](https://antoinebou12.github.io/Dimension/learn/tabu-search/) |
| Ant colony for round trips, and ants on two ways | [`ant_colony`](src/optimization/ant_colony.rs) | [ant-colony](https://antoinebou12.github.io/Dimension/learn/ant-colony/) |
| Genetic algorithm, and the exact best backpack | [`genetic`](src/optimization/genetic.rs) | [genetic](https://antoinebou12.github.io/Dimension/learn/genetic/) |
| Differential evolution | [`differential_evolution`](src/optimization/differential_evolution.rs) | [differential-evolution](https://antoinebou12.github.io/Dimension/learn/differential-evolution/) |
| Particle swarm, a climber and guessing on six terrains | [`swarm`](src/optimization/swarm.rs), [`guessing`](src/optimization/guessing.rs), [`terrain`](src/optimization/terrain.rs) | [metaheuristics](https://antoinebou12.github.io/Dimension/learn/metaheuristics/) |
| Kelly criterion: how much to stake | [`kelly`](src/optimization/kelly.rs) | [kelly](https://antoinebou12.github.io/Dimension/learn/kelly/) |
| Arbitrage: loops in prices (Bellman and Ford) | [`arbitrage`](src/optimization/arbitrage.rs) | [arbitrage](https://antoinebou12.github.io/Dimension/learn/arbitrage/) |
| Games of two players: minimax and learning from regret | [`minimax`](src/optimization/minimax.rs) | [minimax](https://antoinebou12.github.io/Dimension/learn/minimax/) |
| Best motion with limits: iterative LQR and prices | [`trajectory`](src/optimization/trajectory.rs) | [trajectory](https://antoinebou12.github.io/Dimension/learn/trajectory/) |

**Robots** (`robots`)

| Algorithm | Code | Page |
|---|---|---|
| Robots as text: a small XML reader, links, joints and checks | [`urdf`](src/robots/urdf.rs), [`xml`](src/robots/xml.rs), [`pose`](src/robots/pose.rs) | [urdf](https://antoinebou12.github.io/Dimension/learn/urdf/) |
| Robot simulator: dynamics of a tree of joints, motors, friction, and a model that fits the real robot | [`dynamics`](src/robots/dynamics.rs), [`simulator`](src/robots/simulator.rs), [`sim_to_real`](src/robots/sim_to_real.rs) | [robot-sim](https://antoinebou12.github.io/Dimension/learn/robot-sim/) |
| A way for an arm around obstacles: RRT-Connect, shortcuts, and planning on a rule | [`planning`](src/robots/planning.rs) | [config-space](https://antoinebou12.github.io/Dimension/learn/config-space/) |

**Learning from reward** (`learning`)

| Algorithm | Code | Page |
|---|---|---|
| Q-learning, Sarsa and value iteration in worlds of square cells | [`q_learning`](src/learning/q_learning.rs), [`grid_world`](src/learning/grid_world.rs) | [q-learning](https://antoinebou12.github.io/Dimension/learn/q-learning/) |
| Policy gradients: REINFORCE, a baseline, and PPO, for a pole on a cart | [`policy_gradient`](src/learning/policy_gradient.rs), [`network`](src/learning/network.rs), [`log_trick`](src/learning/log_trick.rs), [`cart_pole`](src/learning/cart_pole.rs) | [policy-gradient](https://antoinebou12.github.io/Dimension/learn/policy-gradient/) |

**Slopes of programs** (`gradients`)

| Algorithm | Code | Page |
|---|---|---|
| Slopes of a program on a tape, throws that find their target or the wind, and a bounce with a wrong slope | [`tape`](src/gradients/tape.rs), [`simulation`](src/gradients/simulation.rs) | [diff-simulation](https://antoinebou12.github.io/Dimension/learn/diff-simulation/) |
| A creature of springs that learns to walk, with checkpoints to save memory | [`walker`](src/gradients/walker.rs) | [learning-to-walk](https://antoinebou12.github.io/Dimension/learn/learning-to-walk/) |
| Light and material from a picture, corners of a shape from its edges, and a relief from photos | [`shading`](src/gradients/shading.rs), [`outline`](src/gradients/outline.rs), [`photometric`](src/gradients/photometric.rs) | [inverse-rendering](https://antoinebou12.github.io/Dimension/learn/inverse-rendering/) |

**Clustering** (`clustering`)

| Algorithm | Code | Page |
|---|---|---|
| k-means with a good start | [`kmeans`](src/clustering/kmeans.rs) | [kmeans](https://antoinebou12.github.io/Dimension/learn/kmeans/) |
| Gaussian mixtures with EM | [`mixture`](src/clustering/mixture.rs) | [gaussian-mixture](https://antoinebou12.github.io/Dimension/learn/gaussian-mixture/) |

**Language** (`language`)

| Algorithm | Code | Page |
|---|---|---|
| Search with BM25 | [`bm25`](src/language/bm25.rs) | [bm25](https://antoinebou12.github.io/Dimension/learn/bm25/) |
| Byte pair tokenizer | [`tokenizer`](src/language/tokenizer.rs) | [tokenizer](https://antoinebou12.github.io/Dimension/learn/tokenizer/) |
| Word vectors (skip-gram) | [`word_vectors`](src/language/word_vectors.rs) | [word-vectors](https://antoinebou12.github.io/Dimension/learn/word-vectors/) |
| Attention with rotary positions | [`attention`](src/language/attention.rs) | [attention](https://antoinebou12.github.io/Dimension/learn/attention/) |
| A small GPT with training and sampling | [`language_model`](src/language/language_model.rs), [`adam`](src/language/adam.rs), [`sampling`](src/language/sampling.rs) | [language-model](https://antoinebou12.github.io/Dimension/learn/language-model/) |
| Edit distance, naive Bayes, n-grams | [`edit_distance`](src/language/edit_distance.rs), [`bayes`](src/language/bayes.rs), [`ngrams`](src/language/ngrams.rs) | [text-tools](https://antoinebou12.github.io/Dimension/learn/text-tools/) |

**Data structures** (`structures`)

| Algorithm | Code | Page |
|---|---|---|
| Morton and Hilbert codes | [`morton`](src/structures/morton.rs) | [morton](https://antoinebou12.github.io/Dimension/learn/morton/) |
| Sorting: from insertion sort to radix sort | [`sorting`](src/structures/sorting.rs) | [sorting](https://antoinebou12.github.io/Dimension/learn/sorting/) |
| Balanced search tree (AVL) | [`search_tree`](src/structures/search_tree.rs) | [balanced-tree](https://antoinebou12.github.io/Dimension/learn/balanced-tree/) |
| B+ tree in pages, like a database index | [`b_plus_tree`](src/structures/b_plus_tree.rs) | [b-tree](https://antoinebou12.github.io/Dimension/learn/b-tree/) |
| Robin Hood hash table, Bloom filter, hash functions | [`hash_table`](src/structures/hash_table.rs), [`bloom_filter`](src/structures/bloom_filter.rs), [`hashing`](src/structures/hashing.rs) | [hash-table](https://antoinebou12.github.io/Dimension/learn/hash-table/) |
| A simulated memory cache | [`cache`](src/structures/cache.rs) | [cache](https://antoinebou12.github.io/Dimension/learn/cache/) |
| Run-length, Huffman and LZ77 compression | [`compression`](src/structures/compression) | [compression](https://antoinebou12.github.io/Dimension/learn/compression/) |
| Text search: KMP, Boyer-Moore-Horspool, Rabin-Karp | [`string_search`](src/structures/string_search.rs) | [string-search](https://antoinebou12.github.io/Dimension/learn/string-search/) |
| A* search on a map, with four guesses | [`astar`](src/structures/astar.rs) | [astar](https://antoinebou12.github.io/Dimension/learn/astar/) |

**Graphs** (`graphs`)

| Algorithm | Code | Page |
|---|---|---|
| Shortest ways in any direction: Theta*, Zeta* and nested ellipses | [`any_angle`](src/graphs/any_angle.rs) | [any-angle](https://antoinebou12.github.io/Dimension/learn/any-angle/) |
| Jump point search: A* that runs over open ground | [`jump_points`](src/graphs/jump_points.rs) | [jump-points](https://antoinebou12.github.io/Dimension/learn/jump-points/) |
| Shortest ways in a road map: Dijkstra, both sides, contraction hierarchies | [`road_maps`](src/graphs/road_maps.rs) | [road-maps](https://antoinebou12.github.io/Dimension/learn/road-maps/) |
| RRT, RRT* and RRT* in an ellipse: ways without a grid | [`informed_trees`](src/graphs/informed_trees.rs) | [informed-trees](https://antoinebou12.github.io/Dimension/learn/informed-trees/) |
| Minimum spanning trees (Kruskal, Prim), groups and mazes | [`spanning_tree`](src/graphs/spanning_tree.rs) | [spanning-tree](https://antoinebou12.github.io/Dimension/learn/spanning-tree/) |
| Largest flow and smallest cut (Dinic), and cutting out of a picture | [`max_flow`](src/graphs/max_flow.rs) | [max-flow](https://antoinebou12.github.io/Dimension/learn/max-flow/) |
| Strong components (Tarjan), order and plan of tasks | [`components`](src/graphs/components.rs) | [components](https://antoinebou12.github.io/Dimension/learn/components/) |
| Groups in a network (Louvain), and a picture of it | [`communities`](src/graphs/communities.rs), [`layout`](src/graphs/layout.rs) | [communities](https://antoinebou12.github.io/Dimension/learn/communities/) |

**Networks** (`networks`)

| Algorithm | Code | Page |
|---|---|---|
| Ethernet, IPv4, UDP, TCP and DNS packets | [`packets`](src/networks/packets.rs), [`fields`](src/networks/fields.rs) | [packets](https://antoinebou12.github.io/Dimension/learn/packets/) |
| Longest prefix match, link state, distance vector | [`routing`](src/networks/routing.rs), [`link_state`](src/networks/link_state.rs), [`distance_vector`](src/networks/distance_vector.rs) | [routing](https://antoinebou12.github.io/Dimension/learn/routing/) |
| TCP Reno: windows, loss, congestion | [`tcp`](src/networks/tcp.rs) | [tcp](https://antoinebou12.github.io/Dimension/learn/tcp/) |
| QR codes with Reed-Solomon repair | [`qr`](src/networks/qr.rs) | [qr-code](https://antoinebou12.github.io/Dimension/learn/qr-code/) |

**Distributed systems** (`distributed`)

| Algorithm | Code | Page |
|---|---|---|
| SHA-256 | [`sha256`](src/distributed/sha256.rs) | [sha256](https://antoinebou12.github.io/Dimension/learn/sha256/) |
| Merkle trees, proof of work, the longest chain | [`merkle`](src/distributed/merkle.rs), [`blockchain`](src/distributed/blockchain.rs), [`forks`](src/distributed/forks.rs) | [blockchain](https://antoinebou12.github.io/Dimension/learn/blockchain/) |
| Raft: elections and a shared log | [`raft`](src/distributed/raft.rs) | [raft](https://antoinebou12.github.io/Dimension/learn/raft/) |

**Circuits and machines** (`circuits`)

| Algorithm | Code | Page |
|---|---|---|
| Circuit simulation (modified nodal analysis) | [`nodal`](src/circuits/nodal.rs) | [circuit](https://antoinebou12.github.io/Dimension/learn/circuit/) |
| Ladder logic of programmable controllers | [`ladder`](src/circuits/ladder.rs) | [plc](https://antoinebou12.github.io/Dimension/learn/plc/) |
| Technical drawings from a solid | [`drawing`](src/circuits/drawing.rs) | [drawing](https://antoinebou12.github.io/Dimension/learn/drawing/) |

## Rules of this crate

- **It stands alone.** The standard library is enough, so you can copy one file into another project. The larger crates of this repository, like `mathlib` and `physics`, are for work where speed and robustness count more than short code.
- **Short, but not slow.** Each file takes the method that is known to be fast and writes it without tricks: flat lists instead of linked ones, no new memory inside a loop, and fixed-size arrays where the size is known. `cargo bench -p algorithms` measures the ones that matter.
- **Wrong input is an error, not a crash.** Functions that read data from outside, such as packets or compressed bytes, return a `Result`.
- **Tests compare with something independent**: a formula, a published example, or a simple version that tries everything.

The cryptography is here to be read. It gives the right answers, but it has no protection against attackers who measure time or memory. Use an audited library to protect real data.

## Adding an algorithm

1. Write it in the module that fits, with a doc comment that says what it does and where it comes from.
2. Add tests in `tests/<module>/`.
3. Show it: add bindings in [`learn/src/topics/`](../learn/src/topics) and a page as described in [learn/README.md](../learn/README.md#adding-an-algorithm).
