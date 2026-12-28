/* @ts-self-types="./mathlib.d.ts" */

/**
 * Label for DBSCAN noise points (not assigned to any cluster).
 * In JS this is the maximum 32-bit unsigned value when cast from u32.
 * @returns {number}
 */
export function NOISE_LABEL() {
    const ret = wasm.NOISE_LABEL();
    return ret >>> 0;
}

/**
 * Result of A*: path from start to goal, total distance, and predecessors.
 */
export class WasmAstarResult {
    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(WasmAstarResult.prototype);
        obj.__wbg_ptr = ptr;
        WasmAstarResultFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmAstarResultFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmastarresult_free(ptr, 0);
    }
    /**
     * Total distance from start to goal; `Infinity` if no path.
     * @returns {number}
     */
    getDist() {
        const ret = wasm.wasmastarresult_getDist(this.__wbg_ptr);
        return ret;
    }
    /**
     * Path from start to goal (empty if no path). Includes both start and goal.
     * @returns {Uint32Array}
     */
    getPath() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmastarresult_getPath(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Predecessor on shortest path; -1 for start or unreachable.
     * @returns {Int32Array}
     */
    getPredecessors() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmastarresult_getPredecessors(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayI32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Reconstruct path from start to `target`. Returns array of node indices, or empty if unreachable.
     * @param {number} target
     * @returns {Uint32Array}
     */
    pathTo(target) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmastarresult_pathTo(retptr, this.__wbg_ptr, target);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmAstarResult.prototype[Symbol.dispose] = WasmAstarResult.prototype.free;

/**
 * Result of BFS: visit order and depth per node.
 */
export class WasmBfsResult {
    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(WasmBfsResult.prototype);
        obj.__wbg_ptr = ptr;
        WasmBfsResultFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmBfsResultFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmbfsresult_free(ptr, 0);
    }
    /**
     * Depth from source (usize::MAX for unreachable).
     * @returns {Uint32Array}
     */
    getDepth() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmbfsresult_getDepth(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Visit order (nodes in discovery order).
     * @returns {Uint32Array}
     */
    getOrder() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmbfsresult_getOrder(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmBfsResult.prototype[Symbol.dispose] = WasmBfsResult.prototype.free;

/**
 * Camera and projection matrix builders (4×4, column-major).
 */
export class WasmCg {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmCgFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmcg_free(ptr, 0);
    }
    /**
     * Left-handed look-at view matrix.
     * @param {number} eye_x
     * @param {number} eye_y
     * @param {number} eye_z
     * @param {number} target_x
     * @param {number} target_y
     * @param {number} target_z
     * @param {number} up_x
     * @param {number} up_y
     * @param {number} up_z
     * @returns {WasmMatrix32}
     */
    static lookAtLh(eye_x, eye_y, eye_z, target_x, target_y, target_z, up_x, up_y, up_z) {
        const ret = wasm.wasmcg_lookAtLh(eye_x, eye_y, eye_z, target_x, target_y, target_z, up_x, up_y, up_z);
        return WasmMatrix32.__wrap(ret);
    }
    /**
     * Right-handed look-at view matrix: eye (x,y,z), target (x,y,z), up (x,y,z).
     * @param {number} eye_x
     * @param {number} eye_y
     * @param {number} eye_z
     * @param {number} target_x
     * @param {number} target_y
     * @param {number} target_z
     * @param {number} up_x
     * @param {number} up_y
     * @param {number} up_z
     * @returns {WasmMatrix32}
     */
    static lookAtRh(eye_x, eye_y, eye_z, target_x, target_y, target_z, up_x, up_y, up_z) {
        const ret = wasm.wasmcg_lookAtRh(eye_x, eye_y, eye_z, target_x, target_y, target_z, up_x, up_y, up_z);
        return WasmMatrix32.__wrap(ret);
    }
    /**
     * Orthographic projection: left, right, bottom, top, near, far.
     * @param {number} left
     * @param {number} right
     * @param {number} bottom
     * @param {number} top
     * @param {number} near
     * @param {number} far
     * @returns {WasmMatrix32}
     */
    static newOrthographic(left, right, bottom, top, near, far) {
        const ret = wasm.wasmcg_newOrthographic(left, right, bottom, top, near, far);
        return WasmMatrix32.__wrap(ret);
    }
    /**
     * Perspective projection: aspect = width/height, fov_y_rad vertical FOV (radians), near/far positive.
     * @param {number} aspect
     * @param {number} fov_y_rad
     * @param {number} near
     * @param {number} far
     * @returns {WasmMatrix32}
     */
    static newPerspective(aspect, fov_y_rad, near, far) {
        const ret = wasm.wasmcg_newPerspective(aspect, fov_y_rad, near, far);
        return WasmMatrix32.__wrap(ret);
    }
    /**
     * Translation matrix with (x, y, z).
     * @param {number} x
     * @param {number} y
     * @param {number} z
     * @returns {WasmMatrix32}
     */
    static newTranslation(x, y, z) {
        const ret = wasm.wasmcg_newTranslation(x, y, z);
        return WasmMatrix32.__wrap(ret);
    }
}
if (Symbol.dispose) WasmCg.prototype[Symbol.dispose] = WasmCg.prototype.free;

/**
 * Cholesky decomposition: A = L L^T for symmetric positive definite A.
 */
export class WasmCholesky {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmCholeskyFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmcholesky_free(ptr, 0);
    }
    /**
     * Lower triangular factor L (A = L L^T).
     * @returns {WasmMatrix}
     */
    getL() {
        const ret = wasm.wasmcholesky_getL(this.__wbg_ptr);
        return WasmMatrix.__wrap(ret);
    }
    /**
     * Compute Cholesky decomposition of matrix A. A must be square and symmetric positive definite.
     * @param {WasmMatrix} a
     */
    constructor(a) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(a, WasmMatrix);
            wasm.wasmcholesky_new(retptr, a.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            this.__wbg_ptr = r0 >>> 0;
            WasmCholeskyFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Solve Ax = b where A = L L^T. Returns x.
     * @param {WasmVector} b
     * @returns {WasmVector}
     */
    solve(b) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(b, WasmVector);
            wasm.wasmcholesky_solve(retptr, this.__wbg_ptr, b.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmVector.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmCholesky.prototype[Symbol.dispose] = WasmCholesky.prototype.free;

/**
 * Result of D* Lite: path from start to goal and total distance.
 */
export class WasmDStarLiteResult {
    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(WasmDStarLiteResult.prototype);
        obj.__wbg_ptr = ptr;
        WasmDStarLiteResultFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmDStarLiteResultFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmdstarliteresult_free(ptr, 0);
    }
    /**
     * Total distance from start to goal; `Infinity` if no path.
     * @returns {number}
     */
    getDist() {
        const ret = wasm.wasmastarresult_getDist(this.__wbg_ptr);
        return ret;
    }
    /**
     * Path from start to goal (empty if no path). Includes both start and goal.
     * @returns {Uint32Array}
     */
    getPath() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmdstarliteresult_getPath(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmDStarLiteResult.prototype[Symbol.dispose] = WasmDStarLiteResult.prototype.free;

/**
 * Result of DBSCAN clustering: labels (cluster index or noise).
 */
export class WasmDbscan {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmDbscanFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmdbscan_free(ptr, 0);
    }
    /**
     * Cluster label for each sample (0, 1, ...) or `NOISE_LABEL` for noise.
     * @returns {Uint32Array}
     */
    getLabels() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmdbscan_getLabels(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Whether sample `i` is classified as noise.
     * @param {number} i
     * @returns {boolean}
     */
    isNoise(i) {
        const ret = wasm.wasmdbscan_isNoise(this.__wbg_ptr, i);
        return ret !== 0;
    }
    /**
     * Number of clusters (excluding noise).
     * @returns {number}
     */
    nClusters() {
        const ret = wasm.wasmdbscan_nClusters(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Run DBSCAN on data matrix (rows = samples, cols = features).
     * Points within `eps` (Euclidean) are neighbors; core points have at least `min_pts` neighbors.
     * @param {WasmMatrix} data
     * @param {number} eps
     * @param {number} min_pts
     */
    constructor(data, eps, min_pts) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(data, WasmMatrix);
            wasm.wasmdbscan_new(retptr, data.__wbg_ptr, eps, min_pts);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            this.__wbg_ptr = r0 >>> 0;
            WasmDbscanFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmDbscan.prototype[Symbol.dispose] = WasmDbscan.prototype.free;

/**
 * Result of Dijkstra: distances and predecessors.
 */
export class WasmDijkstraResult {
    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(WasmDijkstraResult.prototype);
        obj.__wbg_ptr = ptr;
        WasmDijkstraResultFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmDijkstraResultFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmdijkstraresult_free(ptr, 0);
    }
    /**
     * Distance from source to `target`; `Infinity` if unreachable.
     * @param {number} target
     * @returns {number}
     */
    distanceTo(target) {
        const ret = wasm.wasmdijkstraresult_distanceTo(this.__wbg_ptr, target);
        return ret;
    }
    /**
     * Distance from source to each node (`Infinity` if unreachable).
     * @returns {Float64Array}
     */
    getDistances() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmdijkstraresult_getDistances(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Predecessor on shortest path; `null` for source or unreachable.
     * Returns -1 for null (JS doesn't have Option<usize>).
     * @returns {Int32Array}
     */
    getPredecessors() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmdijkstraresult_getPredecessors(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayI32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Reconstruct path from source to `target`. Returns array of node indices, or empty if unreachable.
     * @param {number} target
     * @returns {Uint32Array}
     */
    pathTo(target) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmdijkstraresult_pathTo(retptr, this.__wbg_ptr, target);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmDijkstraResult.prototype[Symbol.dispose] = WasmDijkstraResult.prototype.free;

/**
 * Distance metric functions.
 */
export class WasmDistance {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmDistanceFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmdistance_free(ptr, 0);
    }
    /**
     * Chebyshev (L-infinity) distance between two vectors.
     * @param {WasmVector} a
     * @param {WasmVector} b
     * @returns {number}
     */
    static chebyshev(a, b) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(a, WasmVector);
            _assertClass(b, WasmVector);
            wasm.wasmdistance_chebyshev(retptr, a.__wbg_ptr, b.__wbg_ptr);
            var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeObject(r2);
            }
            return r0;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Cosine distance between two vectors (1 - cosine_similarity).
     * @param {WasmVector} a
     * @param {WasmVector} b
     * @returns {number}
     */
    static cosineDistance(a, b) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(a, WasmVector);
            _assertClass(b, WasmVector);
            wasm.wasmdistance_cosineDistance(retptr, a.__wbg_ptr, b.__wbg_ptr);
            var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeObject(r2);
            }
            return r0;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Cosine similarity between two vectors (1 = identical direction, 0 = orthogonal, -1 = opposite).
     * @param {WasmVector} a
     * @param {WasmVector} b
     * @returns {number}
     */
    static cosineSimilarity(a, b) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(a, WasmVector);
            _assertClass(b, WasmVector);
            wasm.wasmdistance_cosineSimilarity(retptr, a.__wbg_ptr, b.__wbg_ptr);
            var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeObject(r2);
            }
            return r0;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Manhattan (L1) distance between two vectors.
     * @param {WasmVector} a
     * @param {WasmVector} b
     * @returns {number}
     */
    static manhattan(a, b) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(a, WasmVector);
            _assertClass(b, WasmVector);
            wasm.wasmdistance_manhattan(retptr, a.__wbg_ptr, b.__wbg_ptr);
            var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeObject(r2);
            }
            return r0;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Minkowski distance with exponent p.
     * @param {WasmVector} a
     * @param {WasmVector} b
     * @param {number} p
     * @returns {number}
     */
    static minkowski(a, b, p) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(a, WasmVector);
            _assertClass(b, WasmVector);
            wasm.wasmdistance_minkowski(retptr, a.__wbg_ptr, b.__wbg_ptr, p);
            var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeObject(r2);
            }
            return r0;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmDistance.prototype[Symbol.dispose] = WasmDistance.prototype.free;

/**
 * Dual quaternion for rigid transforms (rotation + translation), usable from JavaScript.
 */
export class WasmDualQuat {
    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(WasmDualQuat.prototype);
        obj.__wbg_ptr = ptr;
        WasmDualQuatFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmDualQuatFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmdualquat_free(ptr, 0);
    }
    /**
     * Create from 8 components: [real_w, real_x, real_y, real_z, dual_w, dual_x, dual_y, dual_z].
     * @param {Float32Array} data
     * @returns {WasmDualQuat}
     */
    static fromArray(data) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            const ptr0 = passArrayF32ToWasm0(data, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmdualquat_fromArray(retptr, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmDualQuat.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Build from rotation quaternion (4 components w,x,y,z) and translation (3 components x,y,z).
     * @param {Float32Array} quat
     * @param {Float32Array} t
     * @returns {WasmDualQuat}
     */
    static fromRotationAndTranslation(quat, t) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            const ptr0 = passArrayF32ToWasm0(quat, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            const ptr1 = passArrayF32ToWasm0(t, wasm.__wbindgen_export);
            const len1 = WASM_VECTOR_LEN;
            wasm.wasmdualquat_fromRotationAndTranslation(retptr, ptr0, len0, ptr1, len1);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmDualQuat.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Identity rigid transform.
     * @returns {WasmDualQuat}
     */
    static identity() {
        const ret = wasm.wasmdualquat_identity();
        return WasmDualQuat.__wrap(ret);
    }
    /**
     * Compose with another dual quaternion: this * other.
     * @param {WasmDualQuat} other
     * @returns {WasmDualQuat}
     */
    mul(other) {
        _assertClass(other, WasmDualQuat);
        const ret = wasm.wasmdualquat_mul(this.__wbg_ptr, other.__wbg_ptr);
        return WasmDualQuat.__wrap(ret);
    }
    /**
     * Return components as array [real_w, real_x, real_y, real_z, dual_w, dual_x, dual_y, dual_z].
     * @returns {Float32Array}
     */
    toArray() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmdualquat_toArray(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Extract 4×4 rigid transform matrix.
     * @returns {WasmMatrix32}
     */
    toMatrix4() {
        const ret = wasm.wasmdualquat_toMatrix4(this.__wbg_ptr);
        return WasmMatrix32.__wrap(ret);
    }
    /**
     * Transform a 3D point (x, y, z). Returns [x', y', z'].
     * @param {number} x
     * @param {number} y
     * @param {number} z
     * @returns {Float32Array}
     */
    transformPoint(x, y, z) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmdualquat_transformPoint(retptr, this.__wbg_ptr, x, y, z);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmDualQuat.prototype[Symbol.dispose] = WasmDualQuat.prototype.free;

/**
 * Directed weighted graph for pathfinding (Dijkstra, A*).
 */
export class WasmGraph {
    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(WasmGraph.prototype);
        obj.__wbg_ptr = ptr;
        WasmGraphFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmGraphFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmgraph_free(ptr, 0);
    }
    /**
     * Add a directed edge from `u` to `v` with weight `w`.
     * @param {number} u
     * @param {number} v
     * @param {number} w
     */
    addEdge(u, v, w) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmgraph_addEdge(retptr, this.__wbg_ptr, u, v, w);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            if (r1) {
                throw takeObject(r0);
            }
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Add an undirected edge between `u` and `v` with weight `w`.
     * @param {number} u
     * @param {number} v
     * @param {number} w
     */
    addEdgeUndirected(u, v, w) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmgraph_addEdgeUndirected(retptr, this.__wbg_ptr, u, v, w);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            if (r1) {
                throw takeObject(r0);
            }
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Run A* from `start` to `goal` with zero heuristic (equivalent to Dijkstra).
     * @param {number} start
     * @param {number} goal
     * @returns {WasmAstarResult}
     */
    astar(start, goal) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmgraph_astar(retptr, this.__wbg_ptr, start, goal);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmAstarResult.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Run A* from `start` to `goal` with Manhattan heuristic for a grid (node index = row*cols + col).
     * Use on a graph built with [`fromGrid2d`](Self::fromGrid2d). Much faster than Dijkstra when only one path is needed.
     * @param {number} _rows
     * @param {number} cols
     * @param {number} start
     * @param {number} goal
     * @returns {WasmAstarResult}
     */
    astarGrid(_rows, cols, start, goal) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmgraph_astarGrid(retptr, this.__wbg_ptr, _rows, cols, start, goal);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmAstarResult.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Run A* from `start` to `goal` with Euclidean heuristic from node coordinates.
     * `coords` must have rows = `num_nodes` and cols = 2 or 3 (x,y or x,y,z).
     * @param {number} start
     * @param {number} goal
     * @param {WasmMatrix} coords
     * @returns {WasmAstarResult}
     */
    astarWithCoords(start, goal, coords) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(coords, WasmMatrix);
            wasm.wasmgraph_astarWithCoords(retptr, this.__wbg_ptr, start, goal, coords.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmAstarResult.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * BFS from source. Treats graph as undirected.
     * @param {number} source
     * @returns {WasmBfsResult}
     */
    bfs(source) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmgraph_bfs(retptr, this.__wbg_ptr, source);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmBfsResult.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * DFS postorder from source. Treats graph as undirected.
     * @param {number} source
     * @returns {Uint32Array}
     */
    dfsPostorder(source) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmgraph_dfsPostorder(retptr, this.__wbg_ptr, source);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeObject(r2);
            }
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * DFS preorder from source. Treats graph as undirected.
     * @param {number} source
     * @returns {Uint32Array}
     */
    dfsPreorder(source) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmgraph_dfsPreorder(retptr, this.__wbg_ptr, source);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeObject(r2);
            }
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Run Dijkstra from `source`. Returns distances and predecessors.
     * @param {number} source
     * @returns {WasmDijkstraResult}
     */
    dijkstra(source) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmgraph_dijkstra(retptr, this.__wbg_ptr, source);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmDijkstraResult.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * DSatur vertex coloring. Returns array of color indices (one per node).
     * @returns {Uint32Array}
     */
    dsaturColoring() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmgraph_dsaturColoring(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Run D* Lite (one-shot replan) from `start` to `goal`. Mutates the graph internally.
     * @param {number} start
     * @param {number} goal
     * @returns {WasmDStarLiteResult}
     */
    dstarLite(start, goal) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmgraph_dstarLite(retptr, this.__wbg_ptr, start, goal);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmDStarLiteResult.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Build a graph from a flat edge list: `[u0, v0, w0, u1, v1, w1, ...]` (u→v with weight w).
     * @param {number} n
     * @param {Float64Array} edges
     * @returns {WasmGraph}
     */
    static fromEdges(n, edges) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            const ptr0 = passArrayF64ToWasm0(edges, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmgraph_fromEdges(retptr, n, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmGraph.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Build an undirected 4-connected grid graph with `rows * cols` nodes (unit weight).
     * Node index = `r * cols + c`. Use with [`astarGrid`](Self::astarGrid) for fast pathfinding.
     * @param {number} rows
     * @param {number} cols
     * @returns {WasmGraph}
     */
    static fromGrid2d(rows, cols) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmgraph_fromGrid2d(retptr, rows, cols);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmGraph.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Build an undirected 4-connected grid graph with per-edge weights.
     * `weights` order: horizontal edges row-by-row (`rows * (cols - 1)`), then vertical
     * edges column-by-column (`(rows - 1) * cols`). Length must equal
     * `2 * rows * cols - rows - cols`. Use with [`astarGrid`](Self::astarGrid) for pathfinding.
     * @param {number} rows
     * @param {number} cols
     * @param {Float64Array} weights
     * @returns {WasmGraph}
     */
    static fromGrid2dEdgeWeights(rows, cols, weights) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            const ptr0 = passArrayF64ToWasm0(weights, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmgraph_fromGrid2dEdgeWeights(retptr, rows, cols, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmGraph.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Greedy vertex coloring. Returns array of color indices (one per node).
     * @returns {Uint32Array}
     */
    greedyVertexColoring() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmgraph_greedyVertexColoring(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Returns 2-coloring if bipartite, or `null` if graph has odd cycle.
     * @returns {Uint32Array | undefined}
     */
    isBipartite() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmgraph_isBipartite(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            let v1;
            if (r0 !== 0) {
                v1 = getArrayU32FromWasm0(r0, r1).slice();
                wasm.__wbindgen_export4(r0, r1 * 4, 4);
            }
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Create a graph with `n` nodes and no edges.
     * @param {number} n
     */
    constructor(n) {
        const ret = wasm.wasmgraph_new(n);
        this.__wbg_ptr = ret >>> 0;
        WasmGraphFinalization.register(this, this.__wbg_ptr, this);
        return this;
    }
    /**
     * Total number of directed edges.
     * @returns {number}
     */
    numEdges() {
        const ret = wasm.wasmgraph_numEdges(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Number of nodes.
     * @returns {number}
     */
    numNodes() {
        const ret = wasm.wasmgraph_numNodes(this.__wbg_ptr);
        return ret >>> 0;
    }
}
if (Symbol.dispose) WasmGraph.prototype[Symbol.dispose] = WasmGraph.prototype.free;

/**
 * Result of K-means clustering: labels and centroids.
 */
export class WasmKmeans {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmKmeansFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmkmeans_free(ptr, 0);
    }
    /**
     * Centroid matrix (k rows × features columns).
     * @returns {WasmMatrix}
     */
    getCentroids() {
        const ret = wasm.wasmkmeans_getCentroids(this.__wbg_ptr);
        return WasmMatrix.__wrap(ret);
    }
    /**
     * Cluster label for each sample (0 to k-1).
     * @returns {Uint32Array}
     */
    getLabels() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmkmeans_getLabels(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Number of clusters.
     * @returns {number}
     */
    nClusters() {
        const ret = wasm.wasmgraph_numNodes(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Run K-means on data matrix (rows = samples, cols = features).
     * `k` is the number of clusters. `max_iters` is maximum iterations (0 = 300).
     * @param {WasmMatrix} data
     * @param {number} k
     * @param {number} max_iters
     */
    constructor(data, k, max_iters) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(data, WasmMatrix);
            wasm.wasmkmeans_new(retptr, data.__wbg_ptr, k, max_iters);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            this.__wbg_ptr = r0 >>> 0;
            WasmKmeansFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmKmeans.prototype[Symbol.dispose] = WasmKmeans.prototype.free;

/**
 * Result of L-BFGS-B: best position, cost, and iterations.
 */
export class WasmLbfgsbResult {
    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(WasmLbfgsbResult.prototype);
        obj.__wbg_ptr = ptr;
        WasmLbfgsbResultFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmLbfgsbResultFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmlbfgsbresult_free(ptr, 0);
    }
    /**
     * Cost at best position.
     * @returns {number}
     */
    getBestCost() {
        const ret = wasm.wasmastarresult_getDist(this.__wbg_ptr);
        return ret;
    }
    /**
     * Best position found (within bounds).
     * @returns {Float64Array}
     */
    getBestPosition() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmlbfgsbresult_getBestPosition(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Number of iterations performed.
     * @returns {number}
     */
    getIterations() {
        const ret = wasm.wasmgraph_numNodes(this.__wbg_ptr);
        return ret >>> 0;
    }
}
if (Symbol.dispose) WasmLbfgsbResult.prototype[Symbol.dispose] = WasmLbfgsbResult.prototype.free;

/**
 * Result of Levenberg-Marquardt.
 */
export class WasmLmResult {
    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(WasmLmResult.prototype);
        obj.__wbg_ptr = ptr;
        WasmLmResultFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmLmResultFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmlmresult_free(ptr, 0);
    }
    /**
     * @returns {Float64Array}
     */
    getBestPosition() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmlbfgsbresult_getBestPosition(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * @returns {number}
     */
    getIterations() {
        const ret = wasm.wasmgraph_numNodes(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    getResidualNormSq() {
        const ret = wasm.wasmastarresult_getDist(this.__wbg_ptr);
        return ret;
    }
}
if (Symbol.dispose) WasmLmResult.prototype[Symbol.dispose] = WasmLmResult.prototype.free;

/**
 * LU decomposition: P A = L U for general square A.
 */
export class WasmLu {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmLuFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmlu_free(ptr, 0);
    }
    /**
     * Determinant of the original matrix.
     * @returns {number}
     */
    determinant() {
        const ret = wasm.wasmlu_determinant(this.__wbg_ptr);
        return ret;
    }
    /**
     * Combined LU factor (L unit lower, U upper).
     * @returns {WasmMatrix}
     */
    getLU() {
        const ret = wasm.wasmlu_getLU(this.__wbg_ptr);
        return WasmMatrix.__wrap(ret);
    }
    /**
     * Compute LU decomposition of matrix A. A must be square and non-singular.
     * @param {WasmMatrix} a
     */
    constructor(a) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(a, WasmMatrix);
            wasm.wasmlu_new(retptr, a.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            this.__wbg_ptr = r0 >>> 0;
            WasmLuFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Solve Ax = b. Returns x.
     * @param {WasmVector} b
     * @returns {WasmVector}
     */
    solve(b) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(b, WasmVector);
            wasm.wasmlu_solve(retptr, this.__wbg_ptr, b.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmVector.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmLu.prototype[Symbol.dispose] = WasmLu.prototype.free;

/**
 * A dense matrix accessible from JavaScript.
 */
export class WasmMatrix {
    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(WasmMatrix.prototype);
        obj.__wbg_ptr = ptr;
        WasmMatrixFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmMatrixFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmmatrix_free(ptr, 0);
    }
    /**
     * Matrix addition.
     * @param {WasmMatrix} other
     * @returns {WasmMatrix}
     */
    add(other) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(other, WasmMatrix);
            wasm.wasmmatrix_add(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmMatrix.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Get the number of columns.
     * @returns {number}
     */
    get cols() {
        const ret = wasm.wasmmatrix32_cols(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Damped least-squares: minimize ‖Ax − b‖² + λ²‖x‖² for (generally rectangular) A.
     * Returns x or an error if the normal-equations system is singular.
     * @param {WasmVector} b
     * @param {number} lambda_sq
     * @returns {WasmVector}
     */
    dampedLeastSquares(b, lambda_sq) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(b, WasmVector);
            wasm.wasmmatrix_dampedLeastSquares(retptr, this.__wbg_ptr, b.__wbg_ptr, lambda_sq);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmVector.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Create a matrix from a flat array (column-major order).
     * @param {number} rows
     * @param {number} cols
     * @param {Float64Array} data
     * @returns {WasmMatrix}
     */
    static fromArray(rows, cols, data) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            const ptr0 = passArrayF64ToWasm0(data, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmmatrix_fromArray(retptr, rows, cols, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmMatrix.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Get element at (i, j).
     * @param {number} i
     * @param {number} j
     * @returns {number}
     */
    get(i, j) {
        const ret = wasm.wasmmatrix_get(this.__wbg_ptr, i, j);
        return ret;
    }
    /**
     * Create an identity matrix.
     * @param {number} n
     * @returns {WasmMatrix}
     */
    static identity(n) {
        const ret = wasm.wasmmatrix_identity(n);
        return WasmMatrix.__wrap(ret);
    }
    /**
     * Matrix multiplication.
     * @param {WasmMatrix} other
     * @returns {WasmMatrix}
     */
    mul(other) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(other, WasmMatrix);
            wasm.wasmmatrix_mul(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmMatrix.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Matrix-vector multiplication.
     * @param {WasmVector} v
     * @returns {WasmVector}
     */
    mulVector(v) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(v, WasmVector);
            wasm.wasmmatrix_mulVector(retptr, this.__wbg_ptr, v.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmVector.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Create a new zero matrix with given dimensions (column-major).
     * @param {number} rows
     * @param {number} cols
     */
    constructor(rows, cols) {
        const ret = wasm.wasmmatrix_new(rows, cols);
        this.__wbg_ptr = ret >>> 0;
        WasmMatrixFinalization.register(this, this.__wbg_ptr, this);
        return this;
    }
    /**
     * Get the number of rows.
     * @returns {number}
     */
    get rows() {
        const ret = wasm.wasmmatrix32_rows(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Scalar multiplication.
     * @param {number} scalar
     * @returns {WasmMatrix}
     */
    scale(scalar) {
        const ret = wasm.wasmmatrix_scale(this.__wbg_ptr, scalar);
        return WasmMatrix.__wrap(ret);
    }
    /**
     * Set element at (i, j).
     * @param {number} i
     * @param {number} j
     * @param {number} value
     */
    set(i, j, value) {
        wasm.wasmmatrix_set(this.__wbg_ptr, i, j, value);
    }
    /**
     * Solve Ax = b for square matrix A. Returns x or an error if A is singular or not square.
     * @param {WasmVector} b
     * @returns {WasmVector}
     */
    solve(b) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(b, WasmVector);
            wasm.wasmmatrix_solve(retptr, this.__wbg_ptr, b.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmVector.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Matrix subtraction.
     * @param {WasmMatrix} other
     * @returns {WasmMatrix}
     */
    sub(other) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(other, WasmMatrix);
            wasm.wasmmatrix_sub(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmMatrix.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Economical SVD: returns U, V, and singular values sigma (min(m,n) components).
     * @returns {WasmSvd}
     */
    svdEcon() {
        const ret = wasm.wasmmatrix_svdEcon(this.__wbg_ptr);
        return WasmSvd.__wrap(ret);
    }
    /**
     * Async economical SVD. Returns a Promise that resolves to U, V, and sigma. Runs the same
     * CPU SVD; use for loading states. For very large matrices, run sync svdEcon() in a Web Worker.
     * @returns {Promise<any>}
     */
    svdEconAsync() {
        const ret = wasm.wasmmatrix_svdEconAsync(this.__wbg_ptr);
        return takeObject(ret);
    }
    /**
     * Return data as a flat Float64Array (column-major).
     * @returns {Float64Array}
     */
    toArray() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmmatrix_toArray(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Transpose the matrix (returns new matrix).
     * @returns {WasmMatrix}
     */
    transpose() {
        const ret = wasm.wasmmatrix_transpose(this.__wbg_ptr);
        return WasmMatrix.__wrap(ret);
    }
}
if (Symbol.dispose) WasmMatrix.prototype[Symbol.dispose] = WasmMatrix.prototype.free;

/**
 * A 32-bit float matrix for 3D graphics operations.
 */
export class WasmMatrix32 {
    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(WasmMatrix32.prototype);
        obj.__wbg_ptr = ptr;
        WasmMatrix32Finalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmMatrix32Finalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmmatrix32_free(ptr, 0);
    }
    /**
     * Matrix addition (element-wise). Same dimensions required.
     * @param {WasmMatrix32} other
     * @returns {WasmMatrix32}
     */
    add(other) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(other, WasmMatrix32);
            wasm.wasmmatrix32_add(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmMatrix32.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Get the number of columns.
     * @returns {number}
     */
    get cols() {
        const ret = wasm.wasmmatrix32_cols(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Create a matrix from a flat array (column-major order).
     * @param {number} rows
     * @param {number} cols
     * @param {Float32Array} data
     * @returns {WasmMatrix32}
     */
    static fromArray(rows, cols, data) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            const ptr0 = passArrayF32ToWasm0(data, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmmatrix32_fromArray(retptr, rows, cols, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmMatrix32.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Get element at (i, j).
     * @param {number} i
     * @param {number} j
     * @returns {number}
     */
    get(i, j) {
        const ret = wasm.wasmmatrix32_get(this.__wbg_ptr, i, j);
        return ret;
    }
    /**
     * Create a 4x4 identity matrix.
     * @returns {WasmMatrix32}
     */
    static identity4() {
        const ret = wasm.wasmmatrix32_identity4();
        return WasmMatrix32.__wrap(ret);
    }
    /**
     * Inverse for 4×4 matrices (e.g. view/model). Errors if not 4×4.
     * @returns {WasmMatrix32}
     */
    inverse() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmmatrix32_inverse(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmMatrix32.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Matrix multiplication on CPU only (for fair CPU vs GPU comparison in demos).
     * Computes C = A × B using a triple loop; does not use the GPU backend.
     * @param {WasmMatrix32} other
     * @returns {WasmMatrix32}
     */
    matmulF32Cpu(other) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(other, WasmMatrix32);
            wasm.wasmmatrix32_matmulF32Cpu(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmMatrix32.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * CPU matmul with optional progress callback. Calls `progressCallback(progress)` with
     * progress in [0, 1] during the loop. Use from JS to report progress (e.g. in a worker).
     * @param {WasmMatrix32} other
     * @param {Function} progress_callback
     * @returns {WasmMatrix32}
     */
    matmulF32CpuWithProgress(other, progress_callback) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(other, WasmMatrix32);
            wasm.wasmmatrix32_matmulF32CpuWithProgress(retptr, this.__wbg_ptr, other.__wbg_ptr, addBorrowedObject(progress_callback));
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmMatrix32.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
            heap[stack_pointer++] = undefined;
        }
    }
    /**
     * Matrix multiplication.
     * @param {WasmMatrix32} other
     * @returns {WasmMatrix32}
     */
    mul(other) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(other, WasmMatrix32);
            wasm.wasmmatrix32_mul(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmMatrix32.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Matrix-vector product y = A × x. x must have length cols(); returns vector of length rows().
     * @param {Float32Array} x
     * @returns {Float32Array}
     */
    mulVectorF32(x) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            const ptr0 = passArrayF32ToWasm0(x, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmmatrix32_mulVectorF32(retptr, this.__wbg_ptr, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeObject(r2);
            }
            var v2 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v2;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Create a new zero matrix with given dimensions.
     * @param {number} rows
     * @param {number} cols
     */
    constructor(rows, cols) {
        const ret = wasm.wasmmatrix32_new(rows, cols);
        this.__wbg_ptr = ret >>> 0;
        WasmMatrix32Finalization.register(this, this.__wbg_ptr, this);
        return this;
    }
    /**
     * Create a 4x4 rotation matrix from Euler angles (radians).
     * @param {number} rx
     * @param {number} ry
     * @param {number} rz
     * @returns {WasmMatrix32}
     */
    static rotation(rx, ry, rz) {
        const ret = wasm.wasmmatrix32_rotation(rx, ry, rz);
        return WasmMatrix32.__wrap(ret);
    }
    /**
     * Get the number of rows.
     * @returns {number}
     */
    get rows() {
        const ret = wasm.wasmmatrix32_rows(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Matrix scaling: returns scalar * this.
     * @param {number} scalar
     * @returns {WasmMatrix32}
     */
    scale(scalar) {
        const ret = wasm.wasmmatrix32_scale(this.__wbg_ptr, scalar);
        return WasmMatrix32.__wrap(ret);
    }
    /**
     * Set element at (i, j).
     * @param {number} i
     * @param {number} j
     * @param {number} value
     */
    set(i, j, value) {
        wasm.wasmmatrix32_set(this.__wbg_ptr, i, j, value);
    }
    /**
     * Return data as a flat array.
     * @returns {Float32Array}
     */
    toArray() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmmatrix32_toArray(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Transform a 3D point (x, y, z) by this 4×4 matrix. Returns [x', y', z'].
     * @param {number} x
     * @param {number} y
     * @param {number} z
     * @returns {Float32Array}
     */
    transformPoint(x, y, z) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmmatrix32_transformPoint(retptr, this.__wbg_ptr, x, y, z);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeObject(r2);
            }
            var v1 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Transform a 3D direction (x, y, z) by the 3×3 part only (no translation).
     * @param {number} x
     * @param {number} y
     * @param {number} z
     * @returns {Float32Array}
     */
    transformVector(x, y, z) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmmatrix32_transformVector(retptr, this.__wbg_ptr, x, y, z);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeObject(r2);
            }
            var v1 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Transpose (returns new matrix).
     * @returns {WasmMatrix32}
     */
    transpose() {
        const ret = wasm.wasmmatrix32_transpose(this.__wbg_ptr);
        return WasmMatrix32.__wrap(ret);
    }
}
if (Symbol.dispose) WasmMatrix32.prototype[Symbol.dispose] = WasmMatrix32.prototype.free;

/**
 * ODE result: t and y arrays.
 */
export class WasmOdeResult {
    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(WasmOdeResult.prototype);
        obj.__wbg_ptr = ptr;
        WasmOdeResultFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmOdeResultFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmoderesult_free(ptr, 0);
    }
    /**
     * @returns {Float64Array}
     */
    getT() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmoderesult_getT(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * @returns {Float64Array}
     */
    getY() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmoderesult_getY(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * @param {number} i
     * @returns {Float64Array | undefined}
     */
    getYAt(i) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmoderesult_getYAt(retptr, this.__wbg_ptr, i);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            let v1;
            if (r0 !== 0) {
                v1 = getArrayF64FromWasm0(r0, r1).slice();
                wasm.__wbindgen_export4(r0, r1 * 8, 8);
            }
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmOdeResult.prototype[Symbol.dispose] = WasmOdeResult.prototype.free;

/**
 * Result of PCA: mean, components, and explained variance.
 */
export class WasmPca {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmPcaFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmpca_free(ptr, 0);
    }
    /**
     * Principal components matrix (features × components); each column is a PC.
     * @returns {WasmMatrix}
     */
    getComponents() {
        const ret = wasm.wasmpca_getComponents(this.__wbg_ptr);
        return WasmMatrix.__wrap(ret);
    }
    /**
     * Explained variance for each component.
     * @returns {WasmVector}
     */
    getExplainedVariance() {
        const ret = wasm.wasmpca_getExplainedVariance(this.__wbg_ptr);
        return WasmVector.__wrap(ret);
    }
    /**
     * Mean vector (one per feature).
     * @returns {WasmVector}
     */
    getMean() {
        const ret = wasm.wasmpca_getMean(this.__wbg_ptr);
        return WasmVector.__wrap(ret);
    }
    /**
     * Number of components.
     * @returns {number}
     */
    nComponents() {
        const ret = wasm.wasmpca_nComponents(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Run PCA on data matrix (rows = samples, cols = features).
     * Returns mean, principal components, and explained variance.
     * If `n_components` is 0, all components are kept.
     * @param {WasmMatrix} data
     * @param {number} n_components
     */
    constructor(data, n_components) {
        _assertClass(data, WasmMatrix);
        const ret = wasm.wasmpca_new(data.__wbg_ptr, n_components);
        this.__wbg_ptr = ret >>> 0;
        WasmPcaFinalization.register(this, this.__wbg_ptr, this);
        return this;
    }
    /**
     * Project data onto principal components. Returns projected matrix (samples × components).
     * @param {WasmMatrix} data
     * @returns {WasmMatrix}
     */
    transform(data) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(data, WasmMatrix);
            wasm.wasmpca_transform(retptr, this.__wbg_ptr, data.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmMatrix.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Project f32 data onto principal components using GPU matmul. Returns a Promise that resolves
     * to the projected matrix (samples × components) or null if GPU is not available or fails.
     * Call after initGpuAsync(). Falls back to sync transform() with f64 data if result is null.
     * @param {WasmMatrix32} data
     * @returns {Promise<any>}
     */
    transformF32GpuAsync(data) {
        _assertClass(data, WasmMatrix32);
        const ret = wasm.wasmpca_transformF32GpuAsync(this.__wbg_ptr, data.__wbg_ptr);
        return takeObject(ret);
    }
}
if (Symbol.dispose) WasmPca.prototype[Symbol.dispose] = WasmPca.prototype.free;

/**
 * Result of PSO: best position, cost, and iterations.
 */
export class WasmPsoResult {
    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(WasmPsoResult.prototype);
        obj.__wbg_ptr = ptr;
        WasmPsoResultFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmPsoResultFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmpsoresult_free(ptr, 0);
    }
    /**
     * Cost at best position.
     * @returns {number}
     */
    getBestCost() {
        const ret = wasm.wasmastarresult_getDist(this.__wbg_ptr);
        return ret;
    }
    /**
     * Best position found.
     * @returns {Float64Array}
     */
    getBestPosition() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmlbfgsbresult_getBestPosition(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Number of iterations performed.
     * @returns {number}
     */
    getIterations() {
        const ret = wasm.wasmgraph_numNodes(this.__wbg_ptr);
        return ret >>> 0;
    }
}
if (Symbol.dispose) WasmPsoResult.prototype[Symbol.dispose] = WasmPsoResult.prototype.free;

/**
 * Result of PSO with per-iteration global best (for trajectory visualization).
 */
export class WasmPsoResultWithHistory {
    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(WasmPsoResultWithHistory.prototype);
        obj.__wbg_ptr = ptr;
        WasmPsoResultWithHistoryFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmPsoResultWithHistoryFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmpsoresultwithhistory_free(ptr, 0);
    }
    /**
     * @returns {number}
     */
    getBestCost() {
        const ret = wasm.wasmastarresult_getDist(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {Float64Array}
     */
    getBestPosition() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmpsoresultwithhistory_getBestPosition(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Global best cost at each iteration.
     * @returns {Float64Array}
     */
    getHistoryCosts() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmpsoresultwithhistory_getHistoryCosts(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Global best position at each iteration, row-major: [iter0_x0, iter0_x1, ..., iter1_x0, ...].
     * @returns {Float64Array}
     */
    getHistoryPositions() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmpsoresultwithhistory_getHistoryPositions(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * @returns {number}
     */
    getIterations() {
        const ret = wasm.wasmpsoresultwithhistory_getIterations(this.__wbg_ptr);
        return ret >>> 0;
    }
}
if (Symbol.dispose) WasmPsoResultWithHistory.prototype[Symbol.dispose] = WasmPsoResultWithHistory.prototype.free;

/**
 * QR decomposition: A = Q R.
 */
export class WasmQr {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmQrFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmqr_free(ptr, 0);
    }
    /**
     * Orthonormal factor Q.
     * @returns {WasmMatrix}
     */
    getQ() {
        const ret = wasm.wasmqr_getQ(this.__wbg_ptr);
        return WasmMatrix.__wrap(ret);
    }
    /**
     * Upper triangular factor R.
     * @returns {WasmMatrix}
     */
    getR() {
        const ret = wasm.wasmqr_getR(this.__wbg_ptr);
        return WasmMatrix.__wrap(ret);
    }
    /**
     * Compute QR decomposition of matrix A. A must have rows >= cols.
     * @param {WasmMatrix} a
     */
    constructor(a) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(a, WasmMatrix);
            wasm.wasmqr_new(retptr, a.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            this.__wbg_ptr = r0 >>> 0;
            WasmQrFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Solve min ||Ax - b|| for least squares. Returns x.
     * @param {WasmVector} b
     * @returns {WasmVector}
     */
    solve(b) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(b, WasmVector);
            wasm.wasmqr_solve(retptr, this.__wbg_ptr, b.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmVector.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmQr.prototype[Symbol.dispose] = WasmQr.prototype.free;

/**
 * Result of root-finding: x, fx, iterations, converged.
 */
export class WasmRootResult {
    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(WasmRootResult.prototype);
        obj.__wbg_ptr = ptr;
        WasmRootResultFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmRootResultFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmrootresult_free(ptr, 0);
    }
    /**
     * @returns {boolean}
     */
    getConverged() {
        const ret = wasm.wasmrootresult_getConverged(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * @returns {number}
     */
    getFx() {
        const ret = wasm.wasmrootresult_getFx(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {number}
     */
    getIterations() {
        const ret = wasm.wasmrootresult_getIterations(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    getX() {
        const ret = wasm.wasmastarresult_getDist(this.__wbg_ptr);
        return ret;
    }
}
if (Symbol.dispose) WasmRootResult.prototype[Symbol.dispose] = WasmRootResult.prototype.free;

/**
 * Result of simplex LP solve: solution vector, objective value, and status string.
 */
export class WasmSimplexResult {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmSimplexResultFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmsimplexresult_free(ptr, 0);
    }
    /**
     * Optimal objective value (c'x).
     * @returns {number}
     */
    getObjective() {
        const ret = wasm.wasmastarresult_getDist(this.__wbg_ptr);
        return ret;
    }
    /**
     * Status string: "optimal", "unbounded", or "infeasible".
     * @returns {string}
     */
    getStatus() {
        let deferred1_0;
        let deferred1_1;
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmsimplexresult_getStatus(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            deferred1_0 = r0;
            deferred1_1 = r1;
            return getStringFromWasm0(r0, r1);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
            wasm.__wbindgen_export4(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Solution vector x (length n).
     * @returns {WasmVector}
     */
    getX() {
        const ret = wasm.wasmsimplexresult_getX(this.__wbg_ptr);
        return WasmVector.__wrap(ret);
    }
    /**
     * Solve LP in standard form: minimize c'x subject to Ax = b, x >= 0.
     * Takes objective coefficients `c`, constraint matrix `A`, and RHS `b`.
     * Returns solution vector, objective value, and status ("optimal", "unbounded", "infeasible", or error message).
     * @param {WasmVector} c
     * @param {WasmMatrix} a
     * @param {WasmVector} b
     */
    constructor(c, a, b) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(c, WasmVector);
            _assertClass(a, WasmMatrix);
            _assertClass(b, WasmVector);
            wasm.wasmsimplexresult_new(retptr, c.__wbg_ptr, a.__wbg_ptr, b.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            this.__wbg_ptr = r0 >>> 0;
            WasmSimplexResultFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmSimplexResult.prototype[Symbol.dispose] = WasmSimplexResult.prototype.free;

/**
 * Result of economical SVD: U (m×k), V (n×k), sigma (length k) with k = min(m, n).
 */
export class WasmSvd {
    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(WasmSvd.prototype);
        obj.__wbg_ptr = ptr;
        WasmSvdFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmSvdFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmsvd_free(ptr, 0);
    }
    /**
     * Singular values (vector).
     * @returns {WasmVector}
     */
    getSigma() {
        const ret = wasm.wasmsvd_getSigma(this.__wbg_ptr);
        return WasmVector.__wrap(ret);
    }
    /**
     * Left singular vectors U (matrix).
     * @returns {WasmMatrix}
     */
    getU() {
        const ret = wasm.wasmsvd_getU(this.__wbg_ptr);
        return WasmMatrix.__wrap(ret);
    }
    /**
     * Right singular vectors V (matrix).
     * @returns {WasmMatrix}
     */
    getV() {
        const ret = wasm.wasmsvd_getV(this.__wbg_ptr);
        return WasmMatrix.__wrap(ret);
    }
}
if (Symbol.dispose) WasmSvd.prototype[Symbol.dispose] = WasmSvd.prototype.free;

/**
 * Linear SVM (binary classification). Train with X (rows = samples, cols = features) and labels ±1.
 */
export class WasmSvm {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmSvmFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmsvm_free(ptr, 0);
    }
    /**
     * Train linear SVM. Labels must be ±1 (or positive → 1, else -1). Uses default options.
     * @param {WasmMatrix} x
     * @param {Float64Array} labels
     * @returns {WasmSvmResult}
     */
    static train(x, labels) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(x, WasmMatrix);
            const ptr0 = passArrayF64ToWasm0(labels, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmsvm_train(retptr, x.__wbg_ptr, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmSvmResult.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmSvm.prototype[Symbol.dispose] = WasmSvm.prototype.free;

/**
 * RBF-kernel SVM (binary classification). Train with X, labels ±1, and gamma.
 */
export class WasmSvmRbf {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmSvmRbfFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmsvmrbf_free(ptr, 0);
    }
    /**
     * Train RBF SVM. Labels ±1. Gamma controls kernel width (e.g. 0.5).
     * @param {WasmMatrix} x
     * @param {Float64Array} labels
     * @param {number} gamma
     * @returns {WasmSvmRbfResult}
     */
    static train(x, labels, gamma) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(x, WasmMatrix);
            const ptr0 = passArrayF64ToWasm0(labels, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmsvmrbf_train(retptr, x.__wbg_ptr, ptr0, len0, gamma);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmSvmRbfResult.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmSvmRbf.prototype[Symbol.dispose] = WasmSvmRbf.prototype.free;

/**
 * Trained RBF-kernel SVM: support vectors, dual coefficients, bias, γ. Prediction via sign(Σ αᵢyᵢ K(svᵢ,x) + b).
 */
export class WasmSvmRbfResult {
    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(WasmSvmRbfResult.prototype);
        obj.__wbg_ptr = ptr;
        WasmSvmRbfResultFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmSvmRbfResultFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmsvmrbfresult_free(ptr, 0);
    }
    /**
     * Bias term.
     * @returns {number}
     */
    getBias() {
        const ret = wasm.wasmsvmrbfresult_getBias(this.__wbg_ptr);
        return ret;
    }
    /**
     * RBF kernel parameter γ.
     * @returns {number}
     */
    getGamma() {
        const ret = wasm.wasmsvmrbfresult_getGamma(this.__wbg_ptr);
        return ret;
    }
    /**
     * Support vectors matrix (n_sv × n_features).
     * @returns {WasmMatrix}
     */
    getSupportVectors() {
        const ret = wasm.wasmsvmrbfresult_getSupportVectors(this.__wbg_ptr);
        return WasmMatrix.__wrap(ret);
    }
    /**
     * Predict label for one sample: +1 or -1.
     * @param {Float64Array} sample
     * @returns {number}
     */
    predict(sample) {
        const ptr0 = passArrayF64ToWasm0(sample, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.wasmsvmrbfresult_predict(this.__wbg_ptr, ptr0, len0);
        return ret;
    }
    /**
     * Predict labels for all rows of X. Returns array of +1 or -1.
     * @param {WasmMatrix} x
     * @returns {Float64Array}
     */
    predictAll(x) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(x, WasmMatrix);
            wasm.wasmsvmrbfresult_predictAll(retptr, this.__wbg_ptr, x.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmSvmRbfResult.prototype[Symbol.dispose] = WasmSvmRbfResult.prototype.free;

/**
 * Trained linear SVM: weight vector and bias for prediction sign(w·x + b).
 */
export class WasmSvmResult {
    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(WasmSvmResult.prototype);
        obj.__wbg_ptr = ptr;
        WasmSvmResultFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmSvmResultFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmsvmresult_free(ptr, 0);
    }
    /**
     * Bias term.
     * @returns {number}
     */
    getBias() {
        const ret = wasm.wasmastarresult_getDist(this.__wbg_ptr);
        return ret;
    }
    /**
     * Weight vector (one per feature).
     * @returns {WasmVector}
     */
    getWeights() {
        const ret = wasm.wasmsvmresult_getWeights(this.__wbg_ptr);
        return WasmVector.__wrap(ret);
    }
    /**
     * Predict label for one sample: +1 or -1. `sample` is a row of features (length = n_features).
     * @param {Float64Array} sample
     * @returns {number}
     */
    predict(sample) {
        const ptr0 = passArrayF64ToWasm0(sample, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.wasmsvmresult_predict(this.__wbg_ptr, ptr0, len0);
        return ret;
    }
    /**
     * Predict labels for all rows of X. Returns array of +1 or -1.
     * @param {WasmMatrix} x
     * @returns {Float64Array}
     */
    predictAll(x) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(x, WasmMatrix);
            wasm.wasmsvmresult_predictAll(retptr, this.__wbg_ptr, x.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmSvmResult.prototype[Symbol.dispose] = WasmSvmResult.prototype.free;

/**
 * A vector accessible from JavaScript.
 */
export class WasmVector {
    static __wrap(ptr) {
        ptr = ptr >>> 0;
        const obj = Object.create(WasmVector.prototype);
        obj.__wbg_ptr = ptr;
        WasmVectorFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmVectorFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmvector_free(ptr, 0);
    }
    /**
     * Vector addition.
     * @param {WasmVector} other
     * @returns {WasmVector}
     */
    add(other) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(other, WasmVector);
            wasm.wasmvector_add(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmVector.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Dot product with another vector.
     * @param {WasmVector} other
     * @returns {number}
     */
    dot(other) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(other, WasmVector);
            wasm.wasmvector_dot(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeObject(r2);
            }
            return r0;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Euclidean distance to another vector.
     * @param {WasmVector} other
     * @returns {number}
     */
    euclideanDistance(other) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(other, WasmVector);
            wasm.wasmvector_euclideanDistance(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeObject(r2);
            }
            return r0;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Create a vector from a Float64Array.
     * @param {Float64Array} data
     * @returns {WasmVector}
     */
    static fromArray(data) {
        const ptr0 = passArrayF64ToWasm0(data, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.wasmvector_fromArray(ptr0, len0);
        return WasmVector.__wrap(ret);
    }
    /**
     * Get element at index.
     * @param {number} i
     * @returns {number}
     */
    get(i) {
        const ret = wasm.wasmvector_get(this.__wbg_ptr, i);
        return ret;
    }
    /**
     * Check if empty.
     * @returns {boolean}
     */
    isEmpty() {
        const ret = wasm.wasmvector_isEmpty(this.__wbg_ptr);
        return ret !== 0;
    }
    /**
     * Get the length.
     * @returns {number}
     */
    get len() {
        const ret = wasm.wasmmatrix32_rows(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Linear interpolation with another vector: (1 - t) * self + t * other.
     * @param {WasmVector} other
     * @param {number} t
     * @returns {WasmVector}
     */
    lerp(other, t) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(other, WasmVector);
            wasm.wasmvector_lerp(retptr, this.__wbg_ptr, other.__wbg_ptr, t);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmVector.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Create a new zero vector with given length.
     * @param {number} len
     */
    constructor(len) {
        const ret = wasm.wasmvector_new(len);
        this.__wbg_ptr = ret >>> 0;
        WasmVectorFinalization.register(this, this.__wbg_ptr, this);
        return this;
    }
    /**
     * Euclidean norm.
     * @returns {number}
     */
    norm() {
        const ret = wasm.wasmvector_norm(this.__wbg_ptr);
        return ret;
    }
    /**
     * Scalar multiplication.
     * @param {number} scalar
     * @returns {WasmVector}
     */
    scale(scalar) {
        const ret = wasm.wasmvector_scale(this.__wbg_ptr, scalar);
        return WasmVector.__wrap(ret);
    }
    /**
     * Set element at index.
     * @param {number} i
     * @param {number} value
     */
    set(i, value) {
        wasm.wasmvector_set(this.__wbg_ptr, i, value);
    }
    /**
     * Vector subtraction.
     * @param {WasmVector} other
     * @returns {WasmVector}
     */
    sub(other) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            _assertClass(other, WasmVector);
            wasm.wasmvector_sub(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeObject(r1);
            }
            return WasmVector.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Return data as Float64Array.
     * @returns {Float64Array}
     */
    toArray() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
            wasm.wasmvector_toArray(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmVector.prototype[Symbol.dispose] = WasmVector.prototype.free;

/**
 * Element-wise add of two f32 buffers (vectors or flat matrices) on the GPU (async).
 * Returns a Promise that resolves to Float32Array or null if GPU is not initialized or lengths differ.
 * @param {Float32Array} a
 * @param {Float32Array} b
 * @returns {Promise<any>}
 */
export function addF32GpuAsync(a, b) {
    const ptr0 = passArrayF32ToWasm0(a, wasm.__wbindgen_export);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passArrayF32ToWasm0(b, wasm.__wbindgen_export);
    const len1 = WASM_VECTOR_LEN;
    const ret = wasm.addF32GpuAsync(ptr0, len0, ptr1, len1);
    return takeObject(ret);
}

/**
 * Apply window to signal. Returns windowed signal (signal[i] * window[i]).
 * @param {Float64Array} signal
 * @param {Float64Array} window
 * @returns {Float64Array}
 */
export function applyWindow(signal, window) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        const ptr1 = passArrayF64ToWasm0(window, wasm.__wbindgen_export);
        const len1 = WASM_VECTOR_LEN;
        wasm.applyWindow(retptr, ptr0, len0, ptr1, len1);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeObject(r2);
        }
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Bisection: f(a)*f(b) < 0. Returns RootResult; converged=false if invalid bracket.
 * @param {Function} f
 * @param {number} a
 * @param {number} b
 * @param {number} tol
 * @returns {WasmRootResult}
 */
export function bisectionRoot(f, a, b, tol) {
    try {
        const ret = wasm.bisectionRoot(addBorrowedObject(f), a, b, tol);
        return WasmRootResult.__wrap(ret);
    } finally {
        heap[stack_pointer++] = undefined;
    }
}

/**
 * Bisection with iteration tracking. Uses internal loop.
 * @param {Function} f
 * @param {number} a
 * @param {number} b
 * @param {number} tol
 * @param {number} max_iter
 * @returns {WasmRootResult}
 */
export function bisectionRootResult(f, a, b, tol, max_iter) {
    try {
        const ret = wasm.bisectionRootResult(addBorrowedObject(f), a, b, tol, max_iter);
        return WasmRootResult.__wrap(ret);
    } finally {
        heap[stack_pointer++] = undefined;
    }
}

/**
 * Blackman window.
 * @param {number} len
 * @returns {Float64Array}
 */
export function blackman(len) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        wasm.blackman(retptr, len);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 8, 8);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Brent's method. f(a)*f(b) < 0.
 * @param {Function} f
 * @param {number} a
 * @param {number} b
 * @param {number} tol
 * @param {number} max_iter
 * @returns {WasmRootResult}
 */
export function brentRoot(f, a, b, tol, max_iter) {
    try {
        const ret = wasm.brentRoot(addBorrowedObject(f), a, b, tol, max_iter);
        return WasmRootResult.__wrap(ret);
    } finally {
        heap[stack_pointer++] = undefined;
    }
}

/**
 * 1D convolution (full).
 * @param {Float64Array} signal
 * @param {Float64Array} kernel
 * @returns {Float64Array}
 */
export function conv1d(signal, kernel) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        const ptr1 = passArrayF64ToWasm0(kernel, wasm.__wbindgen_export);
        const len1 = WASM_VECTOR_LEN;
        wasm.conv1d(retptr, ptr0, len0, ptr1, len1);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * 1D convolution same-length.
 * @param {Float64Array} signal
 * @param {Float64Array} kernel
 * @returns {Float64Array}
 */
export function conv1dSame(signal, kernel) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        const ptr1 = passArrayF64ToWasm0(kernel, wasm.__wbindgen_export);
        const len1 = WASM_VECTOR_LEN;
        wasm.conv1dSame(retptr, ptr0, len0, ptr1, len1);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * DCT-II forward.
 * @param {Float64Array} signal
 * @returns {Float64Array}
 */
export function dct2Forward(signal) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dct2Forward(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeObject(r2);
        }
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * DCT-III inverse.
 * @param {Float64Array} coeffs
 * @returns {Float64Array}
 */
export function dct2Inverse(coeffs) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF64ToWasm0(coeffs, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dct2Inverse(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeObject(r2);
        }
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Central difference derivative at x with step h.
 * @param {Function} f
 * @param {number} x
 * @param {number} h
 * @returns {number}
 */
export function diffCentral(f, x, h) {
    try {
        const ret = wasm.diffCentral(addBorrowedObject(f), x, h);
        return ret;
    } finally {
        heap[stack_pointer++] = undefined;
    }
}

/**
 * Dot product of two f32 vectors (uses GPU when available and above threshold).
 * @param {Float32Array} a
 * @param {Float32Array} b
 * @returns {number}
 */
export function dotF32(a, b) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF32ToWasm0(a, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        const ptr1 = passArrayF32ToWasm0(b, wasm.__wbindgen_export);
        const len1 = WASM_VECTOR_LEN;
        wasm.dotF32(retptr, ptr0, len0, ptr1, len1);
        var r0 = getDataViewMemory0().getFloat32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        if (r2) {
            throw takeObject(r1);
        }
        return r0;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Dot product of two f32 vectors on the GPU (async). Returns a Promise that resolves to
 * the scalar result or null if GPU is not initialized or the operation fails.
 * @param {Float32Array} a
 * @param {Float32Array} b
 * @returns {Promise<any>}
 */
export function dotF32GpuAsync(a, b) {
    const ptr0 = passArrayF32ToWasm0(a, wasm.__wbindgen_export);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passArrayF32ToWasm0(b, wasm.__wbindgen_export);
    const len1 = WASM_VECTOR_LEN;
    const ret = wasm.dotF32GpuAsync(ptr0, len0, ptr1, len1);
    return takeObject(ret);
}

/**
 * Daubechies-4 (db4) forward wavelet transform.
 * @param {Float64Array} signal
 * @returns {Float64Array}
 */
export function dwtDb4Forward(signal) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dwtDb4Forward(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Daubechies-4 (db4) inverse wavelet transform.
 * @param {Float64Array} coeffs
 * @returns {Float64Array}
 */
export function dwtDb4Inverse(coeffs) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF64ToWasm0(coeffs, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dwtDb4Inverse(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Haar DWT forward (even length).
 * @param {Float64Array} signal
 * @returns {Float64Array}
 */
export function dwtHaarForward(signal) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dwtHaarForward(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Haar DWT inverse.
 * @param {Float64Array} coeffs
 * @returns {Float64Array}
 */
export function dwtHaarInverse(coeffs) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF64ToWasm0(coeffs, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dwtHaarInverse(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Multi-level Haar DWT forward.
 * @param {Float64Array} signal
 * @param {number} levels
 * @returns {Float64Array}
 */
export function dwtHaarMultilevelForward(signal, levels) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dwtHaarMultilevelForward(retptr, ptr0, len0, levels);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Multi-level Haar DWT inverse.
 * @param {Float64Array} coeffs
 * @param {number} levels
 * @returns {Float64Array}
 */
export function dwtHaarMultilevelInverse(coeffs, levels) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF64ToWasm0(coeffs, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dwtHaarMultilevelInverse(retptr, ptr0, len0, levels);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Estimates π by Monte Carlo. With `simd` feature, uses vectorized path.
 * @param {bigint} seed
 * @param {bigint} n_samples
 * @returns {number}
 */
export function estimatePi(seed, n_samples) {
    const ret = wasm.estimatePi(seed, n_samples);
    return ret;
}

/**
 * Euler ODE integration. dydt: (t, y) => dy/dt. y0 as Float64Array.
 * @param {Function} dydt
 * @param {Float64Array} y0
 * @param {number} t0
 * @param {number} dt
 * @param {number} n
 * @returns {WasmOdeResult}
 */
export function eulerOde(dydt, y0, t0, dt, n) {
    try {
        const ret = wasm.eulerOde(addBorrowedObject(dydt), addBorrowedObject(y0), t0, dt, n);
        return WasmOdeResult.__wrap(ret);
    } finally {
        heap[stack_pointer++] = undefined;
        heap[stack_pointer++] = undefined;
    }
}

/**
 * FBM with Perlin base noise. Typical values: lacunarity 2.0, persistence 0.5.
 * @param {number} x
 * @param {number} y
 * @param {number} octaves
 * @param {number} lacunarity
 * @param {number} persistence
 * @returns {number}
 */
export function fbm2dPerlin(x, y, octaves, lacunarity, persistence) {
    const ret = wasm.fbm2dPerlin(x, y, octaves, lacunarity, persistence);
    return ret;
}

/**
 * Forward real FFT. Input length must be power of 2.
 * Returns spectrum as [re0, im0, re1, im1, ...] (interleaved).
 * @param {Float64Array} signal
 * @returns {Float64Array}
 */
export function fftForwardReal(signal) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.fftForwardReal(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeObject(r2);
        }
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Inverse FFT. Input as interleaved [re0, im0, re1, im1, ...]. Returns real part.
 * @param {Float64Array} spectrum
 * @returns {Float64Array}
 */
export function fftInverse(spectrum) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF64ToWasm0(spectrum, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.fftInverse(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeObject(r2);
        }
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Gauss-Legendre quadrature.
 * @param {Function} f
 * @param {number} a
 * @param {number} b
 * @param {number} n
 * @returns {number}
 */
export function gaussLegendreQuad(f, a, b, n) {
    try {
        const ret = wasm.gaussLegendreQuad(addBorrowedObject(f), a, b, n);
        return ret;
    } finally {
        heap[stack_pointer++] = undefined;
    }
}

/**
 * Returns whether the GPU backend is initialized and available for f32 ops.
 * @returns {boolean}
 */
export function gpuAvailable() {
    const ret = wasm.gpuAvailable();
    return ret !== 0;
}

/**
 * Returns the last GPU init failure message, if any. Call after initGpuAsync() resolves to false for a clearer error.
 * @returns {string | undefined}
 */
export function gpuLastError() {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        wasm.gpuLastError(retptr);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        let v1;
        if (r0 !== 0) {
            v1 = getStringFromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 1, 1);
        }
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Returns whether f32 matmul actually uses the GPU. When true, async matmul is available.
 * @returns {boolean}
 */
export function gpuMatmulAvailable() {
    const ret = wasm.gpuAvailable();
    return ret !== 0;
}

/**
 * Hamming window.
 * @param {number} len
 * @returns {Float64Array}
 */
export function hamming(len) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        wasm.hamming(retptr, len);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 8, 8);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Hann window.
 * @param {number} len
 * @returns {Float64Array}
 */
export function hann(len) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        wasm.hann(retptr, len);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 8, 8);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Elevation-style colormap: blue (h=0) → green (h=0.5) → yellow/red (h=1).
 * `h` is clamped to [0, 1]. Returns [r, g, b] in 0..255.
 * @param {number} h
 * @returns {Uint8Array}
 */
export function heightToRgb(h) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        wasm.heightToRgb(retptr, h);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayU8FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 1, 1);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Run ICP until convergence. Source and target are 3×N (points as columns).
 * Returns the final 4×4 transform (column-major, 16 elements), final error, and iteration count.
 * @param {WasmMatrix} source
 * @param {WasmMatrix} target
 * @param {number} epsilon
 * @param {number} max_iter
 * @returns {any}
 */
export function icpRun(source, target, epsilon, max_iter) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        _assertClass(source, WasmMatrix);
        _assertClass(target, WasmMatrix);
        wasm.icpRun(retptr, source.__wbg_ptr, target.__wbg_ptr, epsilon, max_iter);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        if (r2) {
            throw takeObject(r1);
        }
        return takeObject(r0);
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * One ICP step: current transform applied to source, nearest-neighbor, best-fit rigid.
 * Returns the delta 4×4 (column-major, 16 elements) to apply as T = delta * T, and current error.
 * @param {WasmMatrix} source
 * @param {WasmMatrix} target
 * @param {Float64Array} transform_array
 * @returns {any}
 */
export function icpStep(source, target, transform_array) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        _assertClass(source, WasmMatrix);
        _assertClass(target, WasmMatrix);
        const ptr0 = passArrayF64ToWasm0(transform_array, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.icpStep(retptr, source.__wbg_ptr, target.__wbg_ptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        if (r2) {
            throw takeObject(r1);
        }
        return takeObject(r0);
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Initializes the GPU backend asynchronously (WebGPU). Resolve with `true` if initialization
 * succeeded, `false` otherwise. Call this before relying on GPU-accelerated matmul in the demo.
 * @returns {Promise<any>}
 */
export function initGpuAsync() {
    const ret = wasm.initGpuAsync();
    return takeObject(ret);
}

/**
 * Integrates ∫ₐᵇ x² dx by Monte Carlo (uniform sampling). For demo use; ∫₀¹ x² dx = 1/3.
 * @param {number} a
 * @param {number} b
 * @param {bigint} n_samples
 * @param {bigint} seed
 * @returns {number}
 */
export function integrateXSquared(a, b, n_samples, seed) {
    const ret = wasm.integrateXSquared(a, b, n_samples, seed);
    return ret;
}

/**
 * Run L-BFGS-B to minimize a cost function over a box.
 *
 * `x0`: initial point (length must match lower/upper).
 * `cost_fn`: JS function `(position: Float64Array) => number`.
 * `gradient_fn`: JS function `(position: Float64Array) => Float64Array` (returns gradient at position).
 * Optional `max_iters` (default 1000), `tol` (default 1e-8), `m` (L-BFGS history size, default 10).
 * @param {Float64Array} x0
 * @param {Float64Array} lower
 * @param {Float64Array} upper
 * @param {Function} cost_fn
 * @param {Function} gradient_fn
 * @param {number | null} [max_iters]
 * @param {number | null} [tol]
 * @param {number | null} [m]
 * @returns {WasmLbfgsbResult}
 */
export function lbfgsbMinimize(x0, lower, upper, cost_fn, gradient_fn, max_iters, tol, m) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF64ToWasm0(x0, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        const ptr1 = passArrayF64ToWasm0(lower, wasm.__wbindgen_export);
        const len1 = WASM_VECTOR_LEN;
        const ptr2 = passArrayF64ToWasm0(upper, wasm.__wbindgen_export);
        const len2 = WASM_VECTOR_LEN;
        wasm.lbfgsbMinimize(retptr, ptr0, len0, ptr1, len1, ptr2, len2, addBorrowedObject(cost_fn), addBorrowedObject(gradient_fn), isLikeNone(max_iters) ? 0x100000001 : (max_iters) >>> 0, !isLikeNone(tol), isLikeNone(tol) ? 0 : tol, isLikeNone(m) ? 0x100000001 : (m) >>> 0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        if (r2) {
            throw takeObject(r1);
        }
        return WasmLbfgsbResult.__wrap(r0);
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
        heap[stack_pointer++] = undefined;
        heap[stack_pointer++] = undefined;
    }
}

/**
 * Backtracking line search: find step length α so that Armijo holds.
 *
 * `x` and `d` are the current point and search direction. `f` is the cost at `x`,
 * `g_dot_d` is the gradient at `x` dotted with `d`. `cost_fn` is a JS function
 * `(point: Float64Array) => number` that evaluates the cost at a point.
 * @param {Float64Array} x
 * @param {Float64Array} d
 * @param {number} f
 * @param {number} g_dot_d
 * @param {Function} cost_fn
 * @returns {number}
 */
export function lineSearchBacktracking(x, d, f, g_dot_d, cost_fn) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF64ToWasm0(x, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        const ptr1 = passArrayF64ToWasm0(d, wasm.__wbindgen_export);
        const len1 = WASM_VECTOR_LEN;
        wasm.lineSearchBacktracking(retptr, ptr0, len0, ptr1, len1, f, g_dot_d, addBorrowedObject(cost_fn));
        var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeObject(r2);
        }
        return r0;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
        heap[stack_pointer++] = undefined;
    }
}

/**
 * Levenberg-Marquardt for nonlinear least squares.
 * residual: (x: Float64Array) => Float64Array (length m)
 * jacobian: (x: Float64Array) => Float64Array (length m*n, column-major, m rows × n cols)
 * @param {Float64Array} x0
 * @param {number} m
 * @param {number} n
 * @param {Function} residual_fn
 * @param {Function} jacobian_fn
 * @param {number | null} [max_iters]
 * @param {number | null} [tol]
 * @returns {WasmLmResult}
 */
export function lmMinimize(x0, m, n, residual_fn, jacobian_fn, max_iters, tol) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF64ToWasm0(x0, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.lmMinimize(retptr, ptr0, len0, m, n, addBorrowedObject(residual_fn), addBorrowedObject(jacobian_fn), isLikeNone(max_iters) ? 0x100000001 : (max_iters) >>> 0, !isLikeNone(tol), isLikeNone(tol) ? 0 : tol);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        if (r2) {
            throw takeObject(r1);
        }
        return WasmLmResult.__wrap(r0);
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
        heap[stack_pointer++] = undefined;
        heap[stack_pointer++] = undefined;
    }
}

/**
 * Determinant of 3×3 row-major matrix (9 elements).
 * @param {number} m00
 * @param {number} m01
 * @param {number} m02
 * @param {number} m10
 * @param {number} m11
 * @param {number} m12
 * @param {number} m20
 * @param {number} m21
 * @param {number} m22
 * @returns {number}
 */
export function mat3Det(m00, m01, m02, m10, m11, m12, m20, m21, m22) {
    const ret = wasm.mat3Det(m00, m01, m02, m10, m11, m12, m20, m21, m22);
    return ret;
}

/**
 * Inverse of 3×3 row-major matrix. Returns null if singular, else array of 9 elements.
 * @param {number} m00
 * @param {number} m01
 * @param {number} m02
 * @param {number} m10
 * @param {number} m11
 * @param {number} m12
 * @param {number} m20
 * @param {number} m21
 * @param {number} m22
 * @returns {Float32Array | undefined}
 */
export function mat3Inverse(m00, m01, m02, m10, m11, m12, m20, m21, m22) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        wasm.mat3Inverse(retptr, m00, m01, m02, m10, m11, m12, m20, m21, m22);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        let v1;
        if (r0 !== 0) {
            v1 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export4(r0, r1 * 4, 4);
        }
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Multiply two 3×3 row-major matrices. Returns array of 9 elements.
 * @param {number} a00
 * @param {number} a01
 * @param {number} a02
 * @param {number} a10
 * @param {number} a11
 * @param {number} a12
 * @param {number} a20
 * @param {number} a21
 * @param {number} a22
 * @param {number} b00
 * @param {number} b01
 * @param {number} b02
 * @param {number} b10
 * @param {number} b11
 * @param {number} b12
 * @param {number} b20
 * @param {number} b21
 * @param {number} b22
 * @returns {Float32Array}
 */
export function mat3Mul(a00, a01, a02, a10, a11, a12, a20, a21, a22, b00, b01, b02, b10, b11, b12, b20, b21, b22) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        wasm.mat3Mul(retptr, a00, a01, a02, a10, a11, a12, a20, a21, a22, b00, b01, b02, b10, b11, b12, b20, b21, b22);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF32FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 4, 4);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Multiply 3×3 row-major matrix by 3-vector. Returns [x, y, z].
 * @param {number} m00
 * @param {number} m01
 * @param {number} m02
 * @param {number} m10
 * @param {number} m11
 * @param {number} m12
 * @param {number} m20
 * @param {number} m21
 * @param {number} m22
 * @param {number} vx
 * @param {number} vy
 * @param {number} vz
 * @returns {Float32Array}
 */
export function mat3MulVec(m00, m01, m02, m10, m11, m12, m20, m21, m22, vx, vy, vz) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        wasm.mat3MulVec(retptr, m00, m01, m02, m10, m11, m12, m20, m21, m22, vx, vy, vz);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF32FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 4, 4);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Multiplies two f32 matrices on the GPU (async readback). Returns a Promise that resolves to
 * the result matrix or null if GPU is not initialized or the operation fails. Call initGpuAsync()
 * first. On the browser this uses WebGPU; on native uses the same GPU backend.
 * @param {WasmMatrix32} a
 * @param {WasmMatrix32} b
 * @returns {Promise<any>}
 */
export function matmulF32GpuAsync(a, b) {
    _assertClass(a, WasmMatrix32);
    _assertClass(b, WasmMatrix32);
    const ret = wasm.matmulF32GpuAsync(a.__wbg_ptr, b.__wbg_ptr);
    return takeObject(ret);
}

/**
 * Matrix-vector product A×v on the GPU (async). Returns a Promise that resolves to
 * the result vector as Float32Array or null if GPU is not initialized or the operation fails.
 * @param {WasmMatrix32} a
 * @param {Float32Array} v
 * @returns {Promise<any>}
 */
export function matvecF32GpuAsync(a, v) {
    _assertClass(a, WasmMatrix32);
    const ptr0 = passArrayF32ToWasm0(v, wasm.__wbindgen_export);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.matvecF32GpuAsync(a.__wbg_ptr, ptr0, len0);
    return takeObject(ret);
}

/**
 * Newton's method. f: x => f(x), df: x => f'(x).
 * @param {Function} f
 * @param {Function} df
 * @param {number} x0
 * @param {number} tol
 * @param {number} max_iter
 * @returns {WasmRootResult}
 */
export function newtonRoot(f, df, x0, tol, max_iter) {
    try {
        const ret = wasm.newtonRoot(addBorrowedObject(f), addBorrowedObject(df), x0, tol, max_iter);
        return WasmRootResult.__wrap(ret);
    } finally {
        heap[stack_pointer++] = undefined;
        heap[stack_pointer++] = undefined;
    }
}

/**
 * Euclidean norm of an f32 vector on the GPU (async). Returns a Promise that resolves to
 * the scalar result or null if GPU is not initialized or the operation fails.
 * @param {Float32Array} v
 * @returns {Promise<any>}
 */
export function normF32GpuAsync(v) {
    const ptr0 = passArrayF32ToWasm0(v, wasm.__wbindgen_export);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.normF32GpuAsync(ptr0, len0);
    return takeObject(ret);
}

/**
 * 2D Perlin noise at (x, y). Output is approximately in [-1, 1].
 * @param {number} x
 * @param {number} y
 * @returns {number}
 */
export function perlin2d(x, y) {
    const ret = wasm.perlin2d(x, y);
    return ret;
}

/**
 * Run PSO to minimize a cost function over a box.
 *
 * `cost_fn` is a JS function `(position: Float64Array) => number`.
 * `lower` and `upper` define the search bounds per dimension.
 * Optional `seed` (number or undefined in JS): when provided, used for the RNG for reproducible or fresh runs; when omitted, the seed is derived from the bounds.
 * @param {Float64Array} lower
 * @param {Float64Array} upper
 * @param {number} num_particles
 * @param {number} max_iters
 * @param {Function} cost_fn
 * @param {number | null} [seed]
 * @returns {WasmPsoResult}
 */
export function psoMinimize(lower, upper, num_particles, max_iters, cost_fn, seed) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF64ToWasm0(lower, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        const ptr1 = passArrayF64ToWasm0(upper, wasm.__wbindgen_export);
        const len1 = WASM_VECTOR_LEN;
        wasm.psoMinimize(retptr, ptr0, len0, ptr1, len1, num_particles, max_iters, addBorrowedObject(cost_fn), isLikeNone(seed) ? 0x100000001 : (seed) >>> 0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        if (r2) {
            throw takeObject(r1);
        }
        return WasmPsoResult.__wrap(r0);
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
        heap[stack_pointer++] = undefined;
    }
}

/**
 * Run PSO and return per-iteration global best (for trajectory viz).
 *
 * Same as `psoMinimize` but also returns `getHistoryPositions()` and `getHistoryCosts()`.
 * Optional `seed` (number or undefined in JS): when provided, used for the RNG; when omitted, the seed is derived from the bounds.
 * @param {Float64Array} lower
 * @param {Float64Array} upper
 * @param {number} num_particles
 * @param {number} max_iters
 * @param {Function} cost_fn
 * @param {number | null} [seed]
 * @returns {WasmPsoResultWithHistory}
 */
export function psoMinimizeWithHistory(lower, upper, num_particles, max_iters, cost_fn, seed) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        const ptr0 = passArrayF64ToWasm0(lower, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        const ptr1 = passArrayF64ToWasm0(upper, wasm.__wbindgen_export);
        const len1 = WASM_VECTOR_LEN;
        wasm.psoMinimizeWithHistory(retptr, ptr0, len0, ptr1, len1, num_particles, max_iters, addBorrowedObject(cost_fn), isLikeNone(seed) ? 0x100000001 : (seed) >>> 0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        if (r2) {
            throw takeObject(r1);
        }
        return WasmPsoResultWithHistory.__wrap(r0);
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
        heap[stack_pointer++] = undefined;
    }
}

/**
 * Rotate vector (vx, vy, vz) by unit quaternion (qw, qx, qy, qz). Returns [x, y, z].
 * @param {number} qw
 * @param {number} qx
 * @param {number} qy
 * @param {number} qz
 * @param {number} vx
 * @param {number} vy
 * @param {number} vz
 * @returns {Float32Array}
 */
export function quatRotateVec(qw, qx, qy, qz, vx, vy, vz) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        wasm.quatRotateVec(retptr, qw, qx, qy, qz, vx, vy, vz);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF32FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 4, 4);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Unit quaternion to 3×3 row-major rotation matrix. Returns 9 elements.
 * @param {number} qw
 * @param {number} qx
 * @param {number} qy
 * @param {number} qz
 * @returns {Float32Array}
 */
export function quatToMat3(qw, qx, qy, qz) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        wasm.quatToMat3(retptr, qw, qx, qy, qz);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF32FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 4, 4);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * RK4 ODE integration.
 * @param {Function} dydt
 * @param {Float64Array} y0
 * @param {number} t0
 * @param {number} dt
 * @param {number} n
 * @returns {WasmOdeResult}
 */
export function rk4Ode(dydt, y0, t0, dt, n) {
    try {
        const ret = wasm.rk4Ode(addBorrowedObject(dydt), addBorrowedObject(y0), t0, dt, n);
        return WasmOdeResult.__wrap(ret);
    } finally {
        heap[stack_pointer++] = undefined;
        heap[stack_pointer++] = undefined;
    }
}

/**
 * Scalar multiply (scale) of an f32 buffer on the GPU (async).
 * Returns a Promise that resolves to Float32Array or null if GPU is not initialized.
 * @param {number} alpha
 * @param {Float32Array} a
 * @returns {Promise<any>}
 */
export function scaleF32GpuAsync(alpha, a) {
    const ptr0 = passArrayF32ToWasm0(a, wasm.__wbindgen_export);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.scaleF32GpuAsync(alpha, ptr0, len0);
    return takeObject(ret);
}

/**
 * Secant method. f: x => f(x).
 * @param {Function} f
 * @param {number} x0
 * @param {number} x1
 * @param {number} tol
 * @param {number} max_iter
 * @returns {WasmRootResult}
 */
export function secantRoot(f, x0, x1, tol, max_iter) {
    try {
        const ret = wasm.secantRoot(addBorrowedObject(f), x0, x1, tol, max_iter);
        return WasmRootResult.__wrap(ret);
    } finally {
        heap[stack_pointer++] = undefined;
    }
}

/**
 * Simpson quadrature. n must be even.
 * @param {Function} f
 * @param {number} a
 * @param {number} b
 * @param {number} n
 * @returns {number}
 */
export function simpsonQuad(f, a, b, n) {
    try {
        const ret = wasm.simpsonQuad(addBorrowedObject(f), a, b, n);
        return ret;
    } finally {
        heap[stack_pointer++] = undefined;
    }
}

/**
 * Trapezoidal quadrature. f: x => f(x).
 * @param {Function} f
 * @param {number} a
 * @param {number} b
 * @param {number} n
 * @returns {number}
 */
export function trapezoidalQuad(f, a, b, n) {
    try {
        const ret = wasm.trapezoidalQuad(addBorrowedObject(f), a, b, n);
        return ret;
    } finally {
        heap[stack_pointer++] = undefined;
    }
}

/**
 * Tukey window. Alpha in [0, 1]: 0=rectangular, 1=Hann.
 * @param {number} len
 * @param {number} alpha
 * @returns {Float64Array}
 */
export function tukey(len, alpha) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        wasm.tukey(retptr, len, alpha);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 8, 8);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Cross product a × b. Returns [x, y, z].
 * @param {number} ax
 * @param {number} ay
 * @param {number} az
 * @param {number} bx
 * @param {number} by
 * @param {number} bz
 * @returns {Float32Array}
 */
export function vec3Cross(ax, ay, az, bx, by, bz) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16);
        wasm.vec3Cross(retptr, ax, ay, az, bx, by, bz);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF32FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export4(r0, r1 * 4, 4);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Dot product of two 3-vectors.
 * @param {number} ax
 * @param {number} ay
 * @param {number} az
 * @param {number} bx
 * @param {number} by
 * @param {number} bz
 * @returns {number}
 */
export function vec3Dot(ax, ay, az, bx, by, bz) {
    const ret = wasm.vec3Dot(ax, ay, az, bx, by, bz);
    return ret;
}

/**
 * Wave height at (u, v) in [0, 1]². Returns value in [0, 1].
 * @param {number} u
 * @param {number} v
 * @returns {number}
 */
export function wave2d(u, v) {
    const ret = wasm.wave2d(u, v);
    return ret;
}

/**
 * Wave height with configurable wave numbers (radians per unit).
 * @param {number} u
 * @param {number} v
 * @param {number} k1
 * @param {number} k2
 * @returns {number}
 */
export function wave2dParams(u, v, k1, k2) {
    const ret = wasm.wave2dParams(u, v, k1, k2);
    return ret;
}

function __wbg_get_imports() {
    const import0 = {
        __proto__: null,
        __wbg_Error_8c4e43fe74559d73: function(arg0, arg1) {
            const ret = Error(getStringFromWasm0(arg0, arg1));
            return addHeapObject(ret);
        },
        __wbg_Window_17e9b99e29a86025: function(arg0) {
            const ret = getObject(arg0).Window;
            return addHeapObject(ret);
        },
        __wbg_WorkerGlobalScope_85d7c1fe3f056c73: function(arg0) {
            const ret = getObject(arg0).WorkerGlobalScope;
            return addHeapObject(ret);
        },
        __wbg___wbindgen_debug_string_0bc8482c6e3508ae: function(arg0, arg1) {
            const ret = debugString(getObject(arg1));
            const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            const len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
            getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
        },
        __wbg___wbindgen_is_function_0095a73b8b156f76: function(arg0) {
            const ret = typeof(getObject(arg0)) === 'function';
            return ret;
        },
        __wbg___wbindgen_is_null_ac34f5003991759a: function(arg0) {
            const ret = getObject(arg0) === null;
            return ret;
        },
        __wbg___wbindgen_is_undefined_9e4d92534c42d778: function(arg0) {
            const ret = getObject(arg0) === undefined;
            return ret;
        },
        __wbg___wbindgen_number_get_8ff4255516ccad3e: function(arg0, arg1) {
            const obj = getObject(arg1);
            const ret = typeof(obj) === 'number' ? obj : undefined;
            getDataViewMemory0().setFloat64(arg0 + 8 * 1, isLikeNone(ret) ? 0 : ret, true);
            getDataViewMemory0().setInt32(arg0 + 4 * 0, !isLikeNone(ret), true);
        },
        __wbg___wbindgen_throw_be289d5034ed271b: function(arg0, arg1) {
            throw new Error(getStringFromWasm0(arg0, arg1));
        },
        __wbg__wbg_cb_unref_d9b87ff7982e3b21: function(arg0) {
            getObject(arg0)._wbg_cb_unref();
        },
        __wbg_beginComputePass_208fbf787bba84a6: function(arg0, arg1) {
            const ret = getObject(arg0).beginComputePass(getObject(arg1));
            return addHeapObject(ret);
        },
        __wbg_call_389efe28435a9388: function() { return handleError(function (arg0, arg1) {
            const ret = getObject(arg0).call(getObject(arg1));
            return addHeapObject(ret);
        }, arguments); },
        __wbg_call_4708e0c13bdc8e95: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = getObject(arg0).call(getObject(arg1), getObject(arg2));
            return addHeapObject(ret);
        }, arguments); },
        __wbg_call_812d25f1510c13c8: function() { return handleError(function (arg0, arg1, arg2, arg3) {
            const ret = getObject(arg0).call(getObject(arg1), getObject(arg2), getObject(arg3));
            return addHeapObject(ret);
        }, arguments); },
        __wbg_copyBufferToBuffer_09482d1e1ebf0fc1: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4) {
            getObject(arg0).copyBufferToBuffer(getObject(arg1), arg2, getObject(arg3), arg4);
        }, arguments); },
        __wbg_copyBufferToBuffer_2de9e5f3b06219cd: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
            getObject(arg0).copyBufferToBuffer(getObject(arg1), arg2, getObject(arg3), arg4, arg5);
        }, arguments); },
        __wbg_createBindGroupLayout_d3b19da28bbc896d: function() { return handleError(function (arg0, arg1) {
            const ret = getObject(arg0).createBindGroupLayout(getObject(arg1));
            return addHeapObject(ret);
        }, arguments); },
        __wbg_createBindGroup_d745b7a285587ef1: function(arg0, arg1) {
            const ret = getObject(arg0).createBindGroup(getObject(arg1));
            return addHeapObject(ret);
        },
        __wbg_createBuffer_ca1d2ac98c8ccc75: function() { return handleError(function (arg0, arg1) {
            const ret = getObject(arg0).createBuffer(getObject(arg1));
            return addHeapObject(ret);
        }, arguments); },
        __wbg_createCommandEncoder_c4dfe55ada0f6bbd: function(arg0, arg1) {
            const ret = getObject(arg0).createCommandEncoder(getObject(arg1));
            return addHeapObject(ret);
        },
        __wbg_createComputePipeline_0a3535edbefb5241: function(arg0, arg1) {
            const ret = getObject(arg0).createComputePipeline(getObject(arg1));
            return addHeapObject(ret);
        },
        __wbg_createPipelineLayout_7ba604477c891bff: function(arg0, arg1) {
            const ret = getObject(arg0).createPipelineLayout(getObject(arg1));
            return addHeapObject(ret);
        },
        __wbg_createShaderModule_a01e8eaf1af3292d: function(arg0, arg1) {
            const ret = getObject(arg0).createShaderModule(getObject(arg1));
            return addHeapObject(ret);
        },
        __wbg_dispatchWorkgroups_ee972ed6e8d21c80: function(arg0, arg1, arg2, arg3) {
            getObject(arg0).dispatchWorkgroups(arg1 >>> 0, arg2 >>> 0, arg3 >>> 0);
        },
        __wbg_end_60706514217082df: function(arg0) {
            getObject(arg0).end();
        },
        __wbg_finish_6b1767154cba568f: function(arg0) {
            const ret = getObject(arg0).finish();
            return addHeapObject(ret);
        },
        __wbg_finish_fafac8fded9a7a6c: function(arg0, arg1) {
            const ret = getObject(arg0).finish(getObject(arg1));
            return addHeapObject(ret);
        },
        __wbg_getMappedRange_71548a7a8647cdbc: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = getObject(arg0).getMappedRange(arg1, arg2);
            return addHeapObject(ret);
        }, arguments); },
        __wbg_get_index_6cbb79e5ae6ab21f: function(arg0, arg1) {
            const ret = getObject(arg0)[arg1 >>> 0];
            return ret;
        },
        __wbg_gpu_a7e205c0e261fdab: function(arg0) {
            const ret = getObject(arg0).gpu;
            return addHeapObject(ret);
        },
        __wbg_instanceof_Float64Array_b95f46641bd76e92: function(arg0) {
            let result;
            try {
                result = getObject(arg0) instanceof Float64Array;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_instanceof_GpuAdapter_fc7b89fc546de0bc: function(arg0) {
            let result;
            try {
                result = getObject(arg0) instanceof GPUAdapter;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_label_d36b84c584875481: function(arg0, arg1) {
            const ret = getObject(arg1).label;
            const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            const len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
            getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
        },
        __wbg_length_32ed9a279acd054c: function(arg0) {
            const ret = getObject(arg0).length;
            return ret;
        },
        __wbg_length_f7386240689107f3: function(arg0) {
            const ret = getObject(arg0).length;
            return ret;
        },
        __wbg_limits_2c812d1e79df92b3: function(arg0) {
            const ret = getObject(arg0).limits;
            return addHeapObject(ret);
        },
        __wbg_limits_5c69d73b7be48e2a: function(arg0) {
            const ret = getObject(arg0).limits;
            return addHeapObject(ret);
        },
        __wbg_mapAsync_fa1204eb5e5842fc: function(arg0, arg1, arg2, arg3) {
            const ret = getObject(arg0).mapAsync(arg1 >>> 0, arg2, arg3);
            return addHeapObject(ret);
        },
        __wbg_maxBindGroups_17abf70a837ed8a7: function(arg0) {
            const ret = getObject(arg0).maxBindGroups;
            return ret;
        },
        __wbg_maxBindingsPerBindGroup_f6017e97815ecc91: function(arg0) {
            const ret = getObject(arg0).maxBindingsPerBindGroup;
            return ret;
        },
        __wbg_maxBufferSize_73fe1121c1bdcd77: function(arg0) {
            const ret = getObject(arg0).maxBufferSize;
            return ret;
        },
        __wbg_maxColorAttachmentBytesPerSample_24470e0357682210: function(arg0) {
            const ret = getObject(arg0).maxColorAttachmentBytesPerSample;
            return ret;
        },
        __wbg_maxColorAttachments_82ae210f4cc71697: function(arg0) {
            const ret = getObject(arg0).maxColorAttachments;
            return ret;
        },
        __wbg_maxComputeInvocationsPerWorkgroup_26408201662615a2: function(arg0) {
            const ret = getObject(arg0).maxComputeInvocationsPerWorkgroup;
            return ret;
        },
        __wbg_maxComputeWorkgroupSizeX_a7295125edcce83b: function(arg0) {
            const ret = getObject(arg0).maxComputeWorkgroupSizeX;
            return ret;
        },
        __wbg_maxComputeWorkgroupSizeY_95de3aeb7c022e5b: function(arg0) {
            const ret = getObject(arg0).maxComputeWorkgroupSizeY;
            return ret;
        },
        __wbg_maxComputeWorkgroupSizeZ_9a69ff48e0383e3c: function(arg0) {
            const ret = getObject(arg0).maxComputeWorkgroupSizeZ;
            return ret;
        },
        __wbg_maxComputeWorkgroupStorageSize_17045a3346d3c7b1: function(arg0) {
            const ret = getObject(arg0).maxComputeWorkgroupStorageSize;
            return ret;
        },
        __wbg_maxComputeWorkgroupsPerDimension_6eff49c0725acb71: function(arg0) {
            const ret = getObject(arg0).maxComputeWorkgroupsPerDimension;
            return ret;
        },
        __wbg_maxDynamicStorageBuffersPerPipelineLayout_afaa49a2c90365e2: function(arg0) {
            const ret = getObject(arg0).maxDynamicStorageBuffersPerPipelineLayout;
            return ret;
        },
        __wbg_maxDynamicUniformBuffersPerPipelineLayout_aa5476babff6d3e3: function(arg0) {
            const ret = getObject(arg0).maxDynamicUniformBuffersPerPipelineLayout;
            return ret;
        },
        __wbg_maxInterStageShaderVariables_cd671a02a27f64e4: function(arg0) {
            const ret = getObject(arg0).maxInterStageShaderVariables;
            return ret;
        },
        __wbg_maxSampledTexturesPerShaderStage_e79c66248abd8529: function(arg0) {
            const ret = getObject(arg0).maxSampledTexturesPerShaderStage;
            return ret;
        },
        __wbg_maxSamplersPerShaderStage_f78a82728d3bb10b: function(arg0) {
            const ret = getObject(arg0).maxSamplersPerShaderStage;
            return ret;
        },
        __wbg_maxStorageBufferBindingSize_b9375eeb5da8d186: function(arg0) {
            const ret = getObject(arg0).maxStorageBufferBindingSize;
            return ret;
        },
        __wbg_maxStorageBuffersPerShaderStage_ebb5ac5ab2bf0eea: function(arg0) {
            const ret = getObject(arg0).maxStorageBuffersPerShaderStage;
            return ret;
        },
        __wbg_maxStorageTexturesPerShaderStage_e69dc225cbe512cc: function(arg0) {
            const ret = getObject(arg0).maxStorageTexturesPerShaderStage;
            return ret;
        },
        __wbg_maxTextureArrayLayers_5620b8d2aed68e82: function(arg0) {
            const ret = getObject(arg0).maxTextureArrayLayers;
            return ret;
        },
        __wbg_maxTextureDimension1D_710a0170714d6602: function(arg0) {
            const ret = getObject(arg0).maxTextureDimension1D;
            return ret;
        },
        __wbg_maxTextureDimension2D_8de368449518acc2: function(arg0) {
            const ret = getObject(arg0).maxTextureDimension2D;
            return ret;
        },
        __wbg_maxTextureDimension3D_0eed4a6c648f775d: function(arg0) {
            const ret = getObject(arg0).maxTextureDimension3D;
            return ret;
        },
        __wbg_maxUniformBufferBindingSize_aad70a451550775d: function(arg0) {
            const ret = getObject(arg0).maxUniformBufferBindingSize;
            return ret;
        },
        __wbg_maxUniformBuffersPerShaderStage_8ff5d6c3032a1453: function(arg0) {
            const ret = getObject(arg0).maxUniformBuffersPerShaderStage;
            return ret;
        },
        __wbg_maxVertexAttributes_d6d697214f13e6c5: function(arg0) {
            const ret = getObject(arg0).maxVertexAttributes;
            return ret;
        },
        __wbg_maxVertexBufferArrayStride_26e138bc04b84b00: function(arg0) {
            const ret = getObject(arg0).maxVertexBufferArrayStride;
            return ret;
        },
        __wbg_maxVertexBuffers_7e0d70745d26f12e: function(arg0) {
            const ret = getObject(arg0).maxVertexBuffers;
            return ret;
        },
        __wbg_minStorageBufferOffsetAlignment_555abfcd0f418ac1: function(arg0) {
            const ret = getObject(arg0).minStorageBufferOffsetAlignment;
            return ret;
        },
        __wbg_minUniformBufferOffsetAlignment_0e4bf85b0a22d0f7: function(arg0) {
            const ret = getObject(arg0).minUniformBufferOffsetAlignment;
            return ret;
        },
        __wbg_navigator_43be698ba96fc088: function(arg0) {
            const ret = getObject(arg0).navigator;
            return addHeapObject(ret);
        },
        __wbg_navigator_4478931f32ebca57: function(arg0) {
            const ret = getObject(arg0).navigator;
            return addHeapObject(ret);
        },
        __wbg_new_361308b2356cecd0: function() {
            const ret = new Object();
            return addHeapObject(ret);
        },
        __wbg_new_3eb36ae241fe6f44: function() {
            const ret = new Array();
            return addHeapObject(ret);
        },
        __wbg_new_b5d9e2fb389fef91: function(arg0, arg1) {
            try {
                var state0 = {a: arg0, b: arg1};
                var cb0 = (arg0, arg1) => {
                    const a = state0.a;
                    state0.a = 0;
                    try {
                        return __wasm_bindgen_func_elem_1794(a, state0.b, arg0, arg1);
                    } finally {
                        state0.a = a;
                    }
                };
                const ret = new Promise(cb0);
                return addHeapObject(ret);
            } finally {
                state0.a = state0.b = 0;
            }
        },
        __wbg_new_from_slice_38c66b2d6c31f4b7: function(arg0, arg1) {
            const ret = new Float64Array(getArrayF64FromWasm0(arg0, arg1));
            return addHeapObject(ret);
        },
        __wbg_new_no_args_1c7c842f08d00ebb: function(arg0, arg1) {
            const ret = new Function(getStringFromWasm0(arg0, arg1));
            return addHeapObject(ret);
        },
        __wbg_new_with_byte_offset_and_length_aa261d9c9da49eb1: function(arg0, arg1, arg2) {
            const ret = new Uint8Array(getObject(arg0), arg1 >>> 0, arg2 >>> 0);
            return addHeapObject(ret);
        },
        __wbg_new_with_length_63f2683cc2521026: function(arg0) {
            const ret = new Float32Array(arg0 >>> 0);
            return addHeapObject(ret);
        },
        __wbg_new_with_length_6523745c0bd32809: function(arg0) {
            const ret = new Float64Array(arg0 >>> 0);
            return addHeapObject(ret);
        },
        __wbg_onSubmittedWorkDone_5e69d1a2d41637f5: function(arg0) {
            const ret = getObject(arg0).onSubmittedWorkDone();
            return addHeapObject(ret);
        },
        __wbg_prototypesetcall_aefe6319f589ab4b: function(arg0, arg1, arg2) {
            Float64Array.prototype.set.call(getArrayF64FromWasm0(arg0, arg1), getObject(arg2));
        },
        __wbg_prototypesetcall_bdcdcc5842e4d77d: function(arg0, arg1, arg2) {
            Uint8Array.prototype.set.call(getArrayU8FromWasm0(arg0, arg1), getObject(arg2));
        },
        __wbg_push_8ffdcb2063340ba5: function(arg0, arg1) {
            const ret = getObject(arg0).push(getObject(arg1));
            return ret;
        },
        __wbg_queueMicrotask_0aa0a927f78f5d98: function(arg0) {
            const ret = getObject(arg0).queueMicrotask;
            return addHeapObject(ret);
        },
        __wbg_queueMicrotask_5bb536982f78a56f: function(arg0) {
            queueMicrotask(getObject(arg0));
        },
        __wbg_queue_2035c273ad2c9f88: function(arg0) {
            const ret = getObject(arg0).queue;
            return addHeapObject(ret);
        },
        __wbg_reject_a2176de7f1212be5: function(arg0) {
            const ret = Promise.reject(getObject(arg0));
            return addHeapObject(ret);
        },
        __wbg_requestAdapter_b3d5d432fb568d5e: function(arg0, arg1) {
            const ret = getObject(arg0).requestAdapter(getObject(arg1));
            return addHeapObject(ret);
        },
        __wbg_requestDevice_56943edf8f39bded: function(arg0, arg1) {
            const ret = getObject(arg0).requestDevice(getObject(arg1));
            return addHeapObject(ret);
        },
        __wbg_resolve_002c4b7d9d8f6b64: function(arg0) {
            const ret = Promise.resolve(getObject(arg0));
            return addHeapObject(ret);
        },
        __wbg_setBindGroup_71cbc540f7a07abe: function(arg0, arg1, arg2) {
            getObject(arg0).setBindGroup(arg1 >>> 0, getObject(arg2));
        },
        __wbg_setBindGroup_fe7438c353e34c21: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6) {
            getObject(arg0).setBindGroup(arg1 >>> 0, getObject(arg2), getArrayU32FromWasm0(arg3, arg4), arg5, arg6 >>> 0);
        }, arguments); },
        __wbg_setPipeline_f547540daea5e419: function(arg0, arg1) {
            getObject(arg0).setPipeline(getObject(arg1));
        },
        __wbg_set_25cf9deff6bf0ea8: function(arg0, arg1, arg2) {
            getObject(arg0).set(getObject(arg1), arg2 >>> 0);
        },
        __wbg_set_6cb8631f80447a67: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = Reflect.set(getObject(arg0), getObject(arg1), getObject(arg2));
            return ret;
        }, arguments); },
        __wbg_set_a7e6b10165583fc4: function(arg0, arg1, arg2) {
            getObject(arg0).set(getArrayF64FromWasm0(arg1, arg2));
        },
        __wbg_set_access_d6bc5ac400f1c0df: function(arg0, arg1) {
            getObject(arg0).access = __wbindgen_enum_GpuStorageTextureAccess[arg1];
        },
        __wbg_set_beginning_of_pass_write_index_c5e699417adc4788: function(arg0, arg1) {
            getObject(arg0).beginningOfPassWriteIndex = arg1 >>> 0;
        },
        __wbg_set_bind_group_layouts_75f8287ca8296d8e: function(arg0, arg1) {
            getObject(arg0).bindGroupLayouts = getObject(arg1);
        },
        __wbg_set_binding_06e3240e78668aba: function(arg0, arg1) {
            getObject(arg0).binding = arg1 >>> 0;
        },
        __wbg_set_binding_c43b74985665dd5c: function(arg0, arg1) {
            getObject(arg0).binding = arg1 >>> 0;
        },
        __wbg_set_buffer_76599dc97ede1dc5: function(arg0, arg1) {
            getObject(arg0).buffer = getObject(arg1);
        },
        __wbg_set_buffer_e31c2c188553737e: function(arg0, arg1) {
            getObject(arg0).buffer = getObject(arg1);
        },
        __wbg_set_code_51e12b4452f850fa: function(arg0, arg1, arg2) {
            getObject(arg0).code = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_compute_2c5d992d2738c2a2: function(arg0, arg1) {
            getObject(arg0).compute = getObject(arg1);
        },
        __wbg_set_end_of_pass_write_index_7963105aee41262e: function(arg0, arg1) {
            getObject(arg0).endOfPassWriteIndex = arg1 >>> 0;
        },
        __wbg_set_entries_2fa0693447a637f8: function(arg0, arg1) {
            getObject(arg0).entries = getObject(arg1);
        },
        __wbg_set_entries_346af1cd58c9938d: function(arg0, arg1) {
            getObject(arg0).entries = getObject(arg1);
        },
        __wbg_set_entry_point_8a98d6824a7ee426: function(arg0, arg1, arg2) {
            getObject(arg0).entryPoint = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_external_texture_32326f6bdc4589e7: function(arg0, arg1) {
            getObject(arg0).externalTexture = getObject(arg1);
        },
        __wbg_set_format_6f94eb64d26a3b55: function(arg0, arg1) {
            getObject(arg0).format = __wbindgen_enum_GpuTextureFormat[arg1];
        },
        __wbg_set_has_dynamic_offset_aa78c8e6405c5c75: function(arg0, arg1) {
            getObject(arg0).hasDynamicOffset = arg1 !== 0;
        },
        __wbg_set_index_41955224420ba3c6: function(arg0, arg1, arg2) {
            getObject(arg0)[arg1 >>> 0] = arg2;
        },
        __wbg_set_label_0578668b429dcee8: function(arg0, arg1, arg2) {
            getObject(arg0).label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_4f2e12ef89bb4950: function(arg0, arg1, arg2) {
            getObject(arg0).label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_5748f89ddd05c244: function(arg0, arg1, arg2) {
            getObject(arg0).label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_5efad6c00a4a018b: function(arg0, arg1, arg2) {
            getObject(arg0).label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_7a2177678e7b6fb2: function(arg0, arg1, arg2) {
            getObject(arg0).label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_8791c57d3e2a9202: function(arg0, arg1, arg2) {
            getObject(arg0).label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_a0230a5e6f5e0426: function(arg0, arg1, arg2) {
            getObject(arg0).label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_a2545fcc1274c301: function(arg0, arg1, arg2) {
            getObject(arg0).label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_bb0515904ceaf09a: function(arg0, arg1, arg2) {
            getObject(arg0).label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_bf8c37e0b3d8741d: function(arg0, arg1, arg2) {
            getObject(arg0).label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_layout_2eadfa095236acea: function(arg0, arg1) {
            getObject(arg0).layout = getObject(arg1);
        },
        __wbg_set_layout_4d927a47f018d44f: function(arg0, arg1) {
            getObject(arg0).layout = getObject(arg1);
        },
        __wbg_set_mapped_at_creation_c9cfe513ebca6388: function(arg0, arg1) {
            getObject(arg0).mappedAtCreation = arg1 !== 0;
        },
        __wbg_set_min_binding_size_41de338b8bc618b2: function(arg0, arg1) {
            getObject(arg0).minBindingSize = arg1;
        },
        __wbg_set_module_f485d9e53c154b03: function(arg0, arg1) {
            getObject(arg0).module = getObject(arg1);
        },
        __wbg_set_multisampled_687169eb01f2f3bd: function(arg0, arg1) {
            getObject(arg0).multisampled = arg1 !== 0;
        },
        __wbg_set_offset_0801ed1721e56a1e: function(arg0, arg1) {
            getObject(arg0).offset = arg1;
        },
        __wbg_set_power_preference_a7d493168a7a0850: function(arg0, arg1) {
            getObject(arg0).powerPreference = __wbindgen_enum_GpuPowerPreference[arg1];
        },
        __wbg_set_query_set_01643d11341aa978: function(arg0, arg1) {
            getObject(arg0).querySet = getObject(arg1);
        },
        __wbg_set_required_features_76e08503716c42e4: function(arg0, arg1) {
            getObject(arg0).requiredFeatures = getObject(arg1);
        },
        __wbg_set_required_limits_970b07cee3a8f20e: function(arg0, arg1) {
            getObject(arg0).requiredLimits = getObject(arg1);
        },
        __wbg_set_resource_f42dc2236e193b63: function(arg0, arg1) {
            getObject(arg0).resource = getObject(arg1);
        },
        __wbg_set_sample_type_ba12f831c2629f4f: function(arg0, arg1) {
            getObject(arg0).sampleType = __wbindgen_enum_GpuTextureSampleType[arg1];
        },
        __wbg_set_sampler_fc660cb6d898083d: function(arg0, arg1) {
            getObject(arg0).sampler = getObject(arg1);
        },
        __wbg_set_size_363cc69c168190f5: function(arg0, arg1) {
            getObject(arg0).size = arg1;
        },
        __wbg_set_size_f3f86185fff29d4e: function(arg0, arg1) {
            getObject(arg0).size = arg1;
        },
        __wbg_set_storage_texture_557c24fb41108302: function(arg0, arg1) {
            getObject(arg0).storageTexture = getObject(arg1);
        },
        __wbg_set_texture_d1548c0e1869dbfa: function(arg0, arg1) {
            getObject(arg0).texture = getObject(arg1);
        },
        __wbg_set_timestamp_writes_4b4f50c8fb2bb7ff: function(arg0, arg1) {
            getObject(arg0).timestampWrites = getObject(arg1);
        },
        __wbg_set_type_497256fffa922eae: function(arg0, arg1) {
            getObject(arg0).type = __wbindgen_enum_GpuBufferBindingType[arg1];
        },
        __wbg_set_type_fcd92a6eccfd9681: function(arg0, arg1) {
            getObject(arg0).type = __wbindgen_enum_GpuSamplerBindingType[arg1];
        },
        __wbg_set_usage_2d98b9f495236f57: function(arg0, arg1) {
            getObject(arg0).usage = arg1 >>> 0;
        },
        __wbg_set_view_dimension_a4cd50471bdaff15: function(arg0, arg1) {
            getObject(arg0).viewDimension = __wbindgen_enum_GpuTextureViewDimension[arg1];
        },
        __wbg_set_view_dimension_e0107812beed3e8d: function(arg0, arg1) {
            getObject(arg0).viewDimension = __wbindgen_enum_GpuTextureViewDimension[arg1];
        },
        __wbg_set_visibility_e9d720275f4a8e6a: function(arg0, arg1) {
            getObject(arg0).visibility = arg1 >>> 0;
        },
        __wbg_static_accessor_GLOBAL_12837167ad935116: function() {
            const ret = typeof global === 'undefined' ? null : global;
            return isLikeNone(ret) ? 0 : addHeapObject(ret);
        },
        __wbg_static_accessor_GLOBAL_THIS_e628e89ab3b1c95f: function() {
            const ret = typeof globalThis === 'undefined' ? null : globalThis;
            return isLikeNone(ret) ? 0 : addHeapObject(ret);
        },
        __wbg_static_accessor_SELF_a621d3dfbb60d0ce: function() {
            const ret = typeof self === 'undefined' ? null : self;
            return isLikeNone(ret) ? 0 : addHeapObject(ret);
        },
        __wbg_static_accessor_WINDOW_f8727f0cf888e0bd: function() {
            const ret = typeof window === 'undefined' ? null : window;
            return isLikeNone(ret) ? 0 : addHeapObject(ret);
        },
        __wbg_submit_5dfd388a79d73630: function(arg0, arg1) {
            getObject(arg0).submit(getObject(arg1));
        },
        __wbg_then_0d9fe2c7b1857d32: function(arg0, arg1, arg2) {
            const ret = getObject(arg0).then(getObject(arg1), getObject(arg2));
            return addHeapObject(ret);
        },
        __wbg_then_b9e7b3b5f1a9e1b5: function(arg0, arg1) {
            const ret = getObject(arg0).then(getObject(arg1));
            return addHeapObject(ret);
        },
        __wbg_unmap_ace1c77782dbb98c: function(arg0) {
            getObject(arg0).unmap();
        },
        __wbg_wasmmatrix32_new: function(arg0) {
            const ret = WasmMatrix32.__wrap(arg0);
            return addHeapObject(ret);
        },
        __wbg_wasmsvd_new: function(arg0) {
            const ret = WasmSvd.__wrap(arg0);
            return addHeapObject(ret);
        },
        __wbg_writeBuffer_42f58c55bbe7651d: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6) {
            getObject(arg0).writeBuffer(getObject(arg1), arg2, getArrayU8FromWasm0(arg3, arg4), arg5, arg6);
        }, arguments); },
        __wbindgen_cast_0000000000000001: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { dtor_idx: 96, function: Function { arguments: [Externref], shim_idx: 97, ret: Unit, inner_ret: Some(Unit) }, mutable: true }) -> Externref`.
            const ret = makeMutClosure(arg0, arg1, wasm.__wasm_bindgen_func_elem_1749, __wasm_bindgen_func_elem_1756);
            return addHeapObject(ret);
        },
        __wbindgen_cast_0000000000000002: function(arg0) {
            // Cast intrinsic for `F64 -> Externref`.
            const ret = arg0;
            return addHeapObject(ret);
        },
        __wbindgen_cast_0000000000000003: function(arg0, arg1) {
            // Cast intrinsic for `Ref(Slice(U8)) -> NamedExternref("Uint8Array")`.
            const ret = getArrayU8FromWasm0(arg0, arg1);
            return addHeapObject(ret);
        },
        __wbindgen_cast_0000000000000004: function(arg0, arg1) {
            // Cast intrinsic for `Ref(String) -> Externref`.
            const ret = getStringFromWasm0(arg0, arg1);
            return addHeapObject(ret);
        },
        __wbindgen_object_clone_ref: function(arg0) {
            const ret = getObject(arg0);
            return addHeapObject(ret);
        },
        __wbindgen_object_drop_ref: function(arg0) {
            takeObject(arg0);
        },
    };
    return {
        __proto__: null,
        "./mathlib_bg.js": import0,
    };
}

function __wasm_bindgen_func_elem_1756(arg0, arg1, arg2) {
    wasm.__wasm_bindgen_func_elem_1756(arg0, arg1, addHeapObject(arg2));
}

function __wasm_bindgen_func_elem_1794(arg0, arg1, arg2, arg3) {
    wasm.__wasm_bindgen_func_elem_1794(arg0, arg1, addHeapObject(arg2), addHeapObject(arg3));
}


const __wbindgen_enum_GpuBufferBindingType = ["uniform", "storage", "read-only-storage"];


const __wbindgen_enum_GpuPowerPreference = ["low-power", "high-performance"];


const __wbindgen_enum_GpuSamplerBindingType = ["filtering", "non-filtering", "comparison"];


const __wbindgen_enum_GpuStorageTextureAccess = ["write-only", "read-only", "read-write"];


const __wbindgen_enum_GpuTextureFormat = ["r8unorm", "r8snorm", "r8uint", "r8sint", "r16uint", "r16sint", "r16float", "rg8unorm", "rg8snorm", "rg8uint", "rg8sint", "r32uint", "r32sint", "r32float", "rg16uint", "rg16sint", "rg16float", "rgba8unorm", "rgba8unorm-srgb", "rgba8snorm", "rgba8uint", "rgba8sint", "bgra8unorm", "bgra8unorm-srgb", "rgb9e5ufloat", "rgb10a2uint", "rgb10a2unorm", "rg11b10ufloat", "rg32uint", "rg32sint", "rg32float", "rgba16uint", "rgba16sint", "rgba16float", "rgba32uint", "rgba32sint", "rgba32float", "stencil8", "depth16unorm", "depth24plus", "depth24plus-stencil8", "depth32float", "depth32float-stencil8", "bc1-rgba-unorm", "bc1-rgba-unorm-srgb", "bc2-rgba-unorm", "bc2-rgba-unorm-srgb", "bc3-rgba-unorm", "bc3-rgba-unorm-srgb", "bc4-r-unorm", "bc4-r-snorm", "bc5-rg-unorm", "bc5-rg-snorm", "bc6h-rgb-ufloat", "bc6h-rgb-float", "bc7-rgba-unorm", "bc7-rgba-unorm-srgb", "etc2-rgb8unorm", "etc2-rgb8unorm-srgb", "etc2-rgb8a1unorm", "etc2-rgb8a1unorm-srgb", "etc2-rgba8unorm", "etc2-rgba8unorm-srgb", "eac-r11unorm", "eac-r11snorm", "eac-rg11unorm", "eac-rg11snorm", "astc-4x4-unorm", "astc-4x4-unorm-srgb", "astc-5x4-unorm", "astc-5x4-unorm-srgb", "astc-5x5-unorm", "astc-5x5-unorm-srgb", "astc-6x5-unorm", "astc-6x5-unorm-srgb", "astc-6x6-unorm", "astc-6x6-unorm-srgb", "astc-8x5-unorm", "astc-8x5-unorm-srgb", "astc-8x6-unorm", "astc-8x6-unorm-srgb", "astc-8x8-unorm", "astc-8x8-unorm-srgb", "astc-10x5-unorm", "astc-10x5-unorm-srgb", "astc-10x6-unorm", "astc-10x6-unorm-srgb", "astc-10x8-unorm", "astc-10x8-unorm-srgb", "astc-10x10-unorm", "astc-10x10-unorm-srgb", "astc-12x10-unorm", "astc-12x10-unorm-srgb", "astc-12x12-unorm", "astc-12x12-unorm-srgb"];


const __wbindgen_enum_GpuTextureSampleType = ["float", "unfilterable-float", "depth", "sint", "uint"];


const __wbindgen_enum_GpuTextureViewDimension = ["1d", "2d", "2d-array", "cube", "cube-array", "3d"];
const WasmAstarResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmastarresult_free(ptr >>> 0, 1));
const WasmBfsResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmbfsresult_free(ptr >>> 0, 1));
const WasmCgFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmcg_free(ptr >>> 0, 1));
const WasmCholeskyFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmcholesky_free(ptr >>> 0, 1));
const WasmDStarLiteResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmdstarliteresult_free(ptr >>> 0, 1));
const WasmDbscanFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmdbscan_free(ptr >>> 0, 1));
const WasmDijkstraResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmdijkstraresult_free(ptr >>> 0, 1));
const WasmDistanceFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmdistance_free(ptr >>> 0, 1));
const WasmDualQuatFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmdualquat_free(ptr >>> 0, 1));
const WasmGraphFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmgraph_free(ptr >>> 0, 1));
const WasmKmeansFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmkmeans_free(ptr >>> 0, 1));
const WasmLbfgsbResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmlbfgsbresult_free(ptr >>> 0, 1));
const WasmLmResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmlmresult_free(ptr >>> 0, 1));
const WasmLuFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmlu_free(ptr >>> 0, 1));
const WasmMatrixFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmmatrix_free(ptr >>> 0, 1));
const WasmMatrix32Finalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmmatrix32_free(ptr >>> 0, 1));
const WasmOdeResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmoderesult_free(ptr >>> 0, 1));
const WasmPcaFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmpca_free(ptr >>> 0, 1));
const WasmPsoResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmpsoresult_free(ptr >>> 0, 1));
const WasmPsoResultWithHistoryFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmpsoresultwithhistory_free(ptr >>> 0, 1));
const WasmQrFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmqr_free(ptr >>> 0, 1));
const WasmRootResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmrootresult_free(ptr >>> 0, 1));
const WasmSimplexResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmsimplexresult_free(ptr >>> 0, 1));
const WasmSvdFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmsvd_free(ptr >>> 0, 1));
const WasmSvmFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmsvm_free(ptr >>> 0, 1));
const WasmSvmRbfFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmsvmrbf_free(ptr >>> 0, 1));
const WasmSvmRbfResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmsvmrbfresult_free(ptr >>> 0, 1));
const WasmSvmResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmsvmresult_free(ptr >>> 0, 1));
const WasmVectorFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmvector_free(ptr >>> 0, 1));

function addHeapObject(obj) {
    if (heap_next === heap.length) heap.push(heap.length + 1);
    const idx = heap_next;
    heap_next = heap[idx];

    heap[idx] = obj;
    return idx;
}

function _assertClass(instance, klass) {
    if (!(instance instanceof klass)) {
        throw new Error(`expected instance of ${klass.name}`);
    }
}

function addBorrowedObject(obj) {
    if (stack_pointer == 1) throw new Error('out of js stack');
    heap[--stack_pointer] = obj;
    return stack_pointer;
}

const CLOSURE_DTORS = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(state => state.dtor(state.a, state.b));

function debugString(val) {
    // primitive types
    const type = typeof val;
    if (type == 'number' || type == 'boolean' || val == null) {
        return  `${val}`;
    }
    if (type == 'string') {
        return `"${val}"`;
    }
    if (type == 'symbol') {
        const description = val.description;
        if (description == null) {
            return 'Symbol';
        } else {
            return `Symbol(${description})`;
        }
    }
    if (type == 'function') {
        const name = val.name;
        if (typeof name == 'string' && name.length > 0) {
            return `Function(${name})`;
        } else {
            return 'Function';
        }
    }
    // objects
    if (Array.isArray(val)) {
        const length = val.length;
        let debug = '[';
        if (length > 0) {
            debug += debugString(val[0]);
        }
        for(let i = 1; i < length; i++) {
            debug += ', ' + debugString(val[i]);
        }
        debug += ']';
        return debug;
    }
    // Test for built-in
    const builtInMatches = /\[object ([^\]]+)\]/.exec(toString.call(val));
    let className;
    if (builtInMatches && builtInMatches.length > 1) {
        className = builtInMatches[1];
    } else {
        // Failed to match the standard '[object ClassName]'
        return toString.call(val);
    }
    if (className == 'Object') {
        // we're a user defined class or Object
        // JSON.stringify avoids problems with cycles, and is generally much
        // easier than looping through ownProperties of `val`.
        try {
            return 'Object(' + JSON.stringify(val) + ')';
        } catch (_) {
            return 'Object';
        }
    }
    // errors
    if (val instanceof Error) {
        return `${val.name}: ${val.message}\n${val.stack}`;
    }
    // TODO we could test for more things here, like `Set`s and `Map`s.
    return className;
}

function dropObject(idx) {
    if (idx < 132) return;
    heap[idx] = heap_next;
    heap_next = idx;
}

function getArrayF32FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getFloat32ArrayMemory0().subarray(ptr / 4, ptr / 4 + len);
}

function getArrayF64FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getFloat64ArrayMemory0().subarray(ptr / 8, ptr / 8 + len);
}

function getArrayI32FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getInt32ArrayMemory0().subarray(ptr / 4, ptr / 4 + len);
}

function getArrayU32FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint32ArrayMemory0().subarray(ptr / 4, ptr / 4 + len);
}

function getArrayU8FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint8ArrayMemory0().subarray(ptr / 1, ptr / 1 + len);
}

let cachedDataViewMemory0 = null;
function getDataViewMemory0() {
    if (cachedDataViewMemory0 === null || cachedDataViewMemory0.buffer.detached === true || (cachedDataViewMemory0.buffer.detached === undefined && cachedDataViewMemory0.buffer !== wasm.memory.buffer)) {
        cachedDataViewMemory0 = new DataView(wasm.memory.buffer);
    }
    return cachedDataViewMemory0;
}

let cachedFloat32ArrayMemory0 = null;
function getFloat32ArrayMemory0() {
    if (cachedFloat32ArrayMemory0 === null || cachedFloat32ArrayMemory0.byteLength === 0) {
        cachedFloat32ArrayMemory0 = new Float32Array(wasm.memory.buffer);
    }
    return cachedFloat32ArrayMemory0;
}

let cachedFloat64ArrayMemory0 = null;
function getFloat64ArrayMemory0() {
    if (cachedFloat64ArrayMemory0 === null || cachedFloat64ArrayMemory0.byteLength === 0) {
        cachedFloat64ArrayMemory0 = new Float64Array(wasm.memory.buffer);
    }
    return cachedFloat64ArrayMemory0;
}

let cachedInt32ArrayMemory0 = null;
function getInt32ArrayMemory0() {
    if (cachedInt32ArrayMemory0 === null || cachedInt32ArrayMemory0.byteLength === 0) {
        cachedInt32ArrayMemory0 = new Int32Array(wasm.memory.buffer);
    }
    return cachedInt32ArrayMemory0;
}

function getStringFromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return decodeText(ptr, len);
}

let cachedUint32ArrayMemory0 = null;
function getUint32ArrayMemory0() {
    if (cachedUint32ArrayMemory0 === null || cachedUint32ArrayMemory0.byteLength === 0) {
        cachedUint32ArrayMemory0 = new Uint32Array(wasm.memory.buffer);
    }
    return cachedUint32ArrayMemory0;
}

let cachedUint8ArrayMemory0 = null;
function getUint8ArrayMemory0() {
    if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {
        cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);
    }
    return cachedUint8ArrayMemory0;
}

function getObject(idx) { return heap[idx]; }

function handleError(f, args) {
    try {
        return f.apply(this, args);
    } catch (e) {
        wasm.__wbindgen_export3(addHeapObject(e));
    }
}

let heap = new Array(128).fill(undefined);
heap.push(undefined, null, true, false);

let heap_next = heap.length;

function isLikeNone(x) {
    return x === undefined || x === null;
}

function makeMutClosure(arg0, arg1, dtor, f) {
    const state = { a: arg0, b: arg1, cnt: 1, dtor };
    const real = (...args) => {

        // First up with a closure we increment the internal reference
        // count. This ensures that the Rust closure environment won't
        // be deallocated while we're invoking it.
        state.cnt++;
        const a = state.a;
        state.a = 0;
        try {
            return f(a, state.b, ...args);
        } finally {
            state.a = a;
            real._wbg_cb_unref();
        }
    };
    real._wbg_cb_unref = () => {
        if (--state.cnt === 0) {
            state.dtor(state.a, state.b);
            state.a = 0;
            CLOSURE_DTORS.unregister(state);
        }
    };
    CLOSURE_DTORS.register(real, state, state);
    return real;
}

function passArrayF32ToWasm0(arg, malloc) {
    const ptr = malloc(arg.length * 4, 4) >>> 0;
    getFloat32ArrayMemory0().set(arg, ptr / 4);
    WASM_VECTOR_LEN = arg.length;
    return ptr;
}

function passArrayF64ToWasm0(arg, malloc) {
    const ptr = malloc(arg.length * 8, 8) >>> 0;
    getFloat64ArrayMemory0().set(arg, ptr / 8);
    WASM_VECTOR_LEN = arg.length;
    return ptr;
}

function passStringToWasm0(arg, malloc, realloc) {
    if (realloc === undefined) {
        const buf = cachedTextEncoder.encode(arg);
        const ptr = malloc(buf.length, 1) >>> 0;
        getUint8ArrayMemory0().subarray(ptr, ptr + buf.length).set(buf);
        WASM_VECTOR_LEN = buf.length;
        return ptr;
    }

    let len = arg.length;
    let ptr = malloc(len, 1) >>> 0;

    const mem = getUint8ArrayMemory0();

    let offset = 0;

    for (; offset < len; offset++) {
        const code = arg.charCodeAt(offset);
        if (code > 0x7F) break;
        mem[ptr + offset] = code;
    }
    if (offset !== len) {
        if (offset !== 0) {
            arg = arg.slice(offset);
        }
        ptr = realloc(ptr, len, len = offset + arg.length * 3, 1) >>> 0;
        const view = getUint8ArrayMemory0().subarray(ptr + offset, ptr + len);
        const ret = cachedTextEncoder.encodeInto(arg, view);

        offset += ret.written;
        ptr = realloc(ptr, len, offset, 1) >>> 0;
    }

    WASM_VECTOR_LEN = offset;
    return ptr;
}

let stack_pointer = 128;

function takeObject(idx) {
    const ret = getObject(idx);
    dropObject(idx);
    return ret;
}

let cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true, fatal: true });
cachedTextDecoder.decode();
const MAX_SAFARI_DECODE_BYTES = 2146435072;
let numBytesDecoded = 0;
function decodeText(ptr, len) {
    numBytesDecoded += len;
    if (numBytesDecoded >= MAX_SAFARI_DECODE_BYTES) {
        cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true, fatal: true });
        cachedTextDecoder.decode();
        numBytesDecoded = len;
    }
    return cachedTextDecoder.decode(getUint8ArrayMemory0().subarray(ptr, ptr + len));
}

const cachedTextEncoder = new TextEncoder();

if (!('encodeInto' in cachedTextEncoder)) {
    cachedTextEncoder.encodeInto = function (arg, view) {
        const buf = cachedTextEncoder.encode(arg);
        view.set(buf);
        return {
            read: arg.length,
            written: buf.length
        };
    };
}

let WASM_VECTOR_LEN = 0;

let wasmModule, wasm;
function __wbg_finalize_init(instance, module) {
    wasm = instance.exports;
    wasmModule = module;
    cachedDataViewMemory0 = null;
    cachedFloat32ArrayMemory0 = null;
    cachedFloat64ArrayMemory0 = null;
    cachedInt32ArrayMemory0 = null;
    cachedUint32ArrayMemory0 = null;
    cachedUint8ArrayMemory0 = null;
    return wasm;
}

async function __wbg_load(module, imports) {
    if (typeof Response === 'function' && module instanceof Response) {
        if (typeof WebAssembly.instantiateStreaming === 'function') {
            try {
                return await WebAssembly.instantiateStreaming(module, imports);
            } catch (e) {
                const validResponse = module.ok && expectedResponseType(module.type);

                if (validResponse && module.headers.get('Content-Type') !== 'application/wasm') {
                    console.warn("`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\n", e);

                } else { throw e; }
            }
        }

        const bytes = await module.arrayBuffer();
        return await WebAssembly.instantiate(bytes, imports);
    } else {
        const instance = await WebAssembly.instantiate(module, imports);

        if (instance instanceof WebAssembly.Instance) {
            return { instance, module };
        } else {
            return instance;
        }
    }

    function expectedResponseType(type) {
        switch (type) {
            case 'basic': case 'cors': case 'default': return true;
        }
        return false;
    }
}

function initSync(module) {
    if (wasm !== undefined) return wasm;


    if (module !== undefined) {
        if (Object.getPrototypeOf(module) === Object.prototype) {
            ({module} = module)
        } else {
            console.warn('using deprecated parameters for `initSync()`; pass a single object instead')
        }
    }

    const imports = __wbg_get_imports();
    if (!(module instanceof WebAssembly.Module)) {
        module = new WebAssembly.Module(module);
    }
    const instance = new WebAssembly.Instance(module, imports);
    return __wbg_finalize_init(instance, module);
}

async function __wbg_init(module_or_path) {
    if (wasm !== undefined) return wasm;


    if (module_or_path !== undefined) {
        if (Object.getPrototypeOf(module_or_path) === Object.prototype) {
            ({module_or_path} = module_or_path)
        } else {
            console.warn('using deprecated parameters for the initialization function; pass a single object instead')
        }
    }

    if (module_or_path === undefined) {
        module_or_path = new URL('mathlib_bg.wasm', import.meta.url);
    }
    const imports = __wbg_get_imports();

    if (typeof module_or_path === 'string' || (typeof Request === 'function' && module_or_path instanceof Request) || (typeof URL === 'function' && module_or_path instanceof URL)) {
        module_or_path = fetch(module_or_path);
    }

    const { instance, module } = await __wbg_load(await module_or_path, imports);

    return __wbg_finalize_init(instance, module);
}

export { initSync, __wbg_init as default };
