/* tslint:disable */
/* eslint-disable */

/**
 * Something to time.
 */
export class BenchJob {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Dot product of two lists of n numbers, one by one or with several at a time.
     */
    static dot(n: number, lanes: boolean, double: boolean): BenchJob;
    /**
     * Adds all entries of an n × n matrix that is stored column by column.
     */
    static matrixSum(n: number, by_row: boolean): BenchJob;
    /**
     * Matrix times vector for an n × n matrix with `per_row` entries in each row at random places.
     * `format` is dense, coo, csr or csc.
     */
    static matrixVector(n: number, per_row: number, format: string): BenchJob;
    /**
     * Product of two n × n matrices with one of the loop orders ijk, ikj, jki and blocked.
     */
    static product(n: number, order: string, double: boolean): BenchJob;
    /**
     * Repeats the work.
     */
    run(times: number): number;
    /**
     * Adds n numbers. `method` is naive (one by one), lanes (several at a time) or kahan.
     */
    static sum(n: number, method: string, double: boolean): BenchJob;
    /**
     * Memory of the numbers that the work reads, in bytes.
     */
    readonly bytes: number;
    /**
     * Additions and multiplications in one repetition.
     */
    readonly operations: number;
}

/**
 * A function to look at: a formula that somebody typed in, or one from a real problem.
 */
export class Curve {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Integral with Simpson's rule on pieces that adapt to the curve: the value, the estimated
     * error, the number of places, 1 if the tolerance was reached, and then the start and end of
     * each piece.
     */
    adaptive(a: number, b: number, tol: number, max_places: number): Float64Array;
    /**
     * Pieces of a to b in which the function changes its sign, two numbers for each.
     */
    brackets(a: number, b: number, n: number): Float64Array;
    /**
     * Length of a hanging cable per meter of ground, over the distance from the middle.
     */
    static cable(span: number, tightness: number): Curve;
    /**
     * Slope at x from nearby values: forward, central or richardson with the step h.
     */
    difference(kind: string, x: number, h: number): number;
    /**
     * Way on an ellipse per radian.
     */
    static ellipse(a: number, b: number): Curve;
    /**
     * A formula in x.
     */
    static formula(text: string): Curve;
    /**
     * Integral from a to b with n places. The rule is trapezoid, simpson (n is odd) or gauss.
     */
    integral(rule: string, a: number, b: number, n: number): number;
    /**
     * Kepler's equation for a moment `mean` of the orbit, from 0 to 2π. Zero at the angle of the
     * planet.
     */
    static kepler(eccentricity: number, mean: number): Curve;
    /**
     * Force on the handle of an air pump in N, over the way in m.
     */
    static pump(area: number, length: number): Curve;
    /**
     * Steps of a root finder: bisection, secant, newton or brent. Six numbers for each step: the
     * new place, the value there, the kind of the step (0 middle, 1 secant, 2 tangent, 3 parabola),
     * the two places that it came from, and how often the function was computed until then.
     *
     * Newton's method starts at `guess`. Without a formula for the slope, it takes a central
     * difference, which costs two more values. Near the root, rounding errors can send Newton's
     * method and the secant method around in circles; the list ends where that starts.
     */
    rootSteps(method: string, a: number, b: number, guess: number, max_steps: number): Float64Array;
    /**
     * The root between a and b, as exactly as `f64` allows. Not a number if the function has the
     * same sign at both ends.
     */
    root(a: number, b: number): number;
    /**
     * Values at n + 1 places from a to b.
     */
    samples(a: number, b: number, n: number): Float64Array;
    /**
     * Height above the target at which a ball passes, in m, over the angle in degrees.
     */
    static shot(speed: number, distance: number, rise: number, drag: number): Curve;
    /**
     * The exact slope, or not a number if there is no formula for it.
     */
    slope(x: number): number;
    /**
     * Way of a sprinter in m, over the time in s. Its slope is the speed.
     */
    static sprint(top_speed: number, rise_time: number): Curve;
    value(x: number): number;
}

/**
 * Clocks that add the length of a frame again and again.
 */
export class FrameClock {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Draws some frames and returns three times in seconds: the right one, the sum in `f32`, and
     * the sum in `f32` with Kahan summation.
     */
    advance(frames: number): Float64Array;
    /**
     * Clocks at zero for a number of frames per second.
     */
    constructor(rate: number);
}

/**
 * Label for DBSCAN noise points (not assigned to any cluster).
 * In JS this is the maximum 32-bit unsigned value when cast from u32.
 */
export function NOISE_LABEL(): number;

/**
 * Something that changes with time, with all methods to follow it.
 */
export class OdeLab {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * A cup of coffee and a thermometer in it. Temperatures in °C, time constants in s.
     */
    static coffee(hot: number, room: number, cup: number, thermometer: number): OdeLab;
    /**
     * An illness that makes immune.
     */
    static epidemic(infected_by_one: number, ill_days: number, first: number): OdeLab;
    /**
     * y' = f(t, y) from a formula in t and y.
     */
    static formula(text: string, start: number): OdeLab;
    /**
     * Hares and lynxes, with the four rates of the Lotka-Volterra model.
     */
    static hares(births: number, hunting: number, deaths: number, feeding: number, hares: number, lynxes: number): OdeLab;
    /**
     * A pendulum. The length is in m, the angle at the start in degrees.
     */
    static pendulum(length: number, degrees: number): OdeLab;
    /**
     * How fast each number of the state changes at a time.
     */
    rate(t: number, y: Float64Array | number[]): Float64Array;
    /**
     * Follows the problem from time 0 with n steps up to `end`. The method is euler, heun, rk4,
     * adaptive, implicit or bdf2. For adaptive, `tol` replaces the number of steps.
     */
    run(method: string, end: number, n: number, tol: number): OdePath;
    /**
     * The path at n + 1 times up to `end`, from the formula if there is one, or else with a tiny
     * tolerance.
     */
    truth(end: number, n: number): OdePath;
}

/**
 * The path of a differential equation.
 */
export class OdePath {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * One number of the state at all times.
     */
    y(index: number): Float64Array;
    /**
     * How often f was computed.
     */
    readonly calls: number;
    /**
     * The times.
     */
    readonly t: Float64Array;
}

/**
 * A sparse matrix with everything that the page shows of it.
 */
export class SparseLab {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Memory in bytes as dense, COO, CSR and CSC matrix of `f64`.
     */
    bytes(): Float64Array;
    /**
     * The entries in the order in which they arrive, three numbers for each: row, column, value.
     */
    entries(): Float64Array;
    /**
     * Matrix from a list of entries, three numbers for each: row, column, value.
     */
    static fromEntries(rows: number, cols: number, entries: Float64Array | number[]): SparseLab;
    /**
     * Matrix of the heat in a plate of `width` × `height` cells.
     */
    static plate(width: number, height: number): SparseLab;
    /**
     * Place of each entry in the arrays of CSR or CSC: the next free one of its row or column.
     */
    slots(by_column: boolean): Uint32Array;
    /**
     * Solves matrix · x = `right` with conjugate gradients. The matrix must be symmetric and
     * positive definite, as the one of the plate is.
     */
    solve(right: Float64Array | number[]): Float64Array;
    /**
     * Where each row starts in the arrays of CSR, or each column in those of CSC, and at the end
     * the count of all entries.
     */
    starts(by_column: boolean): Uint32Array;
    /**
     * The product with a vector, step by step. Four numbers for each entry, in the order in which
     * the loop reaches it: its place in the arrays, its row, its column, and the sum of its row
     * after the step. `format` is coo, csr or csc.
     */
    timesSteps(x: Float64Array | number[], format: string): Float64Array;
}

/**
 * Something to time. It prepares its numbers once, and `run` repeats the work.
 */
export class SpeedJob {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The product of two n × n matrices with 32-bit numbers, on the processor.
     */
    static product(n: number): SpeedJob;
    /**
     * Repeats the work.
     */
    run(times: number): number;
    /**
     * A loop over vectors with `n` numbers: add, scale or dot. `way` is "one" for one number at a
     * time, "plain" for the plain loop of the library, which the compiler may turn into lanes, or
     * "lanes" for the loop of the library with lanes.
     */
    static vector(name: string, n: number, double: boolean, way: string): SpeedJob;
    /**
     * Memory of the numbers that the work reads and writes, in bytes.
     */
    readonly bytes: number;
}

/**
 * The steps of a matrix product with groups of workers.
 */
export class TiledSteps {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Multiplies A (m × k) and B (k × n), both column by column, with groups of `size` × `size`.
     */
    constructor(m: number, k: number, n: number, a: Float32Array | number[], b: Float32Array | number[], size: number);
    /**
     * Two numbers: 0 for fetching, 1 for multiplying or 2 for writing, and the index in k.
     */
    phase(step: number): Uint32Array;
    /**
     * The products of a step, column by column.
     */
    products(step: number): Float32Array;
    /**
     * The sums after a step, column by column.
     */
    sums(step: number): Float32Array;
    /**
     * Steps of each group.
     */
    readonly count: number;
    /**
     * Numbers that all workers together read from A and B.
     */
    readonly reads: number;
}

/**
 * Result of A*: path from start to goal, total distance, and predecessors.
 */
export class WasmAstarResult {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Total distance from start to goal; `Infinity` if no path.
     */
    getDist(): number;
    /**
     * Path from start to goal (empty if no path). Includes both start and goal.
     */
    getPath(): Uint32Array;
    /**
     * Predecessor on shortest path; -1 for start or unreachable.
     */
    getPredecessors(): Int32Array;
    /**
     * Reconstruct path from start to `target`. Returns array of node indices, or empty if unreachable.
     */
    pathTo(target: number): Uint32Array;
}

/**
 * Result of BFS: visit order and depth per node.
 */
export class WasmBfsResult {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Depth from source (usize::MAX for unreachable).
     */
    getDepth(): Uint32Array;
    /**
     * Visit order (nodes in discovery order).
     */
    getOrder(): Uint32Array;
}

/**
 * Camera and projection matrix builders (4×4, column-major).
 */
export class WasmCg {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Left-handed look-at view matrix.
     */
    static lookAtLh(eye_x: number, eye_y: number, eye_z: number, target_x: number, target_y: number, target_z: number, up_x: number, up_y: number, up_z: number): WasmMatrix32;
    /**
     * Right-handed look-at view matrix: eye (x,y,z), target (x,y,z), up (x,y,z).
     */
    static lookAtRh(eye_x: number, eye_y: number, eye_z: number, target_x: number, target_y: number, target_z: number, up_x: number, up_y: number, up_z: number): WasmMatrix32;
    /**
     * Orthographic projection: left, right, bottom, top, near, far.
     */
    static newOrthographic(left: number, right: number, bottom: number, top: number, near: number, far: number): WasmMatrix32;
    /**
     * Perspective projection: aspect = width/height, fov_y_rad vertical FOV (radians), near/far positive.
     */
    static newPerspective(aspect: number, fov_y_rad: number, near: number, far: number): WasmMatrix32;
    /**
     * Translation matrix with (x, y, z).
     */
    static newTranslation(x: number, y: number, z: number): WasmMatrix32;
}

/**
 * Cholesky decomposition: A = L L^T for symmetric positive definite A.
 */
export class WasmCholesky {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Lower triangular factor L (A = L L^T).
     */
    getL(): WasmMatrix;
    /**
     * Compute Cholesky decomposition of matrix A. A must be square and symmetric positive definite.
     */
    constructor(a: WasmMatrix);
    /**
     * Solve Ax = b where A = L L^T. Returns x.
     */
    solve(b: WasmVector): WasmVector;
}

/**
 * The steps of a Cholesky decomposition, column by column.
 */
export class WasmCholeskySteps {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * "start", "root", "divide", "subtract" or "stop".
     */
    action(step: number): string;
    /**
     * The column that a step works on.
     */
    column(step: number): number;
    /**
     * A direction in which xᵀAx is not positive, if the decomposition stopped.
     */
    downhill(): Float64Array | undefined;
    /**
     * L as far as it is known after a step.
     */
    l(step: number): Float64Array;
    /**
     * Decomposes the symmetric n × n matrix `a`.
     */
    constructor(n: number, a: Float64Array | number[]);
    /**
     * What is left of A after a step.
     */
    rest(step: number): Float64Array;
    /**
     * Solves A x = b. Returns y of L y = b and then x, or nothing if the decomposition stopped.
     */
    solve(b: Float64Array | number[]): Float64Array | undefined;
    /**
     * Number of steps, with the start.
     */
    readonly length: number;
}

/**
 * A cloud of points with its principal components.
 */
export class WasmCloud {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * One component after the other, each with length 1.
     */
    components(): Float64Array;
    /**
     * The middle of the cloud.
     */
    mean(): Float64Array;
    /**
     * `size` is the count of numbers for each point.
     */
    constructor(points: Float64Array | number[], size: number);
    /**
     * The variance along any direction.
     */
    spreadAlong(direction: Float64Array | number[]): number;
    /**
     * The variance along each component.
     */
    spreads(): Float64Array;
}

/**
 * A graph coloring, node by node.
 */
export class WasmColoringSteps {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The color that it gets.
     */
    colors(): Uint32Array;
    /**
     * The colors of its neighbors.
     */
    forbidden(i: number): Uint32Array;
    /**
     * `pairs` has two nodes for each edge, and `order` has all nodes in the order in which the greedy
     * coloring takes them. With `dsatur`, the algorithm chooses the order.
     */
    constructor(pairs: Uint32Array | number[], order: Uint32Array | number[], dsatur: boolean);
    /**
     * The node that each step colors.
     */
    nodes(): Uint32Array;
    /**
     * How many different colors each node saw around it before a step. Only for `DSatur`.
     */
    saturation(i: number): Uint32Array;
}

/**
 * Result of D* Lite: path from start to goal and total distance.
 */
export class WasmDStarLiteResult {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Total distance from start to goal; `Infinity` if no path.
     */
    getDist(): number;
    /**
     * Path from start to goal (empty if no path). Includes both start and goal.
     */
    getPath(): Uint32Array;
}

/**
 * Damped least squares, min ‖Ax − b‖² + λ²‖x‖², with the numbers on the way.
 */
export class WasmDampedSteps {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * AAᵀ + λ²I.
     */
    damped(): Float64Array;
    /**
     * Solves with the damping `lambda`. Without damping, it can fail for a singular matrix.
     */
    constructor(rows: number, cols: number, a: Float64Array | number[], b: Float64Array | number[], lambda: number);
    /**
     * AAᵀ.
     */
    square(): Float64Array;
    /**
     * The answer x = Aᵀy.
     */
    x(): Float64Array;
    /**
     * The solution of (AAᵀ + λ²I) y = b.
     */
    y(): Float64Array;
    /**
     * ‖Ax − b‖.
     */
    readonly error: number;
    /**
     * ‖x‖.
     */
    readonly size: number;
}

/**
 * Result of DBSCAN clustering: labels (cluster index or noise).
 */
export class WasmDbscan {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Cluster label for each sample (0, 1, ...) or `NOISE_LABEL` for noise.
     */
    getLabels(): Uint32Array;
    /**
     * Whether sample `i` is classified as noise.
     */
    isNoise(i: number): boolean;
    /**
     * Number of clusters (excluding noise).
     */
    nClusters(): number;
    /**
     * Run DBSCAN on data matrix (rows = samples, cols = features).
     * Points within `eps` (Euclidean) are neighbors; core points have at least `min_pts` neighbors.
     */
    constructor(data: WasmMatrix, eps: number, min_pts: number);
}

/**
 * DBSCAN for points in the plane, with its steps.
 */
export class WasmDbscanSteps {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * How many points are in each circle.
     */
    counts(): Uint32Array;
    /**
     * How many points a circle around each corner of a grid has. `edge` is the size of a cell.
     */
    density(area: Float64Array | number[], columns: number, rows: number, edge: number): Float32Array;
    /**
     * The group of each point, or -1 for noise.
     */
    labels(): Int32Array;
    /**
     * The points in the circle around point `i`, with itself.
     */
    neighbors(i: number): Uint32Array;
    constructor(points: Float64Array | number[], eps: number, min_pts: number);
    /**
     * The core point of a step, its group, and the points that it reaches first.
     */
    step(k: number): Uint32Array;
    /**
     * Number of steps in which a group grows.
     */
    readonly length: number;
}

/**
 * Result of Dijkstra: distances and predecessors.
 */
export class WasmDijkstraResult {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Distance from source to `target`; `Infinity` if unreachable.
     */
    distanceTo(target: number): number;
    /**
     * Distance from source to each node (`Infinity` if unreachable).
     */
    getDistances(): Float64Array;
    /**
     * Predecessor on shortest path; `null` for source or unreachable.
     * Returns -1 for null (JS doesn't have Option<usize>).
     */
    getPredecessors(): Int32Array;
    /**
     * Reconstruct path from source to `target`. Returns array of node indices, or empty if unreachable.
     */
    pathTo(target: number): Uint32Array;
}

/**
 * A search with Dijkstra's algorithm, node by node.
 */
export class WasmDijkstraSteps {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The node before each node on its way, or −1.
     */
    before(i: number): Int32Array;
    /**
     * The distances after a step.
     */
    distances(i: number): Float64Array;
    /**
     * `roads` has two nodes and a length for each road, and `lanes` is 2 for roads in both directions.
     * Lengths below 0 are allowed, and the search stops after many steps if it would never end.
     */
    constructor(nodes: number, roads: Float64Array | number[], lanes: number, start: number);
    /**
     * The node that each step takes out of the list.
     */
    nodes(): Uint32Array;
    /**
     * The nodes in the list after a step, nearest first.
     */
    waiting(i: number): Uint32Array;
}

/**
 * Distance metric functions.
 */
export class WasmDistance {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Chebyshev (L-infinity) distance between two vectors.
     */
    static chebyshev(a: WasmVector, b: WasmVector): number;
    /**
     * Cosine distance between two vectors (1 - cosine_similarity).
     */
    static cosineDistance(a: WasmVector, b: WasmVector): number;
    /**
     * Cosine similarity between two vectors (1 = identical direction, 0 = orthogonal, -1 = opposite).
     */
    static cosineSimilarity(a: WasmVector, b: WasmVector): number;
    /**
     * Manhattan (L1) distance between two vectors.
     */
    static manhattan(a: WasmVector, b: WasmVector): number;
    /**
     * Minkowski distance with exponent p.
     */
    static minkowski(a: WasmVector, b: WasmVector, p: number): number;
}

/**
 * Dual quaternion for rigid transforms (rotation + translation), usable from JavaScript.
 */
export class WasmDualQuat {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Create from 8 components: [real_w, real_x, real_y, real_z, dual_w, dual_x, dual_y, dual_z].
     */
    static fromArray(data: Float32Array | number[]): WasmDualQuat;
    /**
     * Build from rotation quaternion (4 components w,x,y,z) and translation (3 components x,y,z).
     */
    static fromRotationAndTranslation(quat: Float32Array | number[], t: Float32Array | number[]): WasmDualQuat;
    /**
     * Identity rigid transform.
     */
    static identity(): WasmDualQuat;
    /**
     * Compose with another dual quaternion: this * other.
     */
    mul(other: WasmDualQuat): WasmDualQuat;
    /**
     * Return components as array [real_w, real_x, real_y, real_z, dual_w, dual_x, dual_y, dual_z].
     */
    toArray(): Float32Array;
    /**
     * Extract 4×4 rigid transform matrix.
     */
    toMatrix4(): WasmMatrix32;
    /**
     * Transform a 3D point (x, y, z). Returns [x', y', z'].
     */
    transformPoint(x: number, y: number, z: number): Float32Array;
}

/**
 * A curve with two numbers a and b that has to go through points.
 */
export class WasmFit {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Heights of the curve at `count` places from `from` to `to`.
     */
    curve(a: number, b: number, from: number, to: number, count: number): Float64Array;
    /**
     * `fading`, `filling` or `wave`, and the points as pairs of t and height.
     */
    constructor(curve: string, points: Float64Array | number[]);
    /**
     * A picture of that sum, from 0 to 1, with a from left to right and b from below to above. It is
     * flat where the sum is far above the one of a curve that is 0 everywhere.
     */
    picture(area: Float64Array | number[], columns: number, rows: number): Float32Array;
    /**
     * The first step for each damping: its two numbers and the sum of squares behind it.
     */
    stepsFor(a: number, b: number, dampings: Float64Array | number[]): Float64Array;
    /**
     * Sum of the squared distances between the curve and the points.
     */
    sumOfSquares(a: number, b: number): number;
    /**
     * The tries of Levenberg-Marquardt. Each one has a and b, the sum of squares, the damping, the step
     * for a and b, and the sum of squares behind the step. It is taken if this is smaller.
     */
    tries(a: number, b: number, damping: number, count: number): Float64Array;
}

/**
 * Directed weighted graph for pathfinding (Dijkstra, A*).
 */
export class WasmGraph {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Add an undirected edge between `u` and `v` with weight `w`.
     */
    addEdgeUndirected(u: number, v: number, w: number): void;
    /**
     * Add a directed edge from `u` to `v` with weight `w`.
     */
    addEdge(u: number, v: number, w: number): void;
    /**
     * Run A* from `start` to `goal` with Manhattan heuristic for a grid (node index = row*cols + col).
     * Use on a graph built with [`fromGrid2d`](Self::fromGrid2d). Much faster than Dijkstra when only one path is needed.
     */
    astarGrid(_rows: number, cols: number, start: number, goal: number): WasmAstarResult;
    /**
     * Run A* from `start` to `goal` with Euclidean heuristic from node coordinates.
     * `coords` must have rows = `num_nodes` and cols = 2 or 3 (x,y or x,y,z).
     */
    astarWithCoords(start: number, goal: number, coords: WasmMatrix): WasmAstarResult;
    /**
     * Run A* from `start` to `goal` with zero heuristic (equivalent to Dijkstra).
     */
    astar(start: number, goal: number): WasmAstarResult;
    /**
     * BFS from source. Treats graph as undirected.
     */
    bfs(source: number): WasmBfsResult;
    /**
     * DFS postorder from source. Treats graph as undirected.
     */
    dfsPostorder(source: number): Uint32Array;
    /**
     * DFS preorder from source. Treats graph as undirected.
     */
    dfsPreorder(source: number): Uint32Array;
    /**
     * Run Dijkstra from `source`. Returns distances and predecessors.
     */
    dijkstra(source: number): WasmDijkstraResult;
    /**
     * DSatur vertex coloring. Returns array of color indices (one per node).
     */
    dsaturColoring(): Uint32Array;
    /**
     * Run D* Lite (one-shot replan) from `start` to `goal`. Mutates the graph internally.
     */
    dstarLite(start: number, goal: number): WasmDStarLiteResult;
    /**
     * Build a graph from a flat edge list: `[u0, v0, w0, u1, v1, w1, ...]` (u→v with weight w).
     */
    static fromEdges(n: number, edges: Float64Array | number[]): WasmGraph;
    /**
     * Build an undirected 4-connected grid graph with per-edge weights.
     * `weights` order: horizontal edges row-by-row (`rows * (cols - 1)`), then vertical
     * edges column-by-column (`(rows - 1) * cols`). Length must equal
     * `2 * rows * cols - rows - cols`. Use with [`astarGrid`](Self::astarGrid) for pathfinding.
     */
    static fromGrid2dEdgeWeights(rows: number, cols: number, weights: Float64Array | number[]): WasmGraph;
    /**
     * Build an undirected 4-connected grid graph with `rows * cols` nodes (unit weight).
     * Node index = `r * cols + c`. Use with [`astarGrid`](Self::astarGrid) for fast pathfinding.
     */
    static fromGrid2d(rows: number, cols: number): WasmGraph;
    /**
     * Greedy vertex coloring. Returns array of color indices (one per node).
     */
    greedyVertexColoring(): Uint32Array;
    /**
     * Returns 2-coloring if bipartite, or `null` if graph has odd cycle.
     */
    isBipartite(): Uint32Array | undefined;
    /**
     * Create a graph with `n` nodes and no edges.
     */
    constructor(n: number);
    /**
     * Total number of directed edges.
     */
    numEdges(): number;
    /**
     * Number of nodes.
     */
    numNodes(): number;
}

/**
 * A height map that a page draws and paints on.
 */
export class WasmHeightMap {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Red, green and blue for each corner: `land`, `viridis`, or `height` for `heightToRgb`.
     */
    colors(palette: string): Uint8Array;
    /**
     * Lines of equal height at `count` heights between 0 and 1, in pieces with x and y of both ends.
     */
    contours(count: number): Float32Array;
    /**
     * A small map from its heights, row by row.
     */
    static from(columns: number, spacing: number, heights: Float64Array | number[]): WasmHeightMap;
    /**
     * All heights, row by row.
     */
    heights(): Float32Array;
    /**
     * The light at each corner, from 0 to 1.
     */
    light(x: number, y: number, z: number): Float32Array;
    /**
     * Heights from 0 to 1 over a rectangle: `hills`, `waves`, `cliff` or `flat`. The grid has at most
     * 200 × 200 corners.
     */
    constructor(kind: string, columns: number, rows: number, width: number);
    /**
     * The direction that points away from the ground, for each corner.
     */
    normals(): Float32Array;
    /**
     * Paints with a soft brush.
     */
    raise(x: number, y: number, radius: number, amount: number): void;
    /**
     * Three corners for each triangle.
     */
    triangles(): Uint32Array;
}

/**
 * The steps of a QR decomposition with Householder mirrors.
 */
export class WasmHouseholderSteps {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The right side b after so many mirrors.
     */
    c(mirrors: number): Float64Array;
    /**
     * The distance that is left for the best x.
     */
    distance(): number;
    /**
     * Decomposes the matrix `a` and applies the same mirrors to `b`.
     */
    constructor(rows: number, cols: number, a: Float64Array | number[], b: Float64Array | number[]);
    /**
     * Unit vector at a right angle to a mirror, or zeros if no mirror is needed.
     */
    normal(mirror: number): Float64Array;
    /**
     * The product of so many mirrors. After the last one it is Q.
     */
    q(mirrors: number): Float64Array;
    /**
     * The matrix after so many mirrors. After the last one it is R.
     */
    r(mirrors: number): Float64Array;
    /**
     * The best x, or nothing if a column is a combination of the others.
     */
    solve(): Float64Array | undefined;
    /**
     * The entry on the diagonal of R that a mirror makes.
     */
    target(mirror: number): number;
    /**
     * Number of mirrors.
     */
    readonly length: number;
}

/**
 * Result of K-means clustering: labels and centroids.
 */
export class WasmKmeans {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Centroid matrix (k rows × features columns).
     */
    getCentroids(): WasmMatrix;
    /**
     * Cluster label for each sample (0 to k-1).
     */
    getLabels(): Uint32Array;
    /**
     * Number of clusters.
     */
    nClusters(): number;
    /**
     * Run K-means on data matrix (rows = samples, cols = features).
     * `k` is the number of clusters. `max_iters` is maximum iterations (0 = 300).
     */
    constructor(data: WasmMatrix, k: number, max_iters: number);
}

/**
 * The ground that a search walks on.
 */
export class WasmLandscape {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The height at a place and the slope there.
     */
    at(x: number, y: number): Float64Array;
    /**
     * A stretched and turned bowl, with its lowest place at (x, y).
     */
    static bowl(stretch: number, tilt: number, x: number, y: number): WasmLandscape;
    /**
     * Heights along a line: `count` places from (x, y) to (x + dx, y + dy).
     */
    cut(x: number, y: number, dx: number, dy: number, count: number): Float64Array;
    /**
     * The places of a gradient descent, each with x, y and height. With one try, every step has the
     * first length.
     */
    descend(x: number, y: number, promise: number, shrink: number, first: number, tries: number, steps: number): Float64Array;
    /**
     * The steps of L-BFGS-B in a box. Each one has x, y, the height, the slope, the direction, the
     * length, and for both variables whether a side of the box holds it (1) or not (0). The last one is
     * the end, without a direction.
     */
    inBox(x: number, y: number, low: Float64Array | number[], high: Float64Array | number[]): Float64Array;
    /**
     * The tries of a backtracking line search, each with its length and its height. The last one is the
     * length that it returns.
     */
    lineSearch(x: number, y: number, dx: number, dy: number, promise: number, shrink: number, first: number, tries: number): Float64Array;
    /**
     * `banana`, `hills`, `four` or `eggs`.
     */
    constructor(name: string);
    /**
     * A picture of the heights, from 0 to 1.
     */
    picture(area: Float64Array | number[], columns: number, rows: number): Float32Array;
}

/**
 * A picture as a sum of layers: the singular values and vectors of its matrix of gray values.
 */
export class WasmLayers {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Decomposes a picture of `rows` × `cols` gray values.
     */
    constructor(rows: number, cols: number, picture: Float64Array | number[]);
    /**
     * The singular values, the largest first.
     */
    sigma(): Float64Array;
    /**
     * The sum of the first `count` layers.
     */
    sum(count: number): Float64Array;
}

/**
 * Result of L-BFGS-B: best position, cost, and iterations.
 */
export class WasmLbfgsbResult {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Cost at best position.
     */
    getBestCost(): number;
    /**
     * Best position found (within bounds).
     */
    getBestPosition(): Float64Array;
    /**
     * Number of iterations performed.
     */
    getIterations(): number;
}

/**
 * Result of Levenberg-Marquardt.
 */
export class WasmLmResult {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    getBestPosition(): Float64Array;
    getIterations(): number;
    getResidualNormSq(): number;
}

/**
 * LU decomposition: P A = L U for general square A.
 */
export class WasmLu {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Determinant of the original matrix.
     */
    determinant(): number;
    /**
     * Combined LU factor (L unit lower, U upper).
     */
    getLU(): WasmMatrix;
    /**
     * Compute LU decomposition of matrix A. A must be square and non-singular.
     */
    constructor(a: WasmMatrix);
    /**
     * Solve Ax = b. Returns x.
     */
    solve(b: WasmVector): WasmVector;
}

/**
 * A dense matrix accessible from JavaScript.
 */
export class WasmMatrix {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Matrix addition.
     */
    add(other: WasmMatrix): WasmMatrix;
    /**
     * Damped least-squares: minimize ‖Ax − b‖² + λ²‖x‖² for (generally rectangular) A.
     * Returns x or an error if the normal-equations system is singular.
     */
    dampedLeastSquares(b: WasmVector, lambda_sq: number): WasmVector;
    /**
     * Create a matrix from a flat array (column-major order).
     */
    static fromArray(rows: number, cols: number, data: Float64Array | number[]): WasmMatrix;
    /**
     * Get element at (i, j).
     */
    get(i: number, j: number): number;
    /**
     * Create an identity matrix.
     */
    static identity(n: number): WasmMatrix;
    /**
     * Matrix-vector multiplication.
     */
    mulVector(v: WasmVector): WasmVector;
    /**
     * Matrix multiplication.
     */
    mul(other: WasmMatrix): WasmMatrix;
    /**
     * Create a new zero matrix with given dimensions (column-major).
     */
    constructor(rows: number, cols: number);
    /**
     * Scalar multiplication.
     */
    scale(scalar: number): WasmMatrix;
    /**
     * Set element at (i, j).
     */
    set(i: number, j: number, value: number): void;
    /**
     * Solve Ax = b for square matrix A. Returns x or an error if A is singular or not square.
     */
    solve(b: WasmVector): WasmVector;
    /**
     * Matrix subtraction.
     */
    sub(other: WasmMatrix): WasmMatrix;
    /**
     * Async economical SVD. Returns a Promise that resolves to U, V, and sigma. Runs the same
     * CPU SVD; use for loading states. For very large matrices, run sync svdEcon() in a Web Worker.
     */
    svdEconAsync(): Promise<any>;
    /**
     * Economical SVD: returns U, V, and singular values sigma (min(m,n) components).
     */
    svdEcon(): WasmSvd;
    /**
     * Return data as a flat Float64Array (column-major).
     */
    toArray(): Float64Array;
    /**
     * Transpose the matrix (returns new matrix).
     */
    transpose(): WasmMatrix;
    /**
     * Get the number of columns.
     */
    readonly cols: number;
    /**
     * Get the number of rows.
     */
    readonly rows: number;
}

/**
 * A 32-bit float matrix for 3D graphics operations.
 */
export class WasmMatrix32 {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Matrix addition (element-wise). Same dimensions required.
     */
    add(other: WasmMatrix32): WasmMatrix32;
    /**
     * Create a matrix from a flat array (column-major order).
     */
    static fromArray(rows: number, cols: number, data: Float32Array | number[]): WasmMatrix32;
    /**
     * Get element at (i, j).
     */
    get(i: number, j: number): number;
    /**
     * Create a 4x4 identity matrix.
     */
    static identity4(): WasmMatrix32;
    /**
     * Inverse for 4×4 matrices (e.g. view/model). Errors if not 4×4.
     */
    inverse(): WasmMatrix32;
    /**
     * Like `matmulF32Cpu`. Calls `progressCallback` with the share that is done, from 0 to 1.
     */
    matmulF32CpuWithProgress(other: WasmMatrix32, progress_callback: Function): WasmMatrix32;
    /**
     * Matrix multiplication that never uses the GPU, for a fair comparison of both.
     */
    matmulF32Cpu(other: WasmMatrix32): WasmMatrix32;
    /**
     * Matrix-vector product y = A × x. x must have length cols(); returns vector of length rows().
     */
    mulVectorF32(x: Float32Array | number[]): Float32Array;
    /**
     * Matrix multiplication.
     */
    mul(other: WasmMatrix32): WasmMatrix32;
    /**
     * Create a new zero matrix with given dimensions.
     */
    constructor(rows: number, cols: number);
    /**
     * Create a 4x4 rotation matrix from Euler angles (radians).
     */
    static rotation(rx: number, ry: number, rz: number): WasmMatrix32;
    /**
     * Matrix scaling: returns scalar * this.
     */
    scale(scalar: number): WasmMatrix32;
    /**
     * Set element at (i, j).
     */
    set(i: number, j: number, value: number): void;
    /**
     * Return data as a flat array.
     */
    toArray(): Float32Array;
    /**
     * Transform a 3D point (x, y, z) by this 4×4 matrix. Returns [x', y', z'].
     */
    transformPoint(x: number, y: number, z: number): Float32Array;
    /**
     * Transform a 3D direction (x, y, z) by the 3×3 part only (no translation).
     */
    transformVector(x: number, y: number, z: number): Float32Array;
    /**
     * Transpose (returns new matrix).
     */
    transpose(): WasmMatrix32;
    /**
     * Get the number of columns.
     */
    readonly cols: number;
    /**
     * Get the number of rows.
     */
    readonly rows: number;
}

/**
 * A Monte Carlo run that goes on whenever the page asks for it.
 */
export class WasmMonteCarlo {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * `ball` counts points in a disk (2 dimensions) or a ball (3). `hill`, `waves` and `peak` are
     * functions of one or two numbers.
     */
    constructor(kind: string, dimensions: number, seed: number);
    /**
     * The number of points, the average value, the estimate and its standard error.
     */
    numbers(): Float64Array;
    /**
     * Adds `count` points. Returns the last `keep` of them, each with its coordinates and its value.
     */
    throw(count: number, keep: number): Float64Array;
    /**
     * What the estimate should be.
     */
    readonly truth: number;
}

/**
 * ODE result: t and y arrays.
 */
export class WasmOdeResult {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    getT(): Float64Array;
    getYAt(i: number): Float64Array | undefined;
    getY(): Float64Array;
}

/**
 * Result of PCA: mean, components, and explained variance.
 */
export class WasmPca {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Principal components matrix (features × components); each column is a PC.
     */
    getComponents(): WasmMatrix;
    /**
     * Explained variance for each component.
     */
    getExplainedVariance(): WasmVector;
    /**
     * Mean vector (one per feature).
     */
    getMean(): WasmVector;
    /**
     * Number of components.
     */
    nComponents(): number;
    /**
     * Run PCA on data matrix (rows = samples, cols = features).
     * Returns mean, principal components, and explained variance.
     * If `n_components` is 0, all components are kept.
     */
    constructor(data: WasmMatrix, n_components: number);
    /**
     * Project f32 data onto principal components using GPU matmul. Returns a Promise that resolves
     * to the projected matrix (samples × components) or null if GPU is not available or fails.
     * Call after initGpuAsync(). Falls back to sync transform() with f64 data if result is null.
     */
    transformF32GpuAsync(data: WasmMatrix32): Promise<any>;
    /**
     * Project data onto principal components. Returns projected matrix (samples × components).
     */
    transform(data: WasmMatrix): WasmMatrix;
}

/**
 * Perlin noise whose arrows can be turned.
 */
export class WasmPerlin {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The arrow at a corner of the grid.
     */
    arrow(column: number, row: number): Float64Array;
    /**
     * Starts with the arrows of `perlin2d`.
     */
    constructor();
    /**
     * The noise in the middle of each cell of a picture, row by row from the top.
     */
    picture(area: Float64Array | number[], columns: number, rows: number): Float32Array;
    /**
     * The numbers of `PerlinSteps` without the arrows: cell, place, products, blend, sides and value.
     */
    steps(x: number, y: number): Float64Array;
    /**
     * Gives a corner another arrow.
     */
    turn(column: number, row: number, x: number, y: number): void;
}

/**
 * Result of PSO: best position, cost, and iterations.
 */
export class WasmPsoResult {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Cost at best position.
     */
    getBestCost(): number;
    /**
     * Best position found.
     */
    getBestPosition(): Float64Array;
    /**
     * Number of iterations performed.
     */
    getIterations(): number;
}

/**
 * Result of PSO with per-iteration global best (for trajectory visualization).
 */
export class WasmPsoResultWithHistory {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    getBestCost(): number;
    getBestPosition(): Float64Array;
    /**
     * Global best cost at each iteration.
     */
    getHistoryCosts(): Float64Array;
    /**
     * Global best position at each iteration, row-major: [iter0_x0, iter0_x1, ..., iter1_x0, ...].
     */
    getHistoryPositions(): Float64Array;
    getIterations(): number;
}

/**
 * QR decomposition: A = Q R.
 */
export class WasmQr {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Orthonormal factor Q.
     */
    getQ(): WasmMatrix;
    /**
     * Upper triangular factor R.
     */
    getR(): WasmMatrix;
    /**
     * Compute QR decomposition of matrix A. A must have rows >= cols.
     */
    constructor(a: WasmMatrix);
    /**
     * Solve min ||Ax - b|| for least squares. Returns x.
     */
    solve(b: WasmVector): WasmVector;
}

/**
 * The steps of one repair.
 */
export class WasmRepairSteps {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The distance of each square after a step.
     */
    distances(i: number): Float64Array;
    /**
     * What happens to it: 0 for a shorter distance, 1 for one that was too short, 2 for later.
     */
    kinds(): Uint8Array;
    /**
     * The square that each step takes out of the queue.
     */
    nodes(): Uint32Array;
    /**
     * The distance that the neighbors of each square promise.
     */
    promises(i: number): Float64Array;
    /**
     * The squares in the queue after a step, the next one first.
     */
    waiting(i: number): Uint32Array;
}

/**
 * A map of squares with a robot, and its plan from D* Lite. Each square is a node, row by row.
 */
export class WasmRobotPlan {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The steps from each square to the goal, as far as the robot knows them.
     */
    distances(): Float64Array;
    /**
     * How many squares a new search on the same map would look at.
     */
    newSearch(): number;
    /**
     * A map without walls.
     */
    constructor(width: number, height: number, start: number, goal: number);
    /**
     * The squares from the robot to the goal, or nothing if there is no way.
     */
    path(): Uint32Array;
    /**
     * Repairs the plan and returns the steps.
     */
    repair(): WasmRepairSteps;
    /**
     * Moves the robot to another square.
     */
    walk(square: number): void;
    /**
     * Closes a square, or opens it. The robot knows this at once, but repairs its plan later.
     */
    wall(square: number, closed: boolean): void;
}

/**
 * Result of root-finding: x, fx, iterations, converged.
 */
export class WasmRootResult {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    getConverged(): boolean;
    getFx(): number;
    getIterations(): number;
    getX(): number;
}

/**
 * Result of simplex LP solve: solution vector, objective value, and status string.
 */
export class WasmSimplexResult {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Optimal objective value (c'x).
     */
    getObjective(): number;
    /**
     * Status string: "optimal", "unbounded", or "infeasible".
     */
    getStatus(): string;
    /**
     * Solution vector x (length n).
     */
    getX(): WasmVector;
    /**
     * Solve LP in standard form: minimize c'x subject to Ax = b, x >= 0.
     * Takes objective coefficients `c`, constraint matrix `A`, and RHS `b`.
     * Returns solution vector, objective value, and status ("optimal", "unbounded", "infeasible", or error message).
     */
    constructor(c: WasmVector, a: WasmMatrix, b: WasmVector);
}

/**
 * Result of economical SVD: U (m×k), V (n×k), sigma (length k) with k = min(m, n).
 */
export class WasmSvd {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Singular values (vector).
     */
    getSigma(): WasmVector;
    /**
     * Left singular vectors U (matrix).
     */
    getU(): WasmMatrix;
    /**
     * Right singular vectors V (matrix).
     */
    getV(): WasmMatrix;
}

/**
 * The steps of a singular value decomposition.
 */
export class WasmSvdSteps {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * "start", "left", "right", "sweep" or "finish".
     */
    action(step: number): string;
    /**
     * B, which starts as A and becomes Σ.
     */
    b(step: number): Float64Array;
    /**
     * The column that a mirror from the left clears, or the row that one from the right clears.
     */
    index(step: number): number;
    /**
     * Decomposes the matrix `a`, which must not have more columns than rows.
     */
    constructor(rows: number, cols: number, a: Float64Array | number[]);
    /**
     * Unit vector at a right angle to the mirror of a step.
     */
    normal(step: number): Float64Array;
    /**
     * The turns of a sweep. Four numbers each: 1 for a turn from the right, the two columns or
     * rows, and the angle in radians.
     */
    turns(step: number): Float64Array;
    /**
     * U so far.
     */
    u(step: number): Float64Array;
    /**
     * V so far.
     */
    v(step: number): Float64Array;
    /**
     * Number of steps, with the start and the end.
     */
    readonly length: number;
}

/**
 * Linear SVM (binary classification). Train with X (rows = samples, cols = features) and labels ±1.
 */
export class WasmSvm {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Train linear SVM. Labels must be ±1 (or positive → 1, else -1). Uses default options.
     */
    static train(x: WasmMatrix, labels: Float64Array | number[]): WasmSvmResult;
}

/**
 * RBF-kernel SVM (binary classification). Train with X, labels ±1, and gamma.
 */
export class WasmSvmRbf {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Train RBF SVM. Labels ±1. Gamma controls kernel width (e.g. 0.5).
     */
    static train(x: WasmMatrix, labels: Float64Array | number[], gamma: number): WasmSvmRbfResult;
}

/**
 * Trained RBF-kernel SVM: support vectors, dual coefficients, bias, γ. Prediction via sign(Σ αᵢyᵢ K(svᵢ,x) + b).
 */
export class WasmSvmRbfResult {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Bias term.
     */
    getBias(): number;
    /**
     * RBF kernel parameter γ.
     */
    getGamma(): number;
    /**
     * Support vectors matrix (n_sv × n_features).
     */
    getSupportVectors(): WasmMatrix;
    /**
     * Predict labels for all rows of X. Returns array of +1 or -1.
     */
    predictAll(x: WasmMatrix): Float64Array;
    /**
     * Predict label for one sample: +1 or -1.
     */
    predict(sample: Float64Array | number[]): number;
}

/**
 * Trained linear SVM: weight vector and bias for prediction sign(w·x + b).
 */
export class WasmSvmResult {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Bias term.
     */
    getBias(): number;
    /**
     * Weight vector (one per feature).
     */
    getWeights(): WasmVector;
    /**
     * Predict labels for all rows of X. Returns array of +1 or -1.
     */
    predictAll(x: WasmMatrix): Float64Array;
    /**
     * Predict label for one sample: +1 or -1. `sample` is a row of features (length = n_features).
     */
    predict(sample: Float64Array | number[]): number;
}

/**
 * The training of an SVM for points in the plane.
 */
export class WasmSvmSteps {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * How much two points disagree about the place of the border.
     */
    gap(k: number): number;
    /**
     * The two numbers of w and the bias of a straight border, or nothing for a curved one.
     */
    line(k: number): Float64Array;
    /**
     * `sides` has 1 or -1 for each point. With a `gamma` of 0, the border is straight.
     */
    constructor(points: Float64Array | number[], sides: Float64Array | number[], gamma: number, strictness: number);
    /**
     * The two points that the next step changes, or nothing at the end.
     */
    pair(k: number): Uint32Array;
    /**
     * The decision value at each corner of a grid.
     */
    picture(k: number, area: Float64Array | number[], columns: number, rows: number): Float32Array;
    /**
     * The decision value at each point.
     */
    values(k: number): Float64Array;
    /**
     * The weight of each point.
     */
    weights(k: number): Float64Array;
    /**
     * Number of steps. State 0 is the start, and the state with this number is the solution.
     */
    readonly length: number;
}

/**
 * A particle swarm that moves one step at a time.
 */
export class WasmSwarm {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * The best place of the swarm and its height.
     */
    best(): Float64Array;
    /**
     * `area` has the left, lower, right and upper end, and `weights` are the ones for going on, for the
     * own best place, and for the best place of the swarm.
     */
    constructor(ground: WasmLandscape, area: Float64Array | number[], count: number, weights_: Float64Array | number[], seed: number);
    /**
     * Eight numbers for each particle, always in the same order: its place, its velocity, its height,
     * its best place, and the height there.
     */
    particles(): Float64Array;
    /**
     * Moves every particle once.
     */
    step(): void;
}

/**
 * BFS or DFS, node by node.
 */
export class WasmTraversalSteps {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * `pairs` has two nodes for each edge. `deep` is DFS, otherwise it is BFS.
     */
    constructor(nodes: number, pairs: Uint32Array | number[], start: number, deep: boolean);
    /**
     * The nodes in the order of their visits.
     */
    nodes(): Uint32Array;
    /**
     * The node from which each step found its node, or −1.
     */
    parents(): Int32Array;
    /**
     * The list after a step, with the newest entries at the end.
     */
    waiting(i: number): Uint32Array;
}

/**
 * A vector accessible from JavaScript.
 */
export class WasmVector {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Vector addition.
     */
    add(other: WasmVector): WasmVector;
    /**
     * Dot product with another vector.
     */
    dot(other: WasmVector): number;
    /**
     * Euclidean distance to another vector.
     */
    euclideanDistance(other: WasmVector): number;
    /**
     * Create a vector from a Float64Array.
     */
    static fromArray(data: Float64Array | number[]): WasmVector;
    /**
     * Get element at index.
     */
    get(i: number): number;
    /**
     * Check if empty.
     */
    isEmpty(): boolean;
    /**
     * Linear interpolation with another vector: (1 - t) * self + t * other.
     */
    lerp(other: WasmVector, t: number): WasmVector;
    /**
     * Create a new zero vector with given length.
     */
    constructor(len: number);
    /**
     * Euclidean norm.
     */
    norm(): number;
    /**
     * Scalar multiplication.
     */
    scale(scalar: number): WasmVector;
    /**
     * Set element at index.
     */
    set(i: number, value: number): void;
    /**
     * Vector subtraction.
     */
    sub(other: WasmVector): WasmVector;
    /**
     * Return data as Float64Array.
     */
    toArray(): Float64Array;
    /**
     * Get the length.
     */
    readonly len: number;
}

/**
 * Element-wise add of two f32 buffers (vectors or flat matrices) on the GPU (async).
 * Returns a Promise that resolves to Float32Array or null if GPU is not initialized or lengths differ.
 */
export function addF32GpuAsync(a: Float32Array | number[], b: Float32Array | number[]): Promise<any>;

/**
 * Apply window to signal. Returns windowed signal (signal[i] * window[i]).
 */
export function applyWindow(signal: Float64Array | number[], window: Float64Array | number[]): Float64Array;

/**
 * The ends of the arrows from `fourierArrows` at a time from 0 to 1, put end to end, as (re, im).
 */
export function arrowChain(arrows: Float64Array | number[], time: number): Float64Array;

/**
 * The sum of the arrows at `count` even times from 0 to just before 1.
 */
export function arrowSum(arrows: Float64Array | number[], count: number): Float64Array;

/**
 * A lens between a perspective (`amount` 0) and an orthographic view (`amount` 1). Things at
 * `distance` keep their size if both matrices show them equally large.
 */
export function betweenLenses(perspective: WasmMatrix32, orthographic: WasmMatrix32, distance: number, amount: number): WasmMatrix32;

/**
 * Bisection: f(a)*f(b) < 0. Returns RootResult; converged=false if invalid bracket.
 */
export function bisectionRoot(f: Function, a: number, b: number, tol: number): WasmRootResult;

/**
 * Bisection with at most `max_iter` steps.
 */
export function bisectionRootResult(f: Function, a: number, b: number, tol: number, max_iter: number): WasmRootResult;

/**
 * Blackman window.
 */
export function blackman(len: number): Float64Array;

/**
 * The curvatures of the bowl xᵀAx, the smallest first, and then its axes, one after the other.
 */
export function bowlAxes(n: number, a: Float64Array | number[]): Float64Array;

/**
 * Brent's method. f(a)*f(b) < 0.
 */
export function brentRoot(f: Function, a: number, b: number, tol: number, max_iter: number): WasmRootResult;

/**
 * Height of a hanging cable above its lowest point.
 */
export function cableHeight(span: number, tightness: number, x: number): number;

/**
 * Length of a hanging cable, from the formula.
 */
export function cableLength(span: number, tightness: number): number;

/**
 * Tightness of a cable whose lowest point is `sag` below the masts.
 */
export function cableTightness(span: number, sag: number): number;

/**
 * The part of a flat convex polygon that a camera sees. Points are x, y, z in a row.
 */
export function clipToView(view_projection: WasmMatrix32, points: Float32Array | number[]): Float32Array;

/**
 * A v as a mix of columns: for each column its part vⱼ aⱼ and the sum so far.
 */
export function columnSteps(rows: number, a: Float64Array | number[], v: Float64Array | number[]): Float64Array;

/**
 * Largest stretch of A divided by the smallest one. Infinite for a singular matrix.
 */
export function conditionNumber(n: number, a: Float64Array | number[]): number;

/**
 * 1D convolution (full).
 */
export function conv1d(signal: Float64Array | number[], kernel: Float64Array | number[]): Float64Array;

/**
 * 1D convolution same-length.
 */
export function conv1dSame(signal: Float64Array | number[], kernel: Float64Array | number[]): Float64Array;

/**
 * Where a point of the projected cube (each number from -1 to 1) is in the world.
 */
export function cubeToWorld(view: WasmMatrix32, projection: WasmMatrix32, x: number, y: number, z: number): Float32Array;

/**
 * Heights of the curve through the points (x, y), at the places `at`. The kind is lines, spline or
 * polynomial.
 */
export function curveThrough(kind: string, x: Float64Array | number[], y: Float64Array | number[], at: Float64Array | number[]): Float64Array;

/**
 * σ / (σ² + λ²), the factor of a singular direction with damping.
 */
export function dampedGain(sigma: number, lambda: number): number;

/**
 * Error and size of the damped answer for each λ, in pairs.
 */
export function dampedTradeOff(rows: number, cols: number, a: Float64Array | number[], b: Float64Array | number[], lambdas: Float64Array | number[]): Float64Array;

/**
 * For each radius, the number of groups that DBSCAN finds, and the number of points without a group.
 */
export function dbscanForRadii(points: Float64Array | number[], min_pts: number, radii: Float64Array | number[]): Uint32Array;

/**
 * DCT-II forward.
 */
export function dct2Forward(signal: Float64Array | number[]): Float64Array;

/**
 * DCT-III inverse.
 */
export function dct2Inverse(coeffs: Float64Array | number[]): Float64Array;

/**
 * Each sample times the cosine pattern `k`. The sum is coefficient `k` of `dct2Forward`.
 */
export function dct2Products(signal: Float64Array | number[], k: number): Float64Array;

/**
 * How far apart two surfaces must be for a depth buffer with `bits` bits to tell them apart.
 */
export function depthStep(projection: WasmMatrix32, distance: number, bits: number): number;

/**
 * Determinant: the area or volume that A makes out of 1, negative if A turns space over.
 */
export function determinant(n: number, a: Float64Array | number[]): number;

/**
 * Central difference derivative at x with step h.
 */
export function diffCentral(f: Function, x: number, h: number): number;

/**
 * The distance along the line of sight that gets a depth from -1 (near) to 1 (far).
 */
export function distanceAt(projection: WasmMatrix32, depth: number): number;

/**
 * Dot product of two f32 vectors (uses GPU when available and above threshold).
 */
export function dotF32(a: Float32Array | number[], b: Float32Array | number[]): number;

/**
 * Dot product of two f32 vectors on the GPU (async). Returns a Promise that resolves to
 * the scalar result or null if GPU is not initialized or the operation fails.
 */
export function dotF32GpuAsync(a: Float32Array | number[], b: Float32Array | number[]): Promise<any>;

/**
 * Product and sum so far for each term of a · b.
 */
export function dotSteps(a: Float64Array | number[], b: Float64Array | number[]): Float64Array;

/**
 * Sets the details of a wavelet transform to zero that are not larger than `limit`. The first
 * `averages` numbers stay.
 */
export function dropSmallDetails(coefficients: Float64Array | number[], averages: number, limit: number): Float64Array;

/**
 * Daubechies-4 (db4) forward wavelet transform.
 */
export function dwtDb4Forward(signal: Float64Array | number[]): Float64Array;

/**
 * Daubechies-4 (db4) inverse wavelet transform.
 */
export function dwtDb4Inverse(coeffs: Float64Array | number[]): Float64Array;

/**
 * Multi-level Daubechies-4 (db4) forward wavelet transform.
 */
export function dwtDb4MultilevelForward(signal: Float64Array | number[], levels: number): Float64Array;

/**
 * Multi-level Daubechies-4 (db4) inverse wavelet transform.
 */
export function dwtDb4MultilevelInverse(coeffs: Float64Array | number[], levels: number): Float64Array;

/**
 * Haar DWT forward (even length).
 */
export function dwtHaarForward(signal: Float64Array | number[]): Float64Array;

/**
 * Haar DWT inverse.
 */
export function dwtHaarInverse(coeffs: Float64Array | number[]): Float64Array;

/**
 * Multi-level Haar DWT forward.
 */
export function dwtHaarMultilevelForward(signal: Float64Array | number[], levels: number): Float64Array;

/**
 * Multi-level Haar DWT inverse.
 */
export function dwtHaarMultilevelInverse(coeffs: Float64Array | number[], levels: number): Float64Array;

/**
 * How far the ground falls below a flat line of some meters, in meters: as a difference in `f32`,
 * as a difference in `f64`, and in `f32` without a difference.
 */
export function earthDrop(way: number): Float64Array;

/**
 * Estimates π by Monte Carlo. With `simd` feature, uses vectorized path.
 */
export function estimatePi(seed: bigint, n_samples: bigint): number;

/**
 * Euler ODE integration. dydt: (t, y) => dy/dt. y0 as Float64Array.
 */
export function eulerOde(dydt: Function, y0: Float64Array, t0: number, dt: number, n: number): WasmOdeResult;

/**
 * FBM with Perlin base noise. Typical values: lacunarity 2.0, persistence 0.5.
 */
export function fbm2dPerlin(x: number, y: number, octaves: number, lacunarity: number, persistence: number): number;

/**
 * The layers of `fbm2dPerlin` from number `first` to `last` as a picture, row by row from the top. A
 * layer can count in part: from 0 to 2.5, the third one has half its strength.
 */
export function fbmPicture(area: Float64Array | number[], columns: number, rows: number, first: number, last: number, octaves: number, lacunarity: number, persistence: number): Float32Array;

/**
 * Forward real FFT. Input length must be power of 2.
 * Returns spectrum as [re0, im0, re1, im1, ...] (interleaved).
 */
export function fftForwardReal(signal: Float64Array | number[]): Float64Array;

/**
 * Inverse FFT. Input as interleaved [re0, im0, re1, im1, ...]. Returns real part.
 */
export function fftInverse(spectrum: Float64Array | number[]): Float64Array;

/**
 * Every step of the FFT of a real signal. First, for each of the n places, the sample that stands
 * there at the start. Then 13 numbers for each butterfly: size of its block, place of a, place of
 * b, and as pairs (re, im) the turn, a, b, the sum and the difference.
 */
export function fftTrace(signal: Float64Array | number[]): Float64Array;

/**
 * Slope at each measured point, from a line through `reach` neighbors on each side.
 */
export function fittedSlopes(t: Float64Array | number[], y: Float64Array | number[], reach: number): Float64Array;

/**
 * The turning arrows whose sum is the signal, the longest first, as (frequency, length, angle).
 */
export function fourierArrows(signal: Float64Array | number[]): Float64Array;

/**
 * Gauss-Legendre quadrature.
 */
export function gaussLegendreQuad(f: Function, a: number, b: number, n: number): number;

/**
 * Places and weights of the Gauss-Legendre rule on -1 to 1: first all places, then all weights.
 */
export function gaussRule(n: number): Float64Array;

/**
 * Returns whether the GPU backend is initialized and available for f32 ops.
 */
export function gpuAvailable(): boolean;

/**
 * Returns the last GPU init failure message, if any. Call after initGpuAsync() resolves to false for a clearer error.
 */
export function gpuLastError(): string | undefined;

/**
 * Returns whether f32 matmul actually uses the GPU. When true, async matmul is available.
 */
export function gpuMatmulAvailable(): boolean;

/**
 * Adds one vector to another one on the graphics card `rounds` times, both with `n` numbers. The
 * promise gives the milliseconds for copying there, for computing and for copying back, or null if
 * the card is not ready or computed something wrong. See [`add_trip`](crate::gpu::add_trip) for `stops`.
 */
export function gpuTrip(n: number, rounds: number, stops: boolean): Promise<any>;

/**
 * The same integral with a grid and with random points, both with at most `points` looks at the function.
 * Returns the points of the grid on each side, the error of the grid, and the standard error of the
 * random points. The function is a round hill in 1 to 10 dimensions, and its integral is 1.
 */
export function gridAndChance(dimensions: number, points: number, seed: number): Float64Array;

/**
 * The pairs of the Haar transform, as (level, index, left, right, average, half the difference).
 */
export function haarSteps(signal: Float64Array | number[], levels: number): Float64Array;

/**
 * Hamming window.
 */
export function hamming(len: number): Float64Array;

/**
 * Hann window.
 */
export function hann(len: number): Float64Array;

/**
 * Elevation-style colormap: blue (h=0) → cyan (h=0.5) → yellow (h=1).
 * `h` is clamped to [0, 1]. Returns [r, g, b] in 0..255.
 */
export function heightToRgb(h: number): Uint8Array;

/**
 * Run ICP until convergence. Source and target are 3×N (points as columns).
 * Returns the final 4×4 transform (column-major, 16 elements), final error, and iteration count.
 */
export function icpRun(source: WasmMatrix, target: WasmMatrix, epsilon: number, max_iter: number): any;

/**
 * One ICP step: current transform applied to source, nearest-neighbor, best-fit rigid.
 * Returns the delta 4×4 (column-major, 16 elements) to apply as T = delta * T, and current error.
 */
export function icpStep(source: WasmMatrix, target: WasmMatrix, transform_array: Float64Array | number[]): any;

/**
 * Initializes the GPU backend asynchronously (WebGPU). Resolve with `true` if initialization
 * succeeded, `false` otherwise. Call this before relying on GPU-accelerated matmul in the demo.
 */
export function initGpuAsync(): Promise<any>;

/**
 * Integrates ∫ₐᵇ x² dx by Monte Carlo (uniform sampling). For demo use; ∫₀¹ x² dx = 1/3.
 */
export function integrateXSquared(a: number, b: number, n_samples: bigint, seed: bigint): number;

/**
 * True if a camera sees the point. The matrix is `projection.mul(view)`.
 */
export function isInView(view_projection: WasmMatrix32, x: number, y: number, z: number): boolean;

/**
 * Keeps the largest coefficients and sets the others to zero.
 */
export function keepLargest(coefficients: Float64Array | number[], count: number): Float64Array;

/**
 * The rounds of a loop over two lists of the same length, with 8 numbers for each round: the first
 * index, the count of lanes, their four results, the sum so far, and the count of instructions.
 */
export function laneRounds(name: string, factor: number, a: Float64Array | number[], b: Float64Array | number[], double: boolean, lanes: boolean): Float64Array;

/**
 * Run L-BFGS-B to minimize a cost function over a box.
 *
 * `x0`: initial point (length must match lower/upper).
 * `cost_fn`: JS function `(position: Float64Array) => number`.
 * `gradient_fn`: JS function `(position: Float64Array) => Float64Array` (returns gradient at position).
 * Optional `max_iters` (default 1000), `tol` (default 1e-8), `m` (L-BFGS history size, default 10).
 */
export function lbfgsbMinimize(x0: Float64Array | number[], lower: Float64Array | number[], upper: Float64Array | number[], cost_fn: Function, gradient_fn: Function, max_iters?: number | null, tol?: number | null, m?: number | null): WasmLbfgsbResult;

/**
 * Condition number and relative errors of x with the normal equations, Householder mirrors and
 * Gram–Schmidt, for two columns with a distance of about `epsilon`. NaN means: no answer.
 */
export function leastSquaresErrors(epsilon: number): Float64Array;

/**
 * Backtracking line search: find step length α so that Armijo holds.
 *
 * `x` and `d` are the current point and search direction. `f` is the cost at `x`,
 * `g_dot_d` is the gradient at `x` dotted with `d`. `cost_fn` is a JS function
 * `(point: Float64Array) => number` that evaluates the cost at a point.
 */
export function lineSearchBacktracking(x: Float64Array | number[], d: Float64Array | number[], f: number, g_dot_d: number, cost_fn: Function): number;

/**
 * Levenberg-Marquardt for nonlinear least squares.
 * residual: (x: Float64Array) => Float64Array (length m)
 * jacobian: (x: Float64Array) => Float64Array (length m*n, column-major, m rows × n cols)
 */
export function lmMinimize(x0: Float64Array | number[], m: number, n: number, residual_fn: Function, jacobian_fn: Function, max_iters?: number | null, tol?: number | null): WasmLmResult;

/**
 * The steps of P A = L U, L y = P b and U x = y. Each step has the five numbers of its action, the
 * original places of the n rows, the n² numbers of L and U in one matrix, y and x. Numbers that
 * are not known yet are NaN.
 */
export function luSteps(n: number, a: Float64Array | number[], b: Float64Array | number[], swaps: boolean, single: boolean): Float64Array;

/**
 * Multiplications and divisions for one LU decomposition, and for one right side after it.
 */
export function luWork(n: number): Float64Array;

/**
 * Determinant of 3×3 row-major matrix (9 elements).
 */
export function mat3Det(m00: number, m01: number, m02: number, m10: number, m11: number, m12: number, m20: number, m21: number, m22: number): number;

/**
 * Inverse of 3×3 row-major matrix. Returns null if singular, else array of 9 elements.
 */
export function mat3Inverse(m00: number, m01: number, m02: number, m10: number, m11: number, m12: number, m20: number, m21: number, m22: number): Float32Array | undefined;

/**
 * Multiply two 3×3 row-major matrices. Returns array of 9 elements.
 */
export function mat3Mul(a00: number, a01: number, a02: number, a10: number, a11: number, a12: number, a20: number, a21: number, a22: number, b00: number, b01: number, b02: number, b10: number, b11: number, b12: number, b20: number, b21: number, b22: number): Float32Array;

/**
 * Multiply 3×3 row-major matrix by 3-vector. Returns [x, y, z].
 */
export function mat3MulVec(m00: number, m01: number, m02: number, m10: number, m11: number, m12: number, m20: number, m21: number, m22: number, vx: number, vy: number, vz: number): Float32Array;

/**
 * Multiplies two f32 matrices on the GPU (async readback). Returns a Promise that resolves to
 * the result matrix or null if GPU is not initialized or the operation fails. Call initGpuAsync()
 * first. On the browser this uses WebGPU; on native uses the same GPU backend.
 */
export function matmulF32GpuAsync(a: WasmMatrix32, b: WasmMatrix32): Promise<any>;

/**
 * Matrix-vector product A×v on the GPU (async). Returns a Promise that resolves to
 * the result vector as Float32Array or null if GPU is not initialized or the operation fails.
 */
export function matvecF32GpuAsync(a: WasmMatrix32, v: Float32Array | number[]): Promise<any>;

/**
 * Area under measured points: with straight lines, and with a spline.
 */
export function measuredArea(x: Float64Array | number[], y: Float64Array | number[]): Float64Array;

/**
 * The value of `hill`, `waves` or `peak` at a place. With one number, y is 1.
 */
export function monteCarloFunction(kind: string, x: number, y: number): number;

/**
 * Newton's method. f: x => f(x), df: x => f'(x).
 */
export function newtonRoot(f: Function, df: Function, x0: number, tol: number, max_iter: number): WasmRootResult;

/**
 * The limit of Donoho and Johnstone below which noise hides, from the finest details of a
 * wavelet transform and the length of the signal.
 */
export function noiseLimit(finest: Float64Array | number[], n: number): number;

/**
 * Euclidean norm of an f32 vector on the GPU (async). Returns a Promise that resolves to
 * the scalar result or null if GPU is not initialized or the operation fails.
 */
export function normF32GpuAsync(v: Float32Array | number[]): Promise<any>;

/**
 * Random errors with a normal distribution.
 */
export function normalErrors(n: number, spread: number, seed: number): Float64Array;

/**
 * Random points of the standard normal distribution, one after the other.
 */
export function normalPoints(dimension: number, count: number, seed: number): Float64Array;

/**
 * The bits of a number as text of 0 and 1, the sign first.
 */
export function numberBits(x: number, double: boolean): string;

/**
 * Angle of a planet for a moment of its orbit, from 0 to 2π, and its place seen from the Sun:
 * `[angle, x, y]`. Lengths are in units of the long half axis.
 */
export function orbitPlace(eccentricity: number, mean: number): Float64Array;

/**
 * Steps of one particle. `particle` has its place, its velocity, its own best place and the best place
 * of the swarm. Every four numbers of `random`, from 0 to 1, give another step: the new place and the
 * three parts of the velocity.
 */
export function particleSteps(particle: Float64Array | number[], weights_: Float64Array | number[], random: Float64Array | number[]): Float64Array;

/**
 * 2D Perlin noise at (x, y), between about −0.54 and 0.54.
 */
export function perlin2d(x: number, y: number): number;

/**
 * The curve that blends the corners.
 */
export function perlinFade(t: number): number;

/**
 * How many cache lines an n × n matrix product fetches, in a model of a cache.
 */
export function productMisses(n: number, order: string, block: number, per_line: number, capacity: number): number;

/**
 * The multiplications of an n × n matrix product in the order in which the loops reach them, three
 * numbers for each: i, j and k. Blocks of `block` × `block` for the order "blocked".
 */
export function productSteps(n: number, order: string, block: number): Uint32Array;

/**
 * Where a camera sees points, given as x, y, z in a row. The result has four numbers for each: x, y
 * and z after the division by w, and then w. It also takes the matrix of `squeezeMatrix`.
 */
export function projectPoints(matrix: WasmMatrix32, points: Float32Array | number[]): Float32Array;

/**
 * Run PSO to minimize a cost function over a box.
 *
 * `cost_fn` is a JS function `(position: Float64Array) => number`.
 * `lower` and `upper` define the search bounds per dimension.
 * Optional `seed` (number or undefined in JS): when provided, used for the RNG for reproducible or fresh runs; when omitted, the seed is derived from the bounds.
 */
export function psoMinimize(lower: Float64Array | number[], upper: Float64Array | number[], num_particles: number, max_iters: number, cost_fn: Function, seed?: number | null): WasmPsoResult;

/**
 * Run PSO and return per-iteration global best (for trajectory viz).
 *
 * Same as `psoMinimize` but also returns `getHistoryPositions()` and `getHistoryCosts()`.
 * Optional `seed` (number or undefined in JS): when provided, used for the RNG; when omitted, the seed is derived from the bounds.
 */
export function psoMinimizeWithHistory(lower: Float64Array | number[], upper: Float64Array | number[], num_particles: number, max_iters: number, cost_fn: Function, seed?: number | null): WasmPsoResultWithHistory;

/**
 * Work on an air pump up to `x`, from the formula, in J.
 */
export function pumpWork(area: number, length: number, x: number): number;

/**
 * Rotate vector (vx, vy, vz) by unit quaternion (qw, qx, qy, qz). Returns [x, y, z].
 */
export function quatRotateVec(qw: number, qx: number, qy: number, qz: number, vx: number, vy: number, vz: number): Float32Array;

/**
 * Unit quaternion to 3×3 row-major rotation matrix. Returns 9 elements.
 */
export function quatToMat3(qw: number, qx: number, qy: number, qz: number): Float32Array;

/**
 * RK4 ODE integration.
 */
export function rk4Ode(dydt: Function, y0: Float64Array, t0: number, dt: number, n: number): WasmOdeResult;

/**
 * Scalar multiply (scale) of an f32 buffer on the GPU (async).
 * Returns a Promise that resolves to Float32Array or null if GPU is not initialized.
 */
export function scaleF32GpuAsync(alpha: number, a: Float32Array | number[]): Promise<any>;

/**
 * Secant method. f: x => f(x).
 */
export function secantRoot(f: Function, x0: number, x1: number, tol: number, max_iter: number): WasmRootResult;

/**
 * The shadow of a on the line through b: its length with a sign, the angle between a and b in
 * radians, the shadow itself, and the rest of a.
 */
export function shadowOn(a: Float64Array | number[], b: Float64Array | number[]): Float64Array;

/**
 * Path of a ball for an angle in degrees, x and height of each point.
 */
export function shotPath(speed: number, distance: number, rise: number, drag: number, degrees: number): Float64Array;

/**
 * The tables of the simplex method for min c·x with A x = b and x ≥ 0, with A row by row. Each one has
 * 4 + m + (m + 1)(n + m + 1) numbers: whether it still looks for a start (1), what happens next (0 a
 * pivot, 1 the end, 2 no solution, 3 no limit), the row and the column of the pivot, the variable of
 * each row, and the table.
 */
export function simplexSteps(c: Float64Array | number[], a: Float64Array | number[], b: Float64Array | number[]): Float64Array;

/**
 * Simpson quadrature. n must be even.
 */
export function simpsonQuad(f: Function, a: number, b: number, n: number): number;

/**
 * The singular directions of A, one after the other: σ, the share of b, the direction in the space
 * of b and the one in the space of x.
 */
export function singularDirections(rows: number, cols: number, a: Float64Array | number[], b: Float64Array | number[]): Float64Array;

/**
 * What A x = b says about x. The first number is how many answers there are: 1 and x, 0 and the
 * row that cannot be true, or 2 for many, with one answer and the directions to the others.
 */
export function solveAnswer(n: number, a: Float64Array | number[], b: Float64Array | number[]): Float64Array;

/**
 * The answers for the 2ⁿ right sides whose numbers are each `error` too large or too small.
 */
export function solveCorners(n: number, a: Float64Array | number[], b: Float64Array | number[], error: number): Float64Array;

/**
 * The steps of Gaussian elimination on [A | b]. Each step has the five numbers of its action, the
 * original places of the n rows, the n² numbers of A and the n numbers of b.
 */
export function solveSteps(n: number, a: Float64Array | number[], b: Float64Array | number[]): Float64Array;

/**
 * A matrix between the world (`amount` 0) and the cube of the projection (`amount` 1), which gets
 * edges of `2 * half`. Its result needs the division by w.
 */
export function squeezeMatrix(view: WasmMatrix32, projection: WasmMatrix32, amount: number, half: number): WasmMatrix32;

/**
 * How a loop over a matrix touches memory. Six numbers for each step: row, column, position in
 * memory, 1 if the number was in the cache and 0 if its line had to be fetched, the number of the
 * line, and the line that left the cache (-1 if none did).
 */
export function storageWalk(rows: number, cols: number, row_major: boolean, by_row: boolean, per_line: number, capacity: number): Int32Array;

/**
 * The number that is stored for `x`, and the distance to the next greater one.
 */
export function storedNumber(x: number, double: boolean): Float64Array;

/**
 * A net of `columns` × `rows` knots that is pulled tight above the heights `limits`, found by L-BFGS-B
 * with one unknown for each knot. The knots at the edge stay at the heights of `start`; with one row,
 * it is a rope with two ends. Each step has the energy of the net, how many knots touch their limit,
 * and all heights.
 */
export function tightNet(columns: number, rows: number, start: Float64Array | number[], limits: Float64Array | number[], max_steps: number): Float64Array;

/**
 * Trapezoidal quadrature. f: x => f(x).
 */
export function trapezoidalQuad(f: Function, a: number, b: number, n: number): number;

/**
 * Tukey window. Alpha in [0, 1]: 0=rectangular, 1=Hann.
 */
export function tukey(len: number, alpha: number): Float64Array;

/**
 * A 2 × 2 matrix as turn, stretch and turn: angle of the first turn, the two singular values, −1 if
 * it also mirrors, and the angle of the last turn.
 */
export function turnStretchTurn(a: Float64Array | number[]): Float64Array;

/**
 * A flat robot arm with two links of the lengths `l1` and `l2`, and joint angles in radians.
 * Returns the elbow, the hand and the Jacobian (row by row), 8 numbers.
 */
export function twoLinkArm(l1: number, l2: number, shoulder: number, elbow: number): Float64Array;

/**
 * Cross product a × b. Returns [x, y, z].
 */
export function vec3Cross(ax: number, ay: number, az: number, bx: number, by: number, bz: number): Float32Array;

/**
 * Dot product of two 3-vectors.
 */
export function vec3Dot(ax: number, ay: number, az: number, bx: number, by: number, bz: number): number;

/**
 * Wave height at (u, v) in [0, 1]². Returns value in [0, 1].
 */
export function wave2d(u: number, v: number): number;

/**
 * Wave height with configurable wave numbers (radians per unit).
 */
export function wave2dParams(u: number, v: number, k1: number, k2: number): number;

/**
 * Rim of a wheel that is `distance` away from the origin: x and y of each point, as seen from its
 * center.
 */
export function wheelRim(distance: number, radius: number, turn: number, points: number, double: boolean): Float64Array;

/**
 * The signal wound around a circle, as (re, im) for each sample.
 */
export function winding(signal: Float64Array | number[], turns: number): Float64Array;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly NOISE_LABEL: () => number;
    readonly __wbg_benchjob_free: (a: number, b: number) => void;
    readonly __wbg_curve_free: (a: number, b: number) => void;
    readonly __wbg_frameclock_free: (a: number, b: number) => void;
    readonly __wbg_odelab_free: (a: number, b: number) => void;
    readonly __wbg_odepath_free: (a: number, b: number) => void;
    readonly __wbg_sparselab_free: (a: number, b: number) => void;
    readonly __wbg_speedjob_free: (a: number, b: number) => void;
    readonly __wbg_tiledsteps_free: (a: number, b: number) => void;
    readonly __wbg_wasmastarresult_free: (a: number, b: number) => void;
    readonly __wbg_wasmbfsresult_free: (a: number, b: number) => void;
    readonly __wbg_wasmcg_free: (a: number, b: number) => void;
    readonly __wbg_wasmcholesky_free: (a: number, b: number) => void;
    readonly __wbg_wasmcholeskysteps_free: (a: number, b: number) => void;
    readonly __wbg_wasmcloud_free: (a: number, b: number) => void;
    readonly __wbg_wasmcoloringsteps_free: (a: number, b: number) => void;
    readonly __wbg_wasmdampedsteps_free: (a: number, b: number) => void;
    readonly __wbg_wasmdbscan_free: (a: number, b: number) => void;
    readonly __wbg_wasmdbscansteps_free: (a: number, b: number) => void;
    readonly __wbg_wasmdijkstraresult_free: (a: number, b: number) => void;
    readonly __wbg_wasmdijkstrasteps_free: (a: number, b: number) => void;
    readonly __wbg_wasmdistance_free: (a: number, b: number) => void;
    readonly __wbg_wasmdstarliteresult_free: (a: number, b: number) => void;
    readonly __wbg_wasmdualquat_free: (a: number, b: number) => void;
    readonly __wbg_wasmfit_free: (a: number, b: number) => void;
    readonly __wbg_wasmgraph_free: (a: number, b: number) => void;
    readonly __wbg_wasmheightmap_free: (a: number, b: number) => void;
    readonly __wbg_wasmhouseholdersteps_free: (a: number, b: number) => void;
    readonly __wbg_wasmkmeans_free: (a: number, b: number) => void;
    readonly __wbg_wasmlandscape_free: (a: number, b: number) => void;
    readonly __wbg_wasmlayers_free: (a: number, b: number) => void;
    readonly __wbg_wasmlbfgsbresult_free: (a: number, b: number) => void;
    readonly __wbg_wasmlmresult_free: (a: number, b: number) => void;
    readonly __wbg_wasmlu_free: (a: number, b: number) => void;
    readonly __wbg_wasmmatrix32_free: (a: number, b: number) => void;
    readonly __wbg_wasmmatrix_free: (a: number, b: number) => void;
    readonly __wbg_wasmmontecarlo_free: (a: number, b: number) => void;
    readonly __wbg_wasmoderesult_free: (a: number, b: number) => void;
    readonly __wbg_wasmpca_free: (a: number, b: number) => void;
    readonly __wbg_wasmperlin_free: (a: number, b: number) => void;
    readonly __wbg_wasmpsoresult_free: (a: number, b: number) => void;
    readonly __wbg_wasmpsoresultwithhistory_free: (a: number, b: number) => void;
    readonly __wbg_wasmqr_free: (a: number, b: number) => void;
    readonly __wbg_wasmrepairsteps_free: (a: number, b: number) => void;
    readonly __wbg_wasmrobotplan_free: (a: number, b: number) => void;
    readonly __wbg_wasmrootresult_free: (a: number, b: number) => void;
    readonly __wbg_wasmsimplexresult_free: (a: number, b: number) => void;
    readonly __wbg_wasmsvd_free: (a: number, b: number) => void;
    readonly __wbg_wasmsvdsteps_free: (a: number, b: number) => void;
    readonly __wbg_wasmsvm_free: (a: number, b: number) => void;
    readonly __wbg_wasmsvmrbf_free: (a: number, b: number) => void;
    readonly __wbg_wasmsvmrbfresult_free: (a: number, b: number) => void;
    readonly __wbg_wasmsvmresult_free: (a: number, b: number) => void;
    readonly __wbg_wasmsvmsteps_free: (a: number, b: number) => void;
    readonly __wbg_wasmswarm_free: (a: number, b: number) => void;
    readonly __wbg_wasmtraversalsteps_free: (a: number, b: number) => void;
    readonly __wbg_wasmvector_free: (a: number, b: number) => void;
    readonly addF32GpuAsync: (a: number, b: number, c: number, d: number) => any;
    readonly applyWindow: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly arrowChain: (a: number, b: number, c: number, d: number) => void;
    readonly arrowSum: (a: number, b: number, c: number, d: number) => void;
    readonly benchjob_bytes: (a: number) => number;
    readonly benchjob_dot: (a: number, b: number, c: number, d: number) => void;
    readonly benchjob_matrixSum: (a: number, b: number) => number;
    readonly benchjob_matrixVector: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly benchjob_operations: (a: number) => number;
    readonly benchjob_product: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly benchjob_run: (a: number, b: number) => number;
    readonly benchjob_sum: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly betweenLenses: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly bisectionRoot: (a: any, b: number, c: number, d: number) => number;
    readonly bisectionRootResult: (a: any, b: number, c: number, d: number, e: number) => number;
    readonly blackman: (a: number, b: number) => void;
    readonly bowlAxes: (a: number, b: number, c: number, d: number) => void;
    readonly brentRoot: (a: any, b: number, c: number, d: number, e: number) => number;
    readonly cableHeight: (a: number, b: number, c: number) => number;
    readonly cableLength: (a: number, b: number) => number;
    readonly cableTightness: (a: number, b: number, c: number) => void;
    readonly clipToView: (a: number, b: number, c: number, d: number) => void;
    readonly columnSteps: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly conditionNumber: (a: number, b: number, c: number, d: number) => void;
    readonly conv1d: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly conv1dSame: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly cubeToWorld: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly curveThrough: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => void;
    readonly curve_adaptive: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly curve_brackets: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly curve_cable: (a: number, b: number) => number;
    readonly curve_difference: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly curve_ellipse: (a: number, b: number) => number;
    readonly curve_formula: (a: number, b: number, c: number) => void;
    readonly curve_integral: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly curve_kepler: (a: number, b: number) => number;
    readonly curve_pump: (a: number, b: number) => number;
    readonly curve_root: (a: number, b: number, c: number) => number;
    readonly curve_rootSteps: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly curve_samples: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly curve_shot: (a: number, b: number, c: number, d: number) => number;
    readonly curve_slope: (a: number, b: number) => number;
    readonly curve_sprint: (a: number, b: number) => number;
    readonly curve_value: (a: number, b: number) => number;
    readonly dampedGain: (a: number, b: number) => number;
    readonly dampedTradeOff: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => void;
    readonly dbscanForRadii: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly dct2Forward: (a: number, b: number, c: number) => void;
    readonly dct2Inverse: (a: number, b: number, c: number) => void;
    readonly dct2Products: (a: number, b: number, c: number, d: number) => void;
    readonly depthStep: (a: number, b: number, c: number, d: number) => void;
    readonly determinant: (a: number, b: number, c: number, d: number) => void;
    readonly diffCentral: (a: any, b: number, c: number) => number;
    readonly distanceAt: (a: number, b: number, c: number) => void;
    readonly dotF32: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly dotF32GpuAsync: (a: number, b: number, c: number, d: number) => any;
    readonly dotSteps: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly dropSmallDetails: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly dwtDb4Forward: (a: number, b: number, c: number) => void;
    readonly dwtDb4Inverse: (a: number, b: number, c: number) => void;
    readonly dwtDb4MultilevelForward: (a: number, b: number, c: number, d: number) => void;
    readonly dwtDb4MultilevelInverse: (a: number, b: number, c: number, d: number) => void;
    readonly dwtHaarForward: (a: number, b: number, c: number) => void;
    readonly dwtHaarInverse: (a: number, b: number, c: number) => void;
    readonly dwtHaarMultilevelForward: (a: number, b: number, c: number, d: number) => void;
    readonly dwtHaarMultilevelInverse: (a: number, b: number, c: number, d: number) => void;
    readonly earthDrop: (a: number, b: number) => void;
    readonly estimatePi: (a: bigint, b: bigint) => number;
    readonly eulerOde: (a: any, b: any, c: number, d: number, e: number) => number;
    readonly fbm2dPerlin: (a: number, b: number, c: number, d: number, e: number) => number;
    readonly fbmPicture: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number) => void;
    readonly fftForwardReal: (a: number, b: number, c: number) => void;
    readonly fftInverse: (a: number, b: number, c: number) => void;
    readonly fftTrace: (a: number, b: number, c: number) => void;
    readonly fittedSlopes: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly fourierArrows: (a: number, b: number, c: number) => void;
    readonly frameclock_advance: (a: number, b: number, c: number) => void;
    readonly frameclock_new: (a: number) => number;
    readonly gaussLegendreQuad: (a: any, b: number, c: number, d: number) => number;
    readonly gaussRule: (a: number, b: number) => void;
    readonly gpuAvailable: () => number;
    readonly gpuLastError: (a: number) => void;
    readonly gpuMatmulAvailable: () => number;
    readonly gpuTrip: (a: number, b: number, c: number) => any;
    readonly gridAndChance: (a: number, b: number, c: number, d: number) => void;
    readonly haarSteps: (a: number, b: number, c: number, d: number) => void;
    readonly hamming: (a: number, b: number) => void;
    readonly hann: (a: number, b: number) => void;
    readonly heightToRgb: (a: number, b: number) => void;
    readonly icpRun: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly icpStep: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly initGpuAsync: () => any;
    readonly integrateXSquared: (a: number, b: number, c: bigint, d: bigint) => number;
    readonly isInView: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly keepLargest: (a: number, b: number, c: number, d: number) => void;
    readonly laneRounds: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number) => void;
    readonly lbfgsbMinimize: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: any, i: any, j: number, k: number, l: number, m: number) => void;
    readonly leastSquaresErrors: (a: number, b: number) => void;
    readonly lineSearchBacktracking: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: any) => void;
    readonly lmMinimize: (a: number, b: number, c: number, d: number, e: number, f: any, g: any, h: number, i: number, j: number) => void;
    readonly luSteps: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly luWork: (a: number, b: number) => void;
    readonly mat3Det: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => number;
    readonly mat3Inverse: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number) => void;
    readonly mat3Mul: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number, n: number, o: number, p: number, q: number, r: number, s: number) => void;
    readonly mat3MulVec: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number) => void;
    readonly matmulF32GpuAsync: (a: number, b: number) => any;
    readonly matvecF32GpuAsync: (a: number, b: number, c: number) => any;
    readonly measuredArea: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly monteCarloFunction: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly newtonRoot: (a: any, b: any, c: number, d: number, e: number) => number;
    readonly noiseLimit: (a: number, b: number, c: number) => number;
    readonly normF32GpuAsync: (a: number, b: number) => any;
    readonly normalErrors: (a: number, b: number, c: number, d: number) => void;
    readonly normalPoints: (a: number, b: number, c: number, d: number) => void;
    readonly numberBits: (a: number, b: number, c: number) => void;
    readonly odelab_coffee: (a: number, b: number, c: number, d: number) => number;
    readonly odelab_epidemic: (a: number, b: number, c: number) => number;
    readonly odelab_formula: (a: number, b: number, c: number, d: number) => void;
    readonly odelab_hares: (a: number, b: number, c: number, d: number, e: number, f: number) => number;
    readonly odelab_pendulum: (a: number, b: number) => number;
    readonly odelab_rate: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly odelab_run: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly odelab_truth: (a: number, b: number, c: number, d: number) => void;
    readonly odepath_calls: (a: number) => number;
    readonly odepath_t: (a: number, b: number) => void;
    readonly odepath_y: (a: number, b: number, c: number) => void;
    readonly orbitPlace: (a: number, b: number, c: number) => void;
    readonly particleSteps: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly perlin2d: (a: number, b: number) => number;
    readonly perlinFade: (a: number) => number;
    readonly productMisses: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly productSteps: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly projectPoints: (a: number, b: number, c: number, d: number) => void;
    readonly psoMinimize: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: any, i: number) => void;
    readonly psoMinimizeWithHistory: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: any, i: number) => void;
    readonly pumpWork: (a: number, b: number, c: number) => number;
    readonly quatRotateVec: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly quatToMat3: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly rk4Ode: (a: any, b: any, c: number, d: number, e: number) => number;
    readonly scaleF32GpuAsync: (a: number, b: number, c: number) => any;
    readonly secantRoot: (a: any, b: number, c: number, d: number, e: number) => number;
    readonly shadowOn: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly shotPath: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly simplexSteps: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly simpsonQuad: (a: any, b: number, c: number, d: number) => number;
    readonly singularDirections: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly solveAnswer: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly solveCorners: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly solveSteps: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly sparselab_bytes: (a: number, b: number) => void;
    readonly sparselab_entries: (a: number, b: number) => void;
    readonly sparselab_fromEntries: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly sparselab_plate: (a: number, b: number) => number;
    readonly sparselab_slots: (a: number, b: number, c: number) => void;
    readonly sparselab_solve: (a: number, b: number, c: number, d: number) => void;
    readonly sparselab_starts: (a: number, b: number, c: number) => void;
    readonly sparselab_timesSteps: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly speedjob_bytes: (a: number) => number;
    readonly speedjob_product: (a: number) => number;
    readonly speedjob_run: (a: number, b: number) => number;
    readonly speedjob_vector: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly squeezeMatrix: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly storageWalk: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly storedNumber: (a: number, b: number, c: number) => void;
    readonly tightNet: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly tiledsteps_count: (a: number) => number;
    readonly tiledsteps_new: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => void;
    readonly tiledsteps_phase: (a: number, b: number, c: number) => void;
    readonly tiledsteps_products: (a: number, b: number, c: number) => void;
    readonly tiledsteps_reads: (a: number) => number;
    readonly tiledsteps_sums: (a: number, b: number, c: number) => void;
    readonly trapezoidalQuad: (a: any, b: number, c: number, d: number) => number;
    readonly tukey: (a: number, b: number, c: number) => void;
    readonly turnStretchTurn: (a: number, b: number, c: number) => void;
    readonly twoLinkArm: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly vec3Cross: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly vec3Dot: (a: number, b: number, c: number, d: number, e: number, f: number) => number;
    readonly wasmastarresult_getDist: (a: number) => number;
    readonly wasmastarresult_getPath: (a: number, b: number) => void;
    readonly wasmastarresult_getPredecessors: (a: number, b: number) => void;
    readonly wasmastarresult_pathTo: (a: number, b: number, c: number) => void;
    readonly wasmbfsresult_getDepth: (a: number, b: number) => void;
    readonly wasmbfsresult_getOrder: (a: number, b: number) => void;
    readonly wasmcg_lookAtLh: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => number;
    readonly wasmcg_lookAtRh: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => number;
    readonly wasmcg_newOrthographic: (a: number, b: number, c: number, d: number, e: number, f: number) => number;
    readonly wasmcg_newPerspective: (a: number, b: number, c: number, d: number) => number;
    readonly wasmcg_newTranslation: (a: number, b: number, c: number) => number;
    readonly wasmcholesky_getL: (a: number) => number;
    readonly wasmcholesky_new: (a: number, b: number) => void;
    readonly wasmcholesky_solve: (a: number, b: number, c: number) => void;
    readonly wasmcholeskysteps_action: (a: number, b: number, c: number) => void;
    readonly wasmcholeskysteps_column: (a: number, b: number) => number;
    readonly wasmcholeskysteps_downhill: (a: number, b: number) => void;
    readonly wasmcholeskysteps_l: (a: number, b: number, c: number) => void;
    readonly wasmcholeskysteps_length: (a: number) => number;
    readonly wasmcholeskysteps_new: (a: number, b: number, c: number, d: number) => void;
    readonly wasmcholeskysteps_rest: (a: number, b: number, c: number) => void;
    readonly wasmcholeskysteps_solve: (a: number, b: number, c: number, d: number) => void;
    readonly wasmcloud_components: (a: number, b: number) => void;
    readonly wasmcloud_mean: (a: number, b: number) => void;
    readonly wasmcloud_new: (a: number, b: number, c: number, d: number) => void;
    readonly wasmcloud_spreadAlong: (a: number, b: number, c: number, d: number) => void;
    readonly wasmcloud_spreads: (a: number, b: number) => void;
    readonly wasmcoloringsteps_colors: (a: number, b: number) => void;
    readonly wasmcoloringsteps_forbidden: (a: number, b: number, c: number) => void;
    readonly wasmcoloringsteps_new: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly wasmcoloringsteps_nodes: (a: number, b: number) => void;
    readonly wasmcoloringsteps_saturation: (a: number, b: number, c: number) => void;
    readonly wasmdampedsteps_damped: (a: number, b: number) => void;
    readonly wasmdampedsteps_error: (a: number) => number;
    readonly wasmdampedsteps_new: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly wasmdampedsteps_size: (a: number) => number;
    readonly wasmdampedsteps_square: (a: number, b: number) => void;
    readonly wasmdampedsteps_x: (a: number, b: number) => void;
    readonly wasmdampedsteps_y: (a: number, b: number) => void;
    readonly wasmdbscan_getLabels: (a: number, b: number) => void;
    readonly wasmdbscan_isNoise: (a: number, b: number) => number;
    readonly wasmdbscan_nClusters: (a: number) => number;
    readonly wasmdbscan_new: (a: number, b: number, c: number, d: number) => void;
    readonly wasmdbscansteps_counts: (a: number, b: number) => void;
    readonly wasmdbscansteps_density: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly wasmdbscansteps_labels: (a: number, b: number) => void;
    readonly wasmdbscansteps_length: (a: number) => number;
    readonly wasmdbscansteps_neighbors: (a: number, b: number, c: number) => void;
    readonly wasmdbscansteps_new: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmdbscansteps_step: (a: number, b: number, c: number) => void;
    readonly wasmdijkstraresult_distanceTo: (a: number, b: number) => number;
    readonly wasmdijkstraresult_getDistances: (a: number, b: number) => void;
    readonly wasmdijkstraresult_getPredecessors: (a: number, b: number) => void;
    readonly wasmdijkstraresult_pathTo: (a: number, b: number, c: number) => void;
    readonly wasmdijkstrasteps_before: (a: number, b: number, c: number) => void;
    readonly wasmdijkstrasteps_distances: (a: number, b: number, c: number) => void;
    readonly wasmdijkstrasteps_new: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly wasmdijkstrasteps_nodes: (a: number, b: number) => void;
    readonly wasmdijkstrasteps_waiting: (a: number, b: number, c: number) => void;
    readonly wasmdistance_chebyshev: (a: number, b: number, c: number) => void;
    readonly wasmdistance_cosineDistance: (a: number, b: number, c: number) => void;
    readonly wasmdistance_cosineSimilarity: (a: number, b: number, c: number) => void;
    readonly wasmdistance_manhattan: (a: number, b: number, c: number) => void;
    readonly wasmdistance_minkowski: (a: number, b: number, c: number, d: number) => void;
    readonly wasmdstarliteresult_getDist: (a: number) => number;
    readonly wasmdstarliteresult_getPath: (a: number, b: number) => void;
    readonly wasmdualquat_fromArray: (a: number, b: number, c: number) => void;
    readonly wasmdualquat_fromRotationAndTranslation: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmdualquat_identity: () => number;
    readonly wasmdualquat_mul: (a: number, b: number) => number;
    readonly wasmdualquat_toArray: (a: number, b: number) => void;
    readonly wasmdualquat_toMatrix4: (a: number) => number;
    readonly wasmdualquat_transformPoint: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmfit_curve: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly wasmfit_new: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmfit_picture: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly wasmfit_stepsFor: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly wasmfit_sumOfSquares: (a: number, b: number, c: number) => number;
    readonly wasmfit_tries: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly wasmgraph_addEdge: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmgraph_addEdgeUndirected: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmgraph_astar: (a: number, b: number, c: number, d: number) => void;
    readonly wasmgraph_astarGrid: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly wasmgraph_astarWithCoords: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmgraph_bfs: (a: number, b: number, c: number) => void;
    readonly wasmgraph_dfsPostorder: (a: number, b: number, c: number) => void;
    readonly wasmgraph_dfsPreorder: (a: number, b: number, c: number) => void;
    readonly wasmgraph_dijkstra: (a: number, b: number, c: number) => void;
    readonly wasmgraph_dsaturColoring: (a: number, b: number) => void;
    readonly wasmgraph_dstarLite: (a: number, b: number, c: number, d: number) => void;
    readonly wasmgraph_fromEdges: (a: number, b: number, c: number, d: number) => void;
    readonly wasmgraph_fromGrid2d: (a: number, b: number, c: number) => void;
    readonly wasmgraph_fromGrid2dEdgeWeights: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmgraph_greedyVertexColoring: (a: number, b: number) => void;
    readonly wasmgraph_isBipartite: (a: number, b: number) => void;
    readonly wasmgraph_new: (a: number) => number;
    readonly wasmgraph_numEdges: (a: number) => number;
    readonly wasmgraph_numNodes: (a: number) => number;
    readonly wasmheightmap_colors: (a: number, b: number, c: number, d: number) => void;
    readonly wasmheightmap_contours: (a: number, b: number, c: number) => void;
    readonly wasmheightmap_from: (a: number, b: number, c: number, d: number) => number;
    readonly wasmheightmap_heights: (a: number, b: number) => void;
    readonly wasmheightmap_light: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmheightmap_new: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly wasmheightmap_normals: (a: number, b: number) => void;
    readonly wasmheightmap_raise: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmheightmap_triangles: (a: number, b: number) => void;
    readonly wasmhouseholdersteps_c: (a: number, b: number, c: number) => void;
    readonly wasmhouseholdersteps_distance: (a: number) => number;
    readonly wasmhouseholdersteps_length: (a: number) => number;
    readonly wasmhouseholdersteps_new: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly wasmhouseholdersteps_normal: (a: number, b: number, c: number) => void;
    readonly wasmhouseholdersteps_q: (a: number, b: number, c: number) => void;
    readonly wasmhouseholdersteps_r: (a: number, b: number, c: number) => void;
    readonly wasmhouseholdersteps_solve: (a: number, b: number) => void;
    readonly wasmhouseholdersteps_target: (a: number, b: number) => number;
    readonly wasmkmeans_getCentroids: (a: number) => number;
    readonly wasmkmeans_getLabels: (a: number, b: number) => void;
    readonly wasmkmeans_nClusters: (a: number) => number;
    readonly wasmkmeans_new: (a: number, b: number, c: number, d: number) => void;
    readonly wasmlandscape_at: (a: number, b: number, c: number, d: number) => void;
    readonly wasmlandscape_bowl: (a: number, b: number, c: number, d: number) => number;
    readonly wasmlandscape_cut: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly wasmlandscape_descend: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => void;
    readonly wasmlandscape_inBox: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly wasmlandscape_lineSearch: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number) => void;
    readonly wasmlandscape_new: (a: number, b: number, c: number) => void;
    readonly wasmlandscape_picture: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly wasmlayers_new: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmlayers_sigma: (a: number, b: number) => void;
    readonly wasmlayers_sum: (a: number, b: number, c: number) => void;
    readonly wasmlbfgsbresult_getBestCost: (a: number) => number;
    readonly wasmlbfgsbresult_getBestPosition: (a: number, b: number) => void;
    readonly wasmlbfgsbresult_getIterations: (a: number) => number;
    readonly wasmlmresult_getBestPosition: (a: number, b: number) => void;
    readonly wasmlmresult_getIterations: (a: number) => number;
    readonly wasmlmresult_getResidualNormSq: (a: number) => number;
    readonly wasmlu_determinant: (a: number) => number;
    readonly wasmlu_getLU: (a: number) => number;
    readonly wasmlu_new: (a: number, b: number) => void;
    readonly wasmlu_solve: (a: number, b: number, c: number) => void;
    readonly wasmmatrix32_add: (a: number, b: number, c: number) => void;
    readonly wasmmatrix32_cols: (a: number) => number;
    readonly wasmmatrix32_fromArray: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmmatrix32_get: (a: number, b: number, c: number) => number;
    readonly wasmmatrix32_identity4: () => number;
    readonly wasmmatrix32_inverse: (a: number, b: number) => void;
    readonly wasmmatrix32_matmulF32Cpu: (a: number, b: number, c: number) => void;
    readonly wasmmatrix32_matmulF32CpuWithProgress: (a: number, b: number, c: number, d: any) => void;
    readonly wasmmatrix32_mul: (a: number, b: number, c: number) => void;
    readonly wasmmatrix32_mulVectorF32: (a: number, b: number, c: number, d: number) => void;
    readonly wasmmatrix32_new: (a: number, b: number) => number;
    readonly wasmmatrix32_rotation: (a: number, b: number, c: number) => number;
    readonly wasmmatrix32_rows: (a: number) => number;
    readonly wasmmatrix32_scale: (a: number, b: number) => number;
    readonly wasmmatrix32_set: (a: number, b: number, c: number, d: number) => void;
    readonly wasmmatrix32_toArray: (a: number, b: number) => void;
    readonly wasmmatrix32_transformPoint: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmmatrix32_transformVector: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmmatrix32_transpose: (a: number) => number;
    readonly wasmmatrix_add: (a: number, b: number, c: number) => void;
    readonly wasmmatrix_cols: (a: number) => number;
    readonly wasmmatrix_dampedLeastSquares: (a: number, b: number, c: number, d: number) => void;
    readonly wasmmatrix_fromArray: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmmatrix_get: (a: number, b: number, c: number) => number;
    readonly wasmmatrix_identity: (a: number) => number;
    readonly wasmmatrix_mul: (a: number, b: number, c: number) => void;
    readonly wasmmatrix_mulVector: (a: number, b: number, c: number) => void;
    readonly wasmmatrix_new: (a: number, b: number) => number;
    readonly wasmmatrix_rows: (a: number) => number;
    readonly wasmmatrix_scale: (a: number, b: number) => number;
    readonly wasmmatrix_set: (a: number, b: number, c: number, d: number) => void;
    readonly wasmmatrix_solve: (a: number, b: number, c: number) => void;
    readonly wasmmatrix_sub: (a: number, b: number, c: number) => void;
    readonly wasmmatrix_svdEcon: (a: number) => number;
    readonly wasmmatrix_svdEconAsync: (a: number) => any;
    readonly wasmmatrix_toArray: (a: number, b: number) => void;
    readonly wasmmatrix_transpose: (a: number) => number;
    readonly wasmmontecarlo_new: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmmontecarlo_numbers: (a: number, b: number) => void;
    readonly wasmmontecarlo_throw: (a: number, b: number, c: number, d: number) => void;
    readonly wasmmontecarlo_truth: (a: number) => number;
    readonly wasmoderesult_getT: (a: number, b: number) => void;
    readonly wasmoderesult_getY: (a: number, b: number) => void;
    readonly wasmoderesult_getYAt: (a: number, b: number, c: number) => void;
    readonly wasmpca_getComponents: (a: number) => number;
    readonly wasmpca_getExplainedVariance: (a: number) => number;
    readonly wasmpca_getMean: (a: number) => number;
    readonly wasmpca_nComponents: (a: number) => number;
    readonly wasmpca_new: (a: number, b: number) => number;
    readonly wasmpca_transform: (a: number, b: number, c: number) => void;
    readonly wasmpca_transformF32GpuAsync: (a: number, b: number) => any;
    readonly wasmperlin_arrow: (a: number, b: number, c: number, d: number) => void;
    readonly wasmperlin_new: () => number;
    readonly wasmperlin_picture: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly wasmperlin_steps: (a: number, b: number, c: number, d: number) => void;
    readonly wasmperlin_turn: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmpsoresult_getBestCost: (a: number) => number;
    readonly wasmpsoresult_getBestPosition: (a: number, b: number) => void;
    readonly wasmpsoresult_getIterations: (a: number) => number;
    readonly wasmpsoresultwithhistory_getBestCost: (a: number) => number;
    readonly wasmpsoresultwithhistory_getBestPosition: (a: number, b: number) => void;
    readonly wasmpsoresultwithhistory_getHistoryCosts: (a: number, b: number) => void;
    readonly wasmpsoresultwithhistory_getHistoryPositions: (a: number, b: number) => void;
    readonly wasmpsoresultwithhistory_getIterations: (a: number) => number;
    readonly wasmqr_getQ: (a: number) => number;
    readonly wasmqr_getR: (a: number) => number;
    readonly wasmqr_new: (a: number, b: number) => void;
    readonly wasmqr_solve: (a: number, b: number, c: number) => void;
    readonly wasmrepairsteps_distances: (a: number, b: number, c: number) => void;
    readonly wasmrepairsteps_kinds: (a: number, b: number) => void;
    readonly wasmrepairsteps_nodes: (a: number, b: number) => void;
    readonly wasmrepairsteps_promises: (a: number, b: number, c: number) => void;
    readonly wasmrepairsteps_waiting: (a: number, b: number, c: number) => void;
    readonly wasmrobotplan_distances: (a: number, b: number) => void;
    readonly wasmrobotplan_new: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmrobotplan_newSearch: (a: number) => number;
    readonly wasmrobotplan_path: (a: number, b: number) => void;
    readonly wasmrobotplan_repair: (a: number) => number;
    readonly wasmrobotplan_walk: (a: number, b: number, c: number) => void;
    readonly wasmrobotplan_wall: (a: number, b: number, c: number, d: number) => void;
    readonly wasmrootresult_getConverged: (a: number) => number;
    readonly wasmrootresult_getFx: (a: number) => number;
    readonly wasmrootresult_getIterations: (a: number) => number;
    readonly wasmrootresult_getX: (a: number) => number;
    readonly wasmsimplexresult_getObjective: (a: number) => number;
    readonly wasmsimplexresult_getStatus: (a: number, b: number) => void;
    readonly wasmsimplexresult_getX: (a: number) => number;
    readonly wasmsimplexresult_new: (a: number, b: number, c: number, d: number) => void;
    readonly wasmsvd_getSigma: (a: number) => number;
    readonly wasmsvd_getU: (a: number) => number;
    readonly wasmsvd_getV: (a: number) => number;
    readonly wasmsvdsteps_action: (a: number, b: number, c: number) => void;
    readonly wasmsvdsteps_b: (a: number, b: number, c: number) => void;
    readonly wasmsvdsteps_index: (a: number, b: number) => number;
    readonly wasmsvdsteps_length: (a: number) => number;
    readonly wasmsvdsteps_new: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmsvdsteps_normal: (a: number, b: number, c: number) => void;
    readonly wasmsvdsteps_turns: (a: number, b: number, c: number) => void;
    readonly wasmsvdsteps_u: (a: number, b: number, c: number) => void;
    readonly wasmsvdsteps_v: (a: number, b: number, c: number) => void;
    readonly wasmsvm_train: (a: number, b: number, c: number, d: number) => void;
    readonly wasmsvmrbf_train: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly wasmsvmrbfresult_getBias: (a: number) => number;
    readonly wasmsvmrbfresult_getGamma: (a: number) => number;
    readonly wasmsvmrbfresult_getSupportVectors: (a: number) => number;
    readonly wasmsvmrbfresult_predict: (a: number, b: number, c: number) => number;
    readonly wasmsvmrbfresult_predictAll: (a: number, b: number, c: number) => void;
    readonly wasmsvmresult_getBias: (a: number) => number;
    readonly wasmsvmresult_getWeights: (a: number) => number;
    readonly wasmsvmresult_predict: (a: number, b: number, c: number) => number;
    readonly wasmsvmresult_predictAll: (a: number, b: number, c: number) => void;
    readonly wasmsvmsteps_gap: (a: number, b: number) => number;
    readonly wasmsvmsteps_length: (a: number) => number;
    readonly wasmsvmsteps_line: (a: number, b: number, c: number) => void;
    readonly wasmsvmsteps_new: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly wasmsvmsteps_pair: (a: number, b: number, c: number) => void;
    readonly wasmsvmsteps_picture: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly wasmsvmsteps_values: (a: number, b: number, c: number) => void;
    readonly wasmsvmsteps_weights: (a: number, b: number, c: number) => void;
    readonly wasmswarm_best: (a: number, b: number) => void;
    readonly wasmswarm_new: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly wasmswarm_particles: (a: number, b: number) => void;
    readonly wasmswarm_step: (a: number) => void;
    readonly wasmtraversalsteps_new: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly wasmtraversalsteps_nodes: (a: number, b: number) => void;
    readonly wasmtraversalsteps_parents: (a: number, b: number) => void;
    readonly wasmtraversalsteps_waiting: (a: number, b: number, c: number) => void;
    readonly wasmvector_add: (a: number, b: number, c: number) => void;
    readonly wasmvector_dot: (a: number, b: number, c: number) => void;
    readonly wasmvector_euclideanDistance: (a: number, b: number, c: number) => void;
    readonly wasmvector_fromArray: (a: number, b: number) => number;
    readonly wasmvector_get: (a: number, b: number) => number;
    readonly wasmvector_isEmpty: (a: number) => number;
    readonly wasmvector_len: (a: number) => number;
    readonly wasmvector_lerp: (a: number, b: number, c: number, d: number) => void;
    readonly wasmvector_new: (a: number) => number;
    readonly wasmvector_norm: (a: number) => number;
    readonly wasmvector_scale: (a: number, b: number) => number;
    readonly wasmvector_set: (a: number, b: number, c: number) => void;
    readonly wasmvector_sub: (a: number, b: number, c: number) => void;
    readonly wasmvector_toArray: (a: number, b: number) => void;
    readonly wave2d: (a: number, b: number) => number;
    readonly wave2dParams: (a: number, b: number, c: number, d: number) => number;
    readonly wheelRim: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly winding: (a: number, b: number, c: number, d: number) => void;
    readonly __wasm_bindgen_func_elem_1889: (a: number, b: number, c: number, d: any) => void;
    readonly __wasm_bindgen_func_elem_1889_468: (a: number, b: number, c: number, d: any) => void;
    readonly __wasm_bindgen_func_elem_1889_469: (a: number, b: number, c: number, d: any) => void;
    readonly __wasm_bindgen_func_elem_2906: (a: number, b: number, c: number, d: any) => void;
    readonly __wasm_bindgen_func_elem_2923: (a: number, b: number, c: any, d: any) => void;
    readonly __wbindgen_export: (a: number, b: number) => number;
    readonly __wbindgen_export2: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_export3: (a: number, b: number, c: number) => void;
    readonly __wbindgen_export4: (a: number) => void;
    readonly __wbindgen_export5: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_export6: (a: number, b: number) => void;
    readonly __wbindgen_add_to_stack_pointer: (a: number) => number;
    readonly __wbindgen_export7: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
