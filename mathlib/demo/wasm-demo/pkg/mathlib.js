/* @ts-self-types="./mathlib.d.ts" */

/**
 * Something to time.
 */
export class BenchJob {
    static __wrap(ptr) {
        const obj = Object.create(BenchJob.prototype);
        obj.__wbg_ptr = ptr;
        BenchJobFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        BenchJobFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_benchjob_free(ptr, 0);
    }
    /**
     * Memory of the numbers that the work reads, in bytes.
     * @returns {number}
     */
    get bytes() {
        const ret = wasm.benchjob_bytes(this.__wbg_ptr);
        return ret;
    }
    /**
     * Dot product of two lists of n numbers, one by one or with several at a time.
     * @param {number} n
     * @param {boolean} lanes
     * @param {boolean} double
     * @returns {BenchJob}
     */
    static dot(n, lanes, double) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.benchjob_dot(retptr, n, lanes, double);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return BenchJob.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Adds all entries of an n × n matrix that is stored column by column.
     * @param {number} n
     * @param {boolean} by_row
     * @returns {BenchJob}
     */
    static matrixSum(n, by_row) {
        const ret = wasm.benchjob_matrixSum(n, by_row);
        return BenchJob.__wrap(ret);
    }
    /**
     * Matrix times vector for an n × n matrix with `per_row` entries in each row at random places.
     * `format` is dense, coo, csr or csc.
     * @param {number} n
     * @param {number} per_row
     * @param {string} format
     * @returns {BenchJob}
     */
    static matrixVector(n, per_row, format) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +n;
            const val3 = +per_row;
            const ptr0 = passStringToWasm0(format, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            const len0 = WASM_VECTOR_LEN;
            wasm.benchjob_matrixVector(retptr, val2, val3, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return BenchJob.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Additions and multiplications in one repetition.
     * @returns {number}
     */
    get operations() {
        const ret = wasm.benchjob_operations(this.__wbg_ptr);
        return ret;
    }
    /**
     * Product of two n × n matrices with one of the loop orders ijk, ikj, jki and blocked.
     * @param {number} n
     * @param {string} order
     * @param {boolean} double
     * @returns {BenchJob}
     */
    static product(n, order, double) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +n;
            const val3 = +double;
            const ptr0 = passStringToWasm0(order, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            const len0 = WASM_VECTOR_LEN;
            wasm.benchjob_product(retptr, val2, ptr0, len0, val3);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return BenchJob.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Repeats the work.
     * @param {number} times
     * @returns {number}
     */
    run(times) {
        const ret = wasm.benchjob_run(this.__wbg_ptr, times);
        return ret;
    }
    /**
     * Adds n numbers. `method` is naive (one by one), lanes (several at a time) or kahan.
     * @param {number} n
     * @param {string} method
     * @param {boolean} double
     * @returns {BenchJob}
     */
    static sum(n, method, double) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +n;
            const val3 = +double;
            const ptr0 = passStringToWasm0(method, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            const len0 = WASM_VECTOR_LEN;
            wasm.benchjob_sum(retptr, val2, ptr0, len0, val3);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return BenchJob.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) BenchJob.prototype[Symbol.dispose] = BenchJob.prototype.free;

/**
 * A function to look at: a formula that somebody typed in, or one from a real problem.
 */
export class Curve {
    static __wrap(ptr) {
        const obj = Object.create(Curve.prototype);
        obj.__wbg_ptr = ptr;
        CurveFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        CurveFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_curve_free(ptr, 0);
    }
    /**
     * Integral with Simpson's rule on pieces that adapt to the curve: the value, the estimated
     * error, the number of places, 1 if the tolerance was reached, and then the start and end of
     * each piece.
     * @param {number} a
     * @param {number} b
     * @param {number} tol
     * @param {number} max_places
     * @returns {Float64Array}
     */
    adaptive(a, b, tol, max_places) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.curve_adaptive(retptr, this.__wbg_ptr, a, b, tol, max_places);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Pieces of a to b in which the function changes its sign, two numbers for each.
     * @param {number} a
     * @param {number} b
     * @param {number} n
     * @returns {Float64Array}
     */
    brackets(a, b, n) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.curve_brackets(retptr, this.__wbg_ptr, a, b, n);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Length of a hanging cable per meter of ground, over the distance from the middle.
     * @param {number} span
     * @param {number} tightness
     * @returns {Curve}
     */
    static cable(span, tightness) {
        const ret = wasm.curve_cable(span, tightness);
        return Curve.__wrap(ret);
    }
    /**
     * Slope at x from nearby values: forward, central or richardson with the step h.
     * @param {string} kind
     * @param {number} x
     * @param {number} h
     * @returns {number}
     */
    difference(kind, x, h) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +x;
            const val3 = +h;
            const ptr0 = passStringToWasm0(kind, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            const len0 = WASM_VECTOR_LEN;
            wasm.curve_difference(retptr, this.__wbg_ptr, ptr0, len0, val2, val3);
            var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            return r0;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Way on an ellipse per radian.
     * @param {number} a
     * @param {number} b
     * @returns {Curve}
     */
    static ellipse(a, b) {
        const ret = wasm.curve_ellipse(a, b);
        return Curve.__wrap(ret);
    }
    /**
     * A formula in x.
     * @param {string} text
     * @returns {Curve}
     */
    static formula(text) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const ptr0 = passStringToWasm0(text, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            const len0 = WASM_VECTOR_LEN;
            wasm.curve_formula(retptr, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return Curve.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Integral from a to b with n places. The rule is trapezoid, simpson (n is odd) or gauss.
     * @param {string} rule
     * @param {number} a
     * @param {number} b
     * @param {number} n
     * @returns {number}
     */
    integral(rule, a, b, n) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +a;
            const val3 = +b;
            const val4 = +n;
            const ptr0 = passStringToWasm0(rule, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            const len0 = WASM_VECTOR_LEN;
            wasm.curve_integral(retptr, this.__wbg_ptr, ptr0, len0, val2, val3, val4);
            var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            return r0;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Kepler's equation for a moment `mean` of the orbit, from 0 to 2π. Zero at the angle of the
     * planet.
     * @param {number} eccentricity
     * @param {number} mean
     * @returns {Curve}
     */
    static kepler(eccentricity, mean) {
        const ret = wasm.curve_kepler(eccentricity, mean);
        return Curve.__wrap(ret);
    }
    /**
     * Force on the handle of an air pump in N, over the way in m.
     * @param {number} area
     * @param {number} length
     * @returns {Curve}
     */
    static pump(area, length) {
        const ret = wasm.curve_pump(area, length);
        return Curve.__wrap(ret);
    }
    /**
     * Steps of a root finder: bisection, secant, newton or brent. Six numbers for each step: the
     * new place, the value there, the kind of the step (0 middle, 1 secant, 2 tangent, 3 parabola),
     * the two places that it came from, and how often the function was computed until then.
     *
     * Newton's method starts at `guess`. Without a formula for the slope, it takes a central
     * difference, which costs two more values. Near the root, rounding errors can send Newton's
     * method and the secant method around in circles; the list ends where that starts.
     * @param {string} method
     * @param {number} a
     * @param {number} b
     * @param {number} guess
     * @param {number} max_steps
     * @returns {Float64Array}
     */
    rootSteps(method, a, b, guess, max_steps) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +a;
            const val3 = +b;
            const val4 = +guess;
            const val5 = +max_steps;
            const ptr0 = passStringToWasm0(method, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            const len0 = WASM_VECTOR_LEN;
            wasm.curve_rootSteps(retptr, this.__wbg_ptr, ptr0, len0, val2, val3, val4, val5);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v6 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v6;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The root between a and b, as exactly as `f64` allows. Not a number if the function has the
     * same sign at both ends.
     * @param {number} a
     * @param {number} b
     * @returns {number}
     */
    root(a, b) {
        const ret = wasm.curve_root(this.__wbg_ptr, a, b);
        return ret;
    }
    /**
     * Values at n + 1 places from a to b.
     * @param {number} a
     * @param {number} b
     * @param {number} n
     * @returns {Float64Array}
     */
    samples(a, b, n) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.curve_samples(retptr, this.__wbg_ptr, a, b, n);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Height above the target at which a ball passes, in m, over the angle in degrees.
     * @param {number} speed
     * @param {number} distance
     * @param {number} rise
     * @param {number} drag
     * @returns {Curve}
     */
    static shot(speed, distance, rise, drag) {
        const ret = wasm.curve_shot(speed, distance, rise, drag);
        return Curve.__wrap(ret);
    }
    /**
     * The exact slope, or not a number if there is no formula for it.
     * @param {number} x
     * @returns {number}
     */
    slope(x) {
        const ret = wasm.curve_slope(this.__wbg_ptr, x);
        return ret;
    }
    /**
     * Way of a sprinter in m, over the time in s. Its slope is the speed.
     * @param {number} top_speed
     * @param {number} rise_time
     * @returns {Curve}
     */
    static sprint(top_speed, rise_time) {
        const ret = wasm.curve_sprint(top_speed, rise_time);
        return Curve.__wrap(ret);
    }
    /**
     * @param {number} x
     * @returns {number}
     */
    value(x) {
        const ret = wasm.curve_value(this.__wbg_ptr, x);
        return ret;
    }
}
if (Symbol.dispose) Curve.prototype[Symbol.dispose] = Curve.prototype.free;

/**
 * Clocks that add the length of a frame again and again.
 */
export class FrameClock {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        FrameClockFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_frameclock_free(ptr, 0);
    }
    /**
     * Draws some frames and returns three times in seconds: the right one, the sum in `f32`, and
     * the sum in `f32` with Kahan summation.
     * @param {number} frames
     * @returns {Float64Array}
     */
    advance(frames) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.frameclock_advance(retptr, this.__wbg_ptr, frames);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Clocks at zero for a number of frames per second.
     * @param {number} rate
     */
    constructor(rate) {
        const ret = wasm.frameclock_new(rate);
        this.__wbg_ptr = ret;
        FrameClockFinalization.register(this, this.__wbg_ptr, this);
        return this;
    }
}
if (Symbol.dispose) FrameClock.prototype[Symbol.dispose] = FrameClock.prototype.free;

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
 * Something that changes with time, with all methods to follow it.
 */
export class OdeLab {
    static __wrap(ptr) {
        const obj = Object.create(OdeLab.prototype);
        obj.__wbg_ptr = ptr;
        OdeLabFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        OdeLabFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_odelab_free(ptr, 0);
    }
    /**
     * A cup of coffee and a thermometer in it. Temperatures in °C, time constants in s.
     * @param {number} hot
     * @param {number} room
     * @param {number} cup
     * @param {number} thermometer
     * @returns {OdeLab}
     */
    static coffee(hot, room, cup, thermometer) {
        const ret = wasm.odelab_coffee(hot, room, cup, thermometer);
        return OdeLab.__wrap(ret);
    }
    /**
     * An illness that makes immune.
     * @param {number} infected_by_one
     * @param {number} ill_days
     * @param {number} first
     * @returns {OdeLab}
     */
    static epidemic(infected_by_one, ill_days, first) {
        const ret = wasm.odelab_epidemic(infected_by_one, ill_days, first);
        return OdeLab.__wrap(ret);
    }
    /**
     * y' = f(t, y) from a formula in t and y.
     * @param {string} text
     * @param {number} start
     * @returns {OdeLab}
     */
    static formula(text, start) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +start;
            const ptr0 = passStringToWasm0(text, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            const len0 = WASM_VECTOR_LEN;
            wasm.odelab_formula(retptr, ptr0, len0, val2);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return OdeLab.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Hares and lynxes, with the four rates of the Lotka-Volterra model.
     * @param {number} births
     * @param {number} hunting
     * @param {number} deaths
     * @param {number} feeding
     * @param {number} hares
     * @param {number} lynxes
     * @returns {OdeLab}
     */
    static hares(births, hunting, deaths, feeding, hares, lynxes) {
        const ret = wasm.odelab_hares(births, hunting, deaths, feeding, hares, lynxes);
        return OdeLab.__wrap(ret);
    }
    /**
     * A pendulum. The length is in m, the angle at the start in degrees.
     * @param {number} length
     * @param {number} degrees
     * @returns {OdeLab}
     */
    static pendulum(length, degrees) {
        const ret = wasm.odelab_pendulum(length, degrees);
        return OdeLab.__wrap(ret);
    }
    /**
     * How fast each number of the state changes at a time.
     * @param {number} t
     * @param {Float64Array | number[]} y
     * @returns {Float64Array}
     */
    rate(t, y) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +t;
            const ptr0 = passArrayF64ToWasm0(y, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.odelab_rate(retptr, this.__wbg_ptr, val2, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v3 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v3;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Follows the problem from time 0 with n steps up to `end`. The method is euler, heun, rk4,
     * adaptive, implicit or bdf2. For adaptive, `tol` replaces the number of steps.
     * @param {string} method
     * @param {number} end
     * @param {number} n
     * @param {number} tol
     * @returns {OdePath}
     */
    run(method, end, n, tol) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +end;
            const val3 = +n;
            const val4 = +tol;
            const ptr0 = passStringToWasm0(method, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            const len0 = WASM_VECTOR_LEN;
            wasm.odelab_run(retptr, this.__wbg_ptr, ptr0, len0, val2, val3, val4);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return OdePath.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The path at n + 1 times up to `end`, from the formula if there is one, or else with a tiny
     * tolerance.
     * @param {number} end
     * @param {number} n
     * @returns {OdePath}
     */
    truth(end, n) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.odelab_truth(retptr, this.__wbg_ptr, end, n);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return OdePath.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) OdeLab.prototype[Symbol.dispose] = OdeLab.prototype.free;

/**
 * The path of a differential equation.
 */
export class OdePath {
    static __wrap(ptr) {
        const obj = Object.create(OdePath.prototype);
        obj.__wbg_ptr = ptr;
        OdePathFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        OdePathFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_odepath_free(ptr, 0);
    }
    /**
     * How often f was computed.
     * @returns {number}
     */
    get calls() {
        const ret = wasm.odepath_calls(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * The times.
     * @returns {Float64Array}
     */
    get t() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.odepath_t(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * One number of the state at all times.
     * @param {number} index
     * @returns {Float64Array}
     */
    y(index) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.odepath_y(retptr, this.__wbg_ptr, index);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) OdePath.prototype[Symbol.dispose] = OdePath.prototype.free;

/**
 * A sparse matrix with everything that the page shows of it.
 */
export class SparseLab {
    static __wrap(ptr) {
        const obj = Object.create(SparseLab.prototype);
        obj.__wbg_ptr = ptr;
        SparseLabFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        SparseLabFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_sparselab_free(ptr, 0);
    }
    /**
     * Memory in bytes as dense, COO, CSR and CSC matrix of `f64`.
     * @returns {Float64Array}
     */
    bytes() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.sparselab_bytes(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The entries in the order in which they arrive, three numbers for each: row, column, value.
     * @returns {Float64Array}
     */
    entries() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.sparselab_entries(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Matrix from a list of entries, three numbers for each: row, column, value.
     * @param {number} rows
     * @param {number} cols
     * @param {Float64Array | number[]} entries
     * @returns {SparseLab}
     */
    static fromEntries(rows, cols, entries) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +rows;
            const val3 = +cols;
            const ptr0 = passArrayF64ToWasm0(entries, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.sparselab_fromEntries(retptr, val2, val3, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return SparseLab.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Matrix of the heat in a plate of `width` × `height` cells.
     * @param {number} width
     * @param {number} height
     * @returns {SparseLab}
     */
    static plate(width, height) {
        const ret = wasm.sparselab_plate(width, height);
        return SparseLab.__wrap(ret);
    }
    /**
     * Place of each entry in the arrays of CSR or CSC: the next free one of its row or column.
     * @param {boolean} by_column
     * @returns {Uint32Array}
     */
    slots(by_column) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.sparselab_slots(retptr, this.__wbg_ptr, by_column);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Solves matrix · x = `right` with conjugate gradients. The matrix must be symmetric and
     * positive definite, as the one of the plate is.
     * @param {Float64Array | number[]} right
     * @returns {Float64Array}
     */
    solve(right) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const ptr0 = passArrayF64ToWasm0(right, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.sparselab_solve(retptr, this.__wbg_ptr, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v2 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v2;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Where each row starts in the arrays of CSR, or each column in those of CSC, and at the end
     * the count of all entries.
     * @param {boolean} by_column
     * @returns {Uint32Array}
     */
    starts(by_column) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.sparselab_starts(retptr, this.__wbg_ptr, by_column);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The product with a vector, step by step. Four numbers for each entry, in the order in which
     * the loop reaches it: its place in the arrays, its row, its column, and the sum of its row
     * after the step. `format` is coo, csr or csc.
     * @param {Float64Array | number[]} x
     * @param {string} format
     * @returns {Float64Array}
     */
    timesSteps(x, format) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passArrayF64ToWasm0(x, wasm.__wbindgen_export);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passStringToWasm0(format, wasm.__wbindgen_export, wasm.__wbindgen_export2);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 1, 1); }
                if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
                throw e;
            }
            wasm.sparselab_timesSteps(retptr, this.__wbg_ptr, ptr0, len0, ptr1, len1);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v3 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v3;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) SparseLab.prototype[Symbol.dispose] = SparseLab.prototype.free;

/**
 * Something to time. It prepares its numbers once, and `run` repeats the work.
 */
export class SpeedJob {
    static __wrap(ptr) {
        const obj = Object.create(SpeedJob.prototype);
        obj.__wbg_ptr = ptr;
        SpeedJobFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        SpeedJobFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_speedjob_free(ptr, 0);
    }
    /**
     * Memory of the numbers that the work reads and writes, in bytes.
     * @returns {number}
     */
    get bytes() {
        const ret = wasm.speedjob_bytes(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * The product of two n × n matrices with 32-bit numbers, on the processor.
     * @param {number} n
     * @returns {SpeedJob}
     */
    static product(n) {
        const ret = wasm.speedjob_product(n);
        return SpeedJob.__wrap(ret);
    }
    /**
     * Repeats the work.
     * @param {number} times
     * @returns {number}
     */
    run(times) {
        const ret = wasm.speedjob_run(this.__wbg_ptr, times);
        return ret;
    }
    /**
     * A loop over vectors with `n` numbers: add, scale or dot. `way` is "one" for one number at a
     * time, "plain" for the plain loop of the library, which the compiler may turn into lanes, or
     * "lanes" for the loop of the library with lanes.
     * @param {string} name
     * @param {number} n
     * @param {boolean} double
     * @param {string} way
     * @returns {SpeedJob}
     */
    static vector(name, n, double, way) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val3 = +n;
            const val4 = +double;
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passStringToWasm0(name, wasm.__wbindgen_export, wasm.__wbindgen_export2);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passStringToWasm0(way, wasm.__wbindgen_export, wasm.__wbindgen_export2);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 1, 1); }
                if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 1, 1); }
                throw e;
            }
            wasm.speedjob_vector(retptr, ptr0, len0, val3, val4, ptr1, len1);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return SpeedJob.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) SpeedJob.prototype[Symbol.dispose] = SpeedJob.prototype.free;

/**
 * The steps of a matrix product with groups of workers.
 */
export class TiledSteps {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        TiledStepsFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_tiledsteps_free(ptr, 0);
    }
    /**
     * Steps of each group.
     * @returns {number}
     */
    get count() {
        const ret = wasm.tiledsteps_count(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Multiplies A (m × k) and B (k × n), both column by column, with groups of `size` × `size`.
     * @param {number} m
     * @param {number} k
     * @param {number} n
     * @param {Float32Array | number[]} a
     * @param {Float32Array | number[]} b
     * @param {number} size
     */
    constructor(m, k, n, a, b, size) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val3 = +m;
            const val4 = +k;
            const val5 = +n;
            const val6 = +size;
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passArrayF32ToWasm0(a, wasm.__wbindgen_export);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passArrayF32ToWasm0(b, wasm.__wbindgen_export);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 4, 4); }
                if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 4, 4); }
                throw e;
            }
            wasm.tiledsteps_new(retptr, val3, val4, val5, ptr0, len0, ptr1, len1, val6);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            TiledStepsFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Two numbers: 0 for fetching, 1 for multiplying or 2 for writing, and the index in k.
     * @param {number} step
     * @returns {Uint32Array}
     */
    phase(step) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.tiledsteps_phase(retptr, this.__wbg_ptr, step);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The products of a step, column by column.
     * @param {number} step
     * @returns {Float32Array}
     */
    products(step) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.tiledsteps_products(retptr, this.__wbg_ptr, step);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Numbers that all workers together read from A and B.
     * @returns {number}
     */
    get reads() {
        const ret = wasm.tiledsteps_reads(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * The sums after a step, column by column.
     * @param {number} step
     * @returns {Float32Array}
     */
    sums(step) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.tiledsteps_sums(retptr, this.__wbg_ptr, step);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) TiledSteps.prototype[Symbol.dispose] = TiledSteps.prototype.free;

/**
 * Result of A*: path from start to goal, total distance, and predecessors.
 */
export class WasmAstarResult {
    static __wrap(ptr) {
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmastarresult_getPath(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmastarresult_getPredecessors(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayI32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmastarresult_pathTo(retptr, this.__wbg_ptr, target);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmbfsresult_getDepth(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmbfsresult_getOrder(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(a, WasmMatrix);
            wasm.wasmcholesky_new(retptr, a.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(b, WasmVector);
            wasm.wasmcholesky_solve(retptr, this.__wbg_ptr, b.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return WasmVector.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmCholesky.prototype[Symbol.dispose] = WasmCholesky.prototype.free;

/**
 * The steps of a Cholesky decomposition, column by column.
 */
export class WasmCholeskySteps {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmCholeskyStepsFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmcholeskysteps_free(ptr, 0);
    }
    /**
     * "start", "root", "divide", "subtract" or "stop".
     * @param {number} step
     * @returns {string}
     */
    action(step) {
        let deferred1_0;
        let deferred1_1;
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmcholeskysteps_action(retptr, this.__wbg_ptr, step);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            deferred1_0 = r0;
            deferred1_1 = r1;
            return getStringFromWasm0(r0, r1);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
            wasm.__wbindgen_export3(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * The column that a step works on.
     * @param {number} step
     * @returns {number}
     */
    column(step) {
        const ret = wasm.wasmcholeskysteps_column(this.__wbg_ptr, step);
        return ret >>> 0;
    }
    /**
     * A direction in which xᵀAx is not positive, if the decomposition stopped.
     * @returns {Float64Array | undefined}
     */
    downhill() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmcholeskysteps_downhill(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            let v1;
            if (r0 !== 0) {
                v1 = getArrayF64FromWasm0(r0, r1).slice();
                wasm.__wbindgen_export3(r0, r1 * 8, 8);
            }
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * L as far as it is known after a step.
     * @param {number} step
     * @returns {Float64Array}
     */
    l(step) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmcholeskysteps_l(retptr, this.__wbg_ptr, step);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Number of steps, with the start.
     * @returns {number}
     */
    get length() {
        const ret = wasm.wasmcholeskysteps_length(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Decomposes the symmetric n × n matrix `a`.
     * @param {number} n
     * @param {Float64Array | number[]} a
     */
    constructor(n, a) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +n;
            const ptr0 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmcholeskysteps_new(retptr, val2, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmCholeskyStepsFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * What is left of A after a step.
     * @param {number} step
     * @returns {Float64Array}
     */
    rest(step) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmcholeskysteps_rest(retptr, this.__wbg_ptr, step);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Solves A x = b. Returns y of L y = b and then x, or nothing if the decomposition stopped.
     * @param {Float64Array | number[]} b
     * @returns {Float64Array | undefined}
     */
    solve(b) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const ptr0 = passArrayF64ToWasm0(b, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmcholeskysteps_solve(retptr, this.__wbg_ptr, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            let v2;
            if (r0 !== 0) {
                v2 = getArrayF64FromWasm0(r0, r1).slice();
                wasm.__wbindgen_export3(r0, r1 * 8, 8);
            }
            return v2;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmCholeskySteps.prototype[Symbol.dispose] = WasmCholeskySteps.prototype.free;

/**
 * A cloud of points with its principal components.
 */
export class WasmCloud {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmCloudFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmcloud_free(ptr, 0);
    }
    /**
     * One component after the other, each with length 1.
     * @returns {Float64Array}
     */
    components() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmcloud_components(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The middle of the cloud.
     * @returns {Float64Array}
     */
    mean() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmcloud_mean(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * `size` is the count of numbers for each point.
     * @param {Float64Array | number[]} points
     * @param {number} size
     */
    constructor(points, size) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +size;
            const ptr0 = passArrayF64ToWasm0(points, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmcloud_new(retptr, ptr0, len0, val2);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmCloudFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The variance along any direction.
     * @param {Float64Array | number[]} direction
     * @returns {number}
     */
    spreadAlong(direction) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const ptr0 = passArrayF64ToWasm0(direction, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmcloud_spreadAlong(retptr, this.__wbg_ptr, ptr0, len0);
            var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            return r0;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The variance along each component.
     * @returns {Float64Array}
     */
    spreads() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmcloud_spreads(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmCloud.prototype[Symbol.dispose] = WasmCloud.prototype.free;

/**
 * A graph coloring, node by node.
 */
export class WasmColoringSteps {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmColoringStepsFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmcoloringsteps_free(ptr, 0);
    }
    /**
     * The color that it gets.
     * @returns {Uint32Array}
     */
    colors() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmcoloringsteps_colors(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The colors of its neighbors.
     * @param {number} i
     * @returns {Uint32Array}
     */
    forbidden(i) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmcoloringsteps_forbidden(retptr, this.__wbg_ptr, i);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * `pairs` has two nodes for each edge, and `order` has all nodes in the order in which the greedy
     * coloring takes them. With `dsatur`, the algorithm chooses the order.
     * @param {Uint32Array | number[]} pairs
     * @param {Uint32Array | number[]} order
     * @param {boolean} dsatur
     */
    constructor(pairs, order, dsatur) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val3 = +dsatur;
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passArray32ToWasm0(pairs, wasm.__wbindgen_export);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passArray32ToWasm0(order, wasm.__wbindgen_export);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 4, 4); }
                if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 4, 4); }
                throw e;
            }
            wasm.wasmcoloringsteps_new(retptr, ptr0, len0, ptr1, len1, val3);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmColoringStepsFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The node that each step colors.
     * @returns {Uint32Array}
     */
    nodes() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmcoloringsteps_nodes(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * How many different colors each node saw around it before a step. Only for `DSatur`.
     * @param {number} i
     * @returns {Uint32Array}
     */
    saturation(i) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmcoloringsteps_saturation(retptr, this.__wbg_ptr, i);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmColoringSteps.prototype[Symbol.dispose] = WasmColoringSteps.prototype.free;

/**
 * Result of D* Lite: path from start to goal and total distance.
 */
export class WasmDStarLiteResult {
    static __wrap(ptr) {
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
        const ret = wasm.wasmdstarliteresult_getDist(this.__wbg_ptr);
        return ret;
    }
    /**
     * Path from start to goal (empty if no path). Includes both start and goal.
     * @returns {Uint32Array}
     */
    getPath() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdstarliteresult_getPath(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmDStarLiteResult.prototype[Symbol.dispose] = WasmDStarLiteResult.prototype.free;

/**
 * Damped least squares, min ‖Ax − b‖² + λ²‖x‖², with the numbers on the way.
 */
export class WasmDampedSteps {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmDampedStepsFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmdampedsteps_free(ptr, 0);
    }
    /**
     * AAᵀ + λ²I.
     * @returns {Float64Array}
     */
    damped() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdampedsteps_damped(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * ‖Ax − b‖.
     * @returns {number}
     */
    get error() {
        const ret = wasm.wasmdampedsteps_error(this.__wbg_ptr);
        return ret;
    }
    /**
     * Solves with the damping `lambda`. Without damping, it can fail for a singular matrix.
     * @param {number} rows
     * @param {number} cols
     * @param {Float64Array | number[]} a
     * @param {Float64Array | number[]} b
     * @param {number} lambda
     */
    constructor(rows, cols, a, b, lambda) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val3 = +rows;
            const val4 = +cols;
            const val5 = +lambda;
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passArrayF64ToWasm0(b, wasm.__wbindgen_export);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
                if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
                throw e;
            }
            wasm.wasmdampedsteps_new(retptr, val3, val4, ptr0, len0, ptr1, len1, val5);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmDampedStepsFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * ‖x‖.
     * @returns {number}
     */
    get size() {
        const ret = wasm.wasmdampedsteps_size(this.__wbg_ptr);
        return ret;
    }
    /**
     * AAᵀ.
     * @returns {Float64Array}
     */
    square() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdampedsteps_square(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The answer x = Aᵀy.
     * @returns {Float64Array}
     */
    x() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdampedsteps_x(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The solution of (AAᵀ + λ²I) y = b.
     * @returns {Float64Array}
     */
    y() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdampedsteps_y(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmDampedSteps.prototype[Symbol.dispose] = WasmDampedSteps.prototype.free;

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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdbscan_getLabels(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(data, WasmMatrix);
            wasm.wasmdbscan_new(retptr, data.__wbg_ptr, eps, min_pts);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmDbscanFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmDbscan.prototype[Symbol.dispose] = WasmDbscan.prototype.free;

/**
 * DBSCAN for points in the plane, with its steps.
 */
export class WasmDbscanSteps {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmDbscanStepsFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmdbscansteps_free(ptr, 0);
    }
    /**
     * How many points are in each circle.
     * @returns {Uint32Array}
     */
    counts() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdbscansteps_counts(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * How many points a circle around each corner of a grid has. `edge` is the size of a cell.
     * @param {Float64Array | number[]} area
     * @param {number} columns
     * @param {number} rows
     * @param {number} edge
     * @returns {Float32Array}
     */
    density(area, columns, rows, edge) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +columns;
            const val3 = +rows;
            const val4 = +edge;
            const ptr0 = passArrayF64ToWasm0(area, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmdbscansteps_density(retptr, this.__wbg_ptr, ptr0, len0, val2, val3, val4);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v5 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v5;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The group of each point, or -1 for noise.
     * @returns {Int32Array}
     */
    labels() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdbscansteps_labels(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayI32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Number of steps in which a group grows.
     * @returns {number}
     */
    get length() {
        const ret = wasm.wasmdbscansteps_length(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * The points in the circle around point `i`, with itself.
     * @param {number} i
     * @returns {Uint32Array}
     */
    neighbors(i) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdbscansteps_neighbors(retptr, this.__wbg_ptr, i);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * @param {Float64Array | number[]} points
     * @param {number} eps
     * @param {number} min_pts
     */
    constructor(points, eps, min_pts) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +eps;
            const val3 = +min_pts;
            const ptr0 = passArrayF64ToWasm0(points, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmdbscansteps_new(retptr, ptr0, len0, val2, val3);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmDbscanStepsFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The core point of a step, its group, and the points that it reaches first.
     * @param {number} k
     * @returns {Uint32Array}
     */
    step(k) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdbscansteps_step(retptr, this.__wbg_ptr, k);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmDbscanSteps.prototype[Symbol.dispose] = WasmDbscanSteps.prototype.free;

/**
 * Result of Dijkstra: distances and predecessors.
 */
export class WasmDijkstraResult {
    static __wrap(ptr) {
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdijkstraresult_getDistances(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdijkstraresult_getPredecessors(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayI32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdijkstraresult_pathTo(retptr, this.__wbg_ptr, target);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmDijkstraResult.prototype[Symbol.dispose] = WasmDijkstraResult.prototype.free;

/**
 * A search with Dijkstra's algorithm, node by node.
 */
export class WasmDijkstraSteps {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmDijkstraStepsFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmdijkstrasteps_free(ptr, 0);
    }
    /**
     * The node before each node on its way, or −1.
     * @param {number} i
     * @returns {Int32Array}
     */
    before(i) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdijkstrasteps_before(retptr, this.__wbg_ptr, i);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v1 = getArrayI32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The distances after a step.
     * @param {number} i
     * @returns {Float64Array}
     */
    distances(i) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdijkstrasteps_distances(retptr, this.__wbg_ptr, i);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * `roads` has two nodes and a length for each road, and `lanes` is 2 for roads in both directions.
     * Lengths below 0 are allowed, and the search stops after many steps if it would never end.
     * @param {number} nodes
     * @param {Float64Array | number[]} roads
     * @param {number} lanes
     * @param {number} start
     */
    constructor(nodes, roads, lanes, start) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +nodes;
            const val3 = +lanes;
            const val4 = +start;
            const ptr0 = passArrayF64ToWasm0(roads, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmdijkstrasteps_new(retptr, val2, ptr0, len0, val3, val4);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmDijkstraStepsFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The node that each step takes out of the list.
     * @returns {Uint32Array}
     */
    nodes() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdijkstrasteps_nodes(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The nodes in the list after a step, nearest first.
     * @param {number} i
     * @returns {Uint32Array}
     */
    waiting(i) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdijkstrasteps_waiting(retptr, this.__wbg_ptr, i);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmDijkstraSteps.prototype[Symbol.dispose] = WasmDijkstraSteps.prototype.free;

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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(a, WasmVector);
            _assertClass(b, WasmVector);
            wasm.wasmdistance_chebyshev(retptr, a.__wbg_ptr, b.__wbg_ptr);
            var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(a, WasmVector);
            _assertClass(b, WasmVector);
            wasm.wasmdistance_cosineDistance(retptr, a.__wbg_ptr, b.__wbg_ptr);
            var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(a, WasmVector);
            _assertClass(b, WasmVector);
            wasm.wasmdistance_cosineSimilarity(retptr, a.__wbg_ptr, b.__wbg_ptr);
            var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(a, WasmVector);
            _assertClass(b, WasmVector);
            wasm.wasmdistance_manhattan(retptr, a.__wbg_ptr, b.__wbg_ptr);
            var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(a, WasmVector);
            _assertClass(b, WasmVector);
            wasm.wasmdistance_minkowski(retptr, a.__wbg_ptr, b.__wbg_ptr, p);
            var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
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
     * @param {Float32Array | number[]} data
     * @returns {WasmDualQuat}
     */
    static fromArray(data) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const ptr0 = passArrayF32ToWasm0(data, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmdualquat_fromArray(retptr, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return WasmDualQuat.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Build from rotation quaternion (4 components w,x,y,z) and translation (3 components x,y,z).
     * @param {Float32Array | number[]} quat
     * @param {Float32Array | number[]} t
     * @returns {WasmDualQuat}
     */
    static fromRotationAndTranslation(quat, t) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passArrayF32ToWasm0(quat, wasm.__wbindgen_export);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passArrayF32ToWasm0(t, wasm.__wbindgen_export);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 4, 4); }
                if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 4, 4); }
                throw e;
            }
            wasm.wasmdualquat_fromRotationAndTranslation(retptr, ptr0, len0, ptr1, len1);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdualquat_toArray(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmdualquat_transformPoint(retptr, this.__wbg_ptr, x, y, z);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmDualQuat.prototype[Symbol.dispose] = WasmDualQuat.prototype.free;

/**
 * A curve with two numbers a and b that has to go through points.
 */
export class WasmFit {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmFitFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmfit_free(ptr, 0);
    }
    /**
     * Heights of the curve at `count` places from `from` to `to`.
     * @param {number} a
     * @param {number} b
     * @param {number} from
     * @param {number} to
     * @param {number} count
     * @returns {Float64Array}
     */
    curve(a, b, from, to, count) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmfit_curve(retptr, this.__wbg_ptr, a, b, from, to, count);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * `fading`, `filling` or `wave`, and the points as pairs of t and height.
     * @param {string} curve
     * @param {Float64Array | number[]} points
     */
    constructor(curve, points) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passStringToWasm0(curve, wasm.__wbindgen_export, wasm.__wbindgen_export2);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passArrayF64ToWasm0(points, wasm.__wbindgen_export);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
                if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 1, 1); }
                throw e;
            }
            wasm.wasmfit_new(retptr, ptr0, len0, ptr1, len1);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmFitFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * A picture of that sum, from 0 to 1, with a from left to right and b from below to above. It is
     * flat where the sum is far above the one of a curve that is 0 everywhere.
     * @param {Float64Array | number[]} area
     * @param {number} columns
     * @param {number} rows
     * @returns {Float32Array}
     */
    picture(area, columns, rows) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +columns;
            const val3 = +rows;
            const ptr0 = passArrayF64ToWasm0(area, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmfit_picture(retptr, this.__wbg_ptr, ptr0, len0, val2, val3);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v4 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v4;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The first step for each damping: its two numbers and the sum of squares behind it.
     * @param {number} a
     * @param {number} b
     * @param {Float64Array | number[]} dampings
     * @returns {Float64Array}
     */
    stepsFor(a, b, dampings) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +a;
            const val3 = +b;
            const ptr0 = passArrayF64ToWasm0(dampings, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmfit_stepsFor(retptr, this.__wbg_ptr, val2, val3, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v4 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v4;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Sum of the squared distances between the curve and the points.
     * @param {number} a
     * @param {number} b
     * @returns {number}
     */
    sumOfSquares(a, b) {
        const ret = wasm.wasmfit_sumOfSquares(this.__wbg_ptr, a, b);
        return ret;
    }
    /**
     * The tries of Levenberg-Marquardt. Each one has a and b, the sum of squares, the damping, the step
     * for a and b, and the sum of squares behind the step. It is taken if this is smaller.
     * @param {number} a
     * @param {number} b
     * @param {number} damping
     * @param {number} count
     * @returns {Float64Array}
     */
    tries(a, b, damping, count) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmfit_tries(retptr, this.__wbg_ptr, a, b, damping, count);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmFit.prototype[Symbol.dispose] = WasmFit.prototype.free;

/**
 * Directed weighted graph for pathfinding (Dijkstra, A*).
 */
export class WasmGraph {
    static __wrap(ptr) {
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
     * Add an undirected edge between `u` and `v` with weight `w`.
     * @param {number} u
     * @param {number} v
     * @param {number} w
     */
    addEdgeUndirected(u, v, w) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmgraph_addEdgeUndirected(retptr, this.__wbg_ptr, u, v, w);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            if (r1) {
                throw takeFromExternrefTable0(r0);
            }
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Add a directed edge from `u` to `v` with weight `w`.
     * @param {number} u
     * @param {number} v
     * @param {number} w
     */
    addEdge(u, v, w) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmgraph_addEdge(retptr, this.__wbg_ptr, u, v, w);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            if (r1) {
                throw takeFromExternrefTable0(r0);
            }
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmgraph_astarGrid(retptr, this.__wbg_ptr, _rows, cols, start, goal);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(coords, WasmMatrix);
            wasm.wasmgraph_astarWithCoords(retptr, this.__wbg_ptr, start, goal, coords.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return WasmAstarResult.__wrap(r0);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmgraph_astar(retptr, this.__wbg_ptr, start, goal);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmgraph_bfs(retptr, this.__wbg_ptr, source);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmgraph_dfsPostorder(retptr, this.__wbg_ptr, source);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmgraph_dfsPreorder(retptr, this.__wbg_ptr, source);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmgraph_dijkstra(retptr, this.__wbg_ptr, source);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmgraph_dsaturColoring(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmgraph_dstarLite(retptr, this.__wbg_ptr, start, goal);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return WasmDStarLiteResult.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Build a graph from a flat edge list: `[u0, v0, w0, u1, v1, w1, ...]` (u→v with weight w).
     * @param {number} n
     * @param {Float64Array | number[]} edges
     * @returns {WasmGraph}
     */
    static fromEdges(n, edges) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +n;
            const ptr0 = passArrayF64ToWasm0(edges, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmgraph_fromEdges(retptr, val2, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
     * @param {Float64Array | number[]} weights
     * @returns {WasmGraph}
     */
    static fromGrid2dEdgeWeights(rows, cols, weights) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +rows;
            const val3 = +cols;
            const ptr0 = passArrayF64ToWasm0(weights, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmgraph_fromGrid2dEdgeWeights(retptr, val2, val3, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmgraph_fromGrid2d(retptr, rows, cols);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmgraph_greedyVertexColoring(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmgraph_isBipartite(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            let v1;
            if (r0 !== 0) {
                v1 = getArrayU32FromWasm0(r0, r1).slice();
                wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
        this.__wbg_ptr = ret;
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
 * A height map that a page draws and paints on.
 */
export class WasmHeightMap {
    static __wrap(ptr) {
        const obj = Object.create(WasmHeightMap.prototype);
        obj.__wbg_ptr = ptr;
        WasmHeightMapFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmHeightMapFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmheightmap_free(ptr, 0);
    }
    /**
     * Red, green and blue for each corner: `land`, `viridis`, or `height` for `heightToRgb`.
     * @param {string} palette
     * @returns {Uint8Array}
     */
    colors(palette) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const ptr0 = passStringToWasm0(palette, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmheightmap_colors(retptr, this.__wbg_ptr, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v2 = getArrayU8FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 1, 1);
            return v2;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Lines of equal height at `count` heights between 0 and 1, in pieces with x and y of both ends.
     * @param {number} count
     * @returns {Float32Array}
     */
    contours(count) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmheightmap_contours(retptr, this.__wbg_ptr, count);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * A small map from its heights, row by row.
     * @param {number} columns
     * @param {number} spacing
     * @param {Float64Array | number[]} heights
     * @returns {WasmHeightMap}
     */
    static from(columns, spacing, heights) {
        const val2 = +columns;
        const val3 = +spacing;
        const ptr0 = passArrayF64ToWasm0(heights, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.wasmheightmap_from(val2, val3, ptr0, len0);
        return WasmHeightMap.__wrap(ret);
    }
    /**
     * All heights, row by row.
     * @returns {Float32Array}
     */
    heights() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmheightmap_heights(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The light at each corner, from 0 to 1.
     * @param {number} x
     * @param {number} y
     * @param {number} z
     * @returns {Float32Array}
     */
    light(x, y, z) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmheightmap_light(retptr, this.__wbg_ptr, x, y, z);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Heights from 0 to 1 over a rectangle: `hills`, `waves`, `cliff` or `flat`. The grid has at most
     * 200 × 200 corners.
     * @param {string} kind
     * @param {number} columns
     * @param {number} rows
     * @param {number} width
     */
    constructor(kind, columns, rows, width) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +columns;
            const val3 = +rows;
            const val4 = +width;
            const ptr0 = passStringToWasm0(kind, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmheightmap_new(retptr, ptr0, len0, val2, val3, val4);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmHeightMapFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The direction that points away from the ground, for each corner.
     * @returns {Float32Array}
     */
    normals() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmheightmap_normals(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Paints with a soft brush.
     * @param {number} x
     * @param {number} y
     * @param {number} radius
     * @param {number} amount
     */
    raise(x, y, radius, amount) {
        wasm.wasmheightmap_raise(this.__wbg_ptr, x, y, radius, amount);
    }
    /**
     * Three corners for each triangle.
     * @returns {Uint32Array}
     */
    triangles() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmheightmap_triangles(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmHeightMap.prototype[Symbol.dispose] = WasmHeightMap.prototype.free;

/**
 * The steps of a QR decomposition with Householder mirrors.
 */
export class WasmHouseholderSteps {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmHouseholderStepsFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmhouseholdersteps_free(ptr, 0);
    }
    /**
     * The right side b after so many mirrors.
     * @param {number} mirrors
     * @returns {Float64Array}
     */
    c(mirrors) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmhouseholdersteps_c(retptr, this.__wbg_ptr, mirrors);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The distance that is left for the best x.
     * @returns {number}
     */
    distance() {
        const ret = wasm.wasmhouseholdersteps_distance(this.__wbg_ptr);
        return ret;
    }
    /**
     * Number of mirrors.
     * @returns {number}
     */
    get length() {
        const ret = wasm.wasmhouseholdersteps_length(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Decomposes the matrix `a` and applies the same mirrors to `b`.
     * @param {number} rows
     * @param {number} cols
     * @param {Float64Array | number[]} a
     * @param {Float64Array | number[]} b
     */
    constructor(rows, cols, a, b) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val3 = +rows;
            const val4 = +cols;
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passArrayF64ToWasm0(b, wasm.__wbindgen_export);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
                if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
                throw e;
            }
            wasm.wasmhouseholdersteps_new(retptr, val3, val4, ptr0, len0, ptr1, len1);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmHouseholderStepsFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Unit vector at a right angle to a mirror, or zeros if no mirror is needed.
     * @param {number} mirror
     * @returns {Float64Array}
     */
    normal(mirror) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmhouseholdersteps_normal(retptr, this.__wbg_ptr, mirror);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The product of so many mirrors. After the last one it is Q.
     * @param {number} mirrors
     * @returns {Float64Array}
     */
    q(mirrors) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmhouseholdersteps_q(retptr, this.__wbg_ptr, mirrors);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The matrix after so many mirrors. After the last one it is R.
     * @param {number} mirrors
     * @returns {Float64Array}
     */
    r(mirrors) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmhouseholdersteps_r(retptr, this.__wbg_ptr, mirrors);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The best x, or nothing if a column is a combination of the others.
     * @returns {Float64Array | undefined}
     */
    solve() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmhouseholdersteps_solve(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            let v1;
            if (r0 !== 0) {
                v1 = getArrayF64FromWasm0(r0, r1).slice();
                wasm.__wbindgen_export3(r0, r1 * 8, 8);
            }
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The entry on the diagonal of R that a mirror makes.
     * @param {number} mirror
     * @returns {number}
     */
    target(mirror) {
        const ret = wasm.wasmhouseholdersteps_target(this.__wbg_ptr, mirror);
        return ret;
    }
}
if (Symbol.dispose) WasmHouseholderSteps.prototype[Symbol.dispose] = WasmHouseholderSteps.prototype.free;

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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmkmeans_getLabels(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
        const ret = wasm.wasmkmeans_nClusters(this.__wbg_ptr);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(data, WasmMatrix);
            wasm.wasmkmeans_new(retptr, data.__wbg_ptr, k, max_iters);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmKmeansFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmKmeans.prototype[Symbol.dispose] = WasmKmeans.prototype.free;

/**
 * The ground that a search walks on.
 */
export class WasmLandscape {
    static __wrap(ptr) {
        const obj = Object.create(WasmLandscape.prototype);
        obj.__wbg_ptr = ptr;
        WasmLandscapeFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmLandscapeFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmlandscape_free(ptr, 0);
    }
    /**
     * The height at a place and the slope there.
     * @param {number} x
     * @param {number} y
     * @returns {Float64Array}
     */
    at(x, y) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmlandscape_at(retptr, this.__wbg_ptr, x, y);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * A stretched and turned bowl, with its lowest place at (x, y).
     * @param {number} stretch
     * @param {number} tilt
     * @param {number} x
     * @param {number} y
     * @returns {WasmLandscape}
     */
    static bowl(stretch, tilt, x, y) {
        const ret = wasm.wasmlandscape_bowl(stretch, tilt, x, y);
        return WasmLandscape.__wrap(ret);
    }
    /**
     * Heights along a line: `count` places from (x, y) to (x + dx, y + dy).
     * @param {number} x
     * @param {number} y
     * @param {number} dx
     * @param {number} dy
     * @param {number} count
     * @returns {Float64Array}
     */
    cut(x, y, dx, dy, count) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmlandscape_cut(retptr, this.__wbg_ptr, x, y, dx, dy, count);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The places of a gradient descent, each with x, y and height. With one try, every step has the
     * first length.
     * @param {number} x
     * @param {number} y
     * @param {number} promise
     * @param {number} shrink
     * @param {number} first
     * @param {number} tries
     * @param {number} steps
     * @returns {Float64Array}
     */
    descend(x, y, promise, shrink, first, tries, steps) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmlandscape_descend(retptr, this.__wbg_ptr, x, y, promise, shrink, first, tries, steps);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The steps of L-BFGS-B in a box. Each one has x, y, the height, the slope, the direction, the
     * length, and for both variables whether a side of the box holds it (1) or not (0). The last one is
     * the end, without a direction.
     * @param {number} x
     * @param {number} y
     * @param {Float64Array | number[]} low
     * @param {Float64Array | number[]} high
     * @returns {Float64Array}
     */
    inBox(x, y, low, high) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val3 = +x;
            const val4 = +y;
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passArrayF64ToWasm0(low, wasm.__wbindgen_export);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passArrayF64ToWasm0(high, wasm.__wbindgen_export);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
                if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
                throw e;
            }
            wasm.wasmlandscape_inBox(retptr, this.__wbg_ptr, val3, val4, ptr0, len0, ptr1, len1);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v5 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v5;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The tries of a backtracking line search, each with its length and its height. The last one is the
     * length that it returns.
     * @param {number} x
     * @param {number} y
     * @param {number} dx
     * @param {number} dy
     * @param {number} promise
     * @param {number} shrink
     * @param {number} first
     * @param {number} tries
     * @returns {Float64Array}
     */
    lineSearch(x, y, dx, dy, promise, shrink, first, tries) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmlandscape_lineSearch(retptr, this.__wbg_ptr, x, y, dx, dy, promise, shrink, first, tries);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * `banana`, `hills`, `four` or `eggs`.
     * @param {string} name
     */
    constructor(name) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const ptr0 = passStringToWasm0(name, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmlandscape_new(retptr, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmLandscapeFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * A picture of the heights, from 0 to 1.
     * @param {Float64Array | number[]} area
     * @param {number} columns
     * @param {number} rows
     * @returns {Float32Array}
     */
    picture(area, columns, rows) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +columns;
            const val3 = +rows;
            const ptr0 = passArrayF64ToWasm0(area, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmlandscape_picture(retptr, this.__wbg_ptr, ptr0, len0, val2, val3);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v4 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v4;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmLandscape.prototype[Symbol.dispose] = WasmLandscape.prototype.free;

/**
 * A picture as a sum of layers: the singular values and vectors of its matrix of gray values.
 */
export class WasmLayers {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmLayersFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmlayers_free(ptr, 0);
    }
    /**
     * Decomposes a picture of `rows` × `cols` gray values.
     * @param {number} rows
     * @param {number} cols
     * @param {Float64Array | number[]} picture
     */
    constructor(rows, cols, picture) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +rows;
            const val3 = +cols;
            const ptr0 = passArrayF64ToWasm0(picture, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmlayers_new(retptr, val2, val3, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmLayersFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The singular values, the largest first.
     * @returns {Float64Array}
     */
    sigma() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmlayers_sigma(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The sum of the first `count` layers.
     * @param {number} count
     * @returns {Float64Array}
     */
    sum(count) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmlayers_sum(retptr, this.__wbg_ptr, count);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmLayers.prototype[Symbol.dispose] = WasmLayers.prototype.free;

/**
 * Result of L-BFGS-B: best position, cost, and iterations.
 */
export class WasmLbfgsbResult {
    static __wrap(ptr) {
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
        const ret = wasm.wasmlbfgsbresult_getBestCost(this.__wbg_ptr);
        return ret;
    }
    /**
     * Best position found (within bounds).
     * @returns {Float64Array}
     */
    getBestPosition() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmlbfgsbresult_getBestPosition(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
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
        const ret = wasm.wasmlbfgsbresult_getIterations(this.__wbg_ptr);
        return ret >>> 0;
    }
}
if (Symbol.dispose) WasmLbfgsbResult.prototype[Symbol.dispose] = WasmLbfgsbResult.prototype.free;

/**
 * Result of Levenberg-Marquardt.
 */
export class WasmLmResult {
    static __wrap(ptr) {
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmlmresult_getBestPosition(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * @returns {number}
     */
    getIterations() {
        const ret = wasm.wasmlmresult_getIterations(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * @returns {number}
     */
    getResidualNormSq() {
        const ret = wasm.wasmlmresult_getResidualNormSq(this.__wbg_ptr);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(a, WasmMatrix);
            wasm.wasmlu_new(retptr, a.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(b, WasmVector);
            wasm.wasmlu_solve(retptr, this.__wbg_ptr, b.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(other, WasmMatrix);
            wasm.wasmmatrix_add(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
        const ret = wasm.wasmmatrix_cols(this.__wbg_ptr);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(b, WasmVector);
            wasm.wasmmatrix_dampedLeastSquares(retptr, this.__wbg_ptr, b.__wbg_ptr, lambda_sq);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
     * @param {Float64Array | number[]} data
     * @returns {WasmMatrix}
     */
    static fromArray(rows, cols, data) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +rows;
            const val3 = +cols;
            const ptr0 = passArrayF64ToWasm0(data, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmmatrix_fromArray(retptr, val2, val3, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
     * Matrix-vector multiplication.
     * @param {WasmVector} v
     * @returns {WasmVector}
     */
    mulVector(v) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(v, WasmVector);
            wasm.wasmmatrix_mulVector(retptr, this.__wbg_ptr, v.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return WasmVector.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Matrix multiplication.
     * @param {WasmMatrix} other
     * @returns {WasmMatrix}
     */
    mul(other) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(other, WasmMatrix);
            wasm.wasmmatrix_mul(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return WasmMatrix.__wrap(r0);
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
        this.__wbg_ptr = ret;
        WasmMatrixFinalization.register(this, this.__wbg_ptr, this);
        return this;
    }
    /**
     * Get the number of rows.
     * @returns {number}
     */
    get rows() {
        const ret = wasm.wasmmatrix_rows(this.__wbg_ptr);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(b, WasmVector);
            wasm.wasmmatrix_solve(retptr, this.__wbg_ptr, b.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(other, WasmMatrix);
            wasm.wasmmatrix_sub(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return WasmMatrix.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Async economical SVD. Returns a Promise that resolves to U, V, and sigma. Runs the same
     * CPU SVD; use for loading states. For very large matrices, run sync svdEcon() in a Web Worker.
     * @returns {Promise<any>}
     */
    svdEconAsync() {
        const ret = wasm.wasmmatrix_svdEconAsync(this.__wbg_ptr);
        return ret;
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
     * Return data as a flat Float64Array (column-major).
     * @returns {Float64Array}
     */
    toArray() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmmatrix_toArray(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(other, WasmMatrix32);
            wasm.wasmmatrix32_add(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
     * @param {Float32Array | number[]} data
     * @returns {WasmMatrix32}
     */
    static fromArray(rows, cols, data) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +rows;
            const val3 = +cols;
            const ptr0 = passArrayF32ToWasm0(data, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmmatrix32_fromArray(retptr, val2, val3, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmmatrix32_inverse(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return WasmMatrix32.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Like `matmulF32Cpu`. Calls `progressCallback` with the share that is done, from 0 to 1.
     * @param {WasmMatrix32} other
     * @param {Function} progress_callback
     * @returns {WasmMatrix32}
     */
    matmulF32CpuWithProgress(other, progress_callback) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(other, WasmMatrix32);
            wasm.wasmmatrix32_matmulF32CpuWithProgress(retptr, this.__wbg_ptr, other.__wbg_ptr, progress_callback);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return WasmMatrix32.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Matrix multiplication that never uses the GPU, for a fair comparison of both.
     * @param {WasmMatrix32} other
     * @returns {WasmMatrix32}
     */
    matmulF32Cpu(other) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(other, WasmMatrix32);
            wasm.wasmmatrix32_matmulF32Cpu(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return WasmMatrix32.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Matrix-vector product y = A × x. x must have length cols(); returns vector of length rows().
     * @param {Float32Array | number[]} x
     * @returns {Float32Array}
     */
    mulVectorF32(x) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const ptr0 = passArrayF32ToWasm0(x, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmmatrix32_mulVectorF32(retptr, this.__wbg_ptr, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v2 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v2;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Matrix multiplication.
     * @param {WasmMatrix32} other
     * @returns {WasmMatrix32}
     */
    mul(other) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(other, WasmMatrix32);
            wasm.wasmmatrix32_mul(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return WasmMatrix32.__wrap(r0);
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
        this.__wbg_ptr = ret;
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmmatrix32_toArray(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmmatrix32_transformPoint(retptr, this.__wbg_ptr, x, y, z);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v1 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmmatrix32_transformVector(retptr, this.__wbg_ptr, x, y, z);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v1 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
 * A Monte Carlo run that goes on whenever the page asks for it.
 */
export class WasmMonteCarlo {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmMonteCarloFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmmontecarlo_free(ptr, 0);
    }
    /**
     * `ball` counts points in a disk (2 dimensions) or a ball (3). `hill`, `waves` and `peak` are
     * functions of one or two numbers.
     * @param {string} kind
     * @param {number} dimensions
     * @param {number} seed
     */
    constructor(kind, dimensions, seed) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +dimensions;
            const val3 = +seed;
            const ptr0 = passStringToWasm0(kind, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmmontecarlo_new(retptr, ptr0, len0, val2, val3);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmMonteCarloFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The number of points, the average value, the estimate and its standard error.
     * @returns {Float64Array}
     */
    numbers() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmmontecarlo_numbers(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Adds `count` points. Returns the last `keep` of them, each with its coordinates and its value.
     * @param {number} count
     * @param {number} keep
     * @returns {Float64Array}
     */
    throw(count, keep) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmmontecarlo_throw(retptr, this.__wbg_ptr, count, keep);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * What the estimate should be.
     * @returns {number}
     */
    get truth() {
        const ret = wasm.wasmmontecarlo_truth(this.__wbg_ptr);
        return ret;
    }
}
if (Symbol.dispose) WasmMonteCarlo.prototype[Symbol.dispose] = WasmMonteCarlo.prototype.free;

/**
 * ODE result: t and y arrays.
 */
export class WasmOdeResult {
    static __wrap(ptr) {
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmoderesult_getT(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmoderesult_getYAt(retptr, this.__wbg_ptr, i);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            let v1;
            if (r0 !== 0) {
                v1 = getArrayF64FromWasm0(r0, r1).slice();
                wasm.__wbindgen_export3(r0, r1 * 8, 8);
            }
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmoderesult_getY(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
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
        this.__wbg_ptr = ret;
        WasmPcaFinalization.register(this, this.__wbg_ptr, this);
        return this;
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
        return ret;
    }
    /**
     * Project data onto principal components. Returns projected matrix (samples × components).
     * @param {WasmMatrix} data
     * @returns {WasmMatrix}
     */
    transform(data) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(data, WasmMatrix);
            wasm.wasmpca_transform(retptr, this.__wbg_ptr, data.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return WasmMatrix.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmPca.prototype[Symbol.dispose] = WasmPca.prototype.free;

/**
 * Perlin noise whose arrows can be turned.
 */
export class WasmPerlin {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmPerlinFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmperlin_free(ptr, 0);
    }
    /**
     * The arrow at a corner of the grid.
     * @param {number} column
     * @param {number} row
     * @returns {Float64Array}
     */
    arrow(column, row) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmperlin_arrow(retptr, this.__wbg_ptr, column, row);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Starts with the arrows of `perlin2d`.
     */
    constructor() {
        const ret = wasm.wasmperlin_new();
        this.__wbg_ptr = ret;
        WasmPerlinFinalization.register(this, this.__wbg_ptr, this);
        return this;
    }
    /**
     * The noise in the middle of each cell of a picture, row by row from the top.
     * @param {Float64Array | number[]} area
     * @param {number} columns
     * @param {number} rows
     * @returns {Float32Array}
     */
    picture(area, columns, rows) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +columns;
            const val3 = +rows;
            const ptr0 = passArrayF64ToWasm0(area, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmperlin_picture(retptr, this.__wbg_ptr, ptr0, len0, val2, val3);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v4 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v4;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The numbers of `PerlinSteps` without the arrows: cell, place, products, blend, sides and value.
     * @param {number} x
     * @param {number} y
     * @returns {Float64Array}
     */
    steps(x, y) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmperlin_steps(retptr, this.__wbg_ptr, x, y);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Gives a corner another arrow.
     * @param {number} column
     * @param {number} row
     * @param {number} x
     * @param {number} y
     */
    turn(column, row, x, y) {
        wasm.wasmperlin_turn(this.__wbg_ptr, column, row, x, y);
    }
}
if (Symbol.dispose) WasmPerlin.prototype[Symbol.dispose] = WasmPerlin.prototype.free;

/**
 * Result of PSO: best position, cost, and iterations.
 */
export class WasmPsoResult {
    static __wrap(ptr) {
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
        const ret = wasm.wasmpsoresult_getBestCost(this.__wbg_ptr);
        return ret;
    }
    /**
     * Best position found.
     * @returns {Float64Array}
     */
    getBestPosition() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmpsoresult_getBestPosition(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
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
        const ret = wasm.wasmpsoresult_getIterations(this.__wbg_ptr);
        return ret >>> 0;
    }
}
if (Symbol.dispose) WasmPsoResult.prototype[Symbol.dispose] = WasmPsoResult.prototype.free;

/**
 * Result of PSO with per-iteration global best (for trajectory visualization).
 */
export class WasmPsoResultWithHistory {
    static __wrap(ptr) {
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
        const ret = wasm.wasmpsoresultwithhistory_getBestCost(this.__wbg_ptr);
        return ret;
    }
    /**
     * @returns {Float64Array}
     */
    getBestPosition() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmpsoresultwithhistory_getBestPosition(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmpsoresultwithhistory_getHistoryCosts(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmpsoresultwithhistory_getHistoryPositions(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(a, WasmMatrix);
            wasm.wasmqr_new(retptr, a.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(b, WasmVector);
            wasm.wasmqr_solve(retptr, this.__wbg_ptr, b.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            return WasmVector.__wrap(r0);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmQr.prototype[Symbol.dispose] = WasmQr.prototype.free;

/**
 * The steps of one repair.
 */
export class WasmRepairSteps {
    static __wrap(ptr) {
        const obj = Object.create(WasmRepairSteps.prototype);
        obj.__wbg_ptr = ptr;
        WasmRepairStepsFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmRepairStepsFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmrepairsteps_free(ptr, 0);
    }
    /**
     * The distance of each square after a step.
     * @param {number} i
     * @returns {Float64Array}
     */
    distances(i) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmrepairsteps_distances(retptr, this.__wbg_ptr, i);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * What happens to it: 0 for a shorter distance, 1 for one that was too short, 2 for later.
     * @returns {Uint8Array}
     */
    kinds() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmrepairsteps_kinds(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU8FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 1, 1);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The square that each step takes out of the queue.
     * @returns {Uint32Array}
     */
    nodes() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmrepairsteps_nodes(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The distance that the neighbors of each square promise.
     * @param {number} i
     * @returns {Float64Array}
     */
    promises(i) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmrepairsteps_promises(retptr, this.__wbg_ptr, i);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The squares in the queue after a step, the next one first.
     * @param {number} i
     * @returns {Uint32Array}
     */
    waiting(i) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmrepairsteps_waiting(retptr, this.__wbg_ptr, i);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmRepairSteps.prototype[Symbol.dispose] = WasmRepairSteps.prototype.free;

/**
 * A map of squares with a robot, and its plan from D* Lite. Each square is a node, row by row.
 */
export class WasmRobotPlan {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmRobotPlanFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmrobotplan_free(ptr, 0);
    }
    /**
     * The steps from each square to the goal, as far as the robot knows them.
     * @returns {Float64Array}
     */
    distances() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmrobotplan_distances(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * How many squares a new search on the same map would look at.
     * @returns {number}
     */
    newSearch() {
        const ret = wasm.wasmrobotplan_newSearch(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * A map without walls.
     * @param {number} width
     * @param {number} height
     * @param {number} start
     * @param {number} goal
     */
    constructor(width, height, start, goal) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmrobotplan_new(retptr, width, height, start, goal);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmRobotPlanFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The squares from the robot to the goal, or nothing if there is no way.
     * @returns {Uint32Array}
     */
    path() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmrobotplan_path(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Repairs the plan and returns the steps.
     * @returns {WasmRepairSteps}
     */
    repair() {
        const ret = wasm.wasmrobotplan_repair(this.__wbg_ptr);
        return WasmRepairSteps.__wrap(ret);
    }
    /**
     * Moves the robot to another square.
     * @param {number} square
     */
    walk(square) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmrobotplan_walk(retptr, this.__wbg_ptr, square);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            if (r1) {
                throw takeFromExternrefTable0(r0);
            }
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Closes a square, or opens it. The robot knows this at once, but repairs its plan later.
     * @param {number} square
     * @param {boolean} closed
     */
    wall(square, closed) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmrobotplan_wall(retptr, this.__wbg_ptr, square, closed);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            if (r1) {
                throw takeFromExternrefTable0(r0);
            }
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmRobotPlan.prototype[Symbol.dispose] = WasmRobotPlan.prototype.free;

/**
 * Result of root-finding: x, fx, iterations, converged.
 */
export class WasmRootResult {
    static __wrap(ptr) {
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
        const ret = wasm.wasmrootresult_getX(this.__wbg_ptr);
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
        const ret = wasm.wasmsimplexresult_getObjective(this.__wbg_ptr);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmsimplexresult_getStatus(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            deferred1_0 = r0;
            deferred1_1 = r1;
            return getStringFromWasm0(r0, r1);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
            wasm.__wbindgen_export3(deferred1_0, deferred1_1, 1);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(c, WasmVector);
            _assertClass(a, WasmMatrix);
            _assertClass(b, WasmVector);
            wasm.wasmsimplexresult_new(retptr, c.__wbg_ptr, a.__wbg_ptr, b.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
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
 * The steps of a singular value decomposition.
 */
export class WasmSvdSteps {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmSvdStepsFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmsvdsteps_free(ptr, 0);
    }
    /**
     * "start", "left", "right", "sweep" or "finish".
     * @param {number} step
     * @returns {string}
     */
    action(step) {
        let deferred1_0;
        let deferred1_1;
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmsvdsteps_action(retptr, this.__wbg_ptr, step);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            deferred1_0 = r0;
            deferred1_1 = r1;
            return getStringFromWasm0(r0, r1);
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
            wasm.__wbindgen_export3(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * B, which starts as A and becomes Σ.
     * @param {number} step
     * @returns {Float64Array}
     */
    b(step) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmsvdsteps_b(retptr, this.__wbg_ptr, step);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The column that a mirror from the left clears, or the row that one from the right clears.
     * @param {number} step
     * @returns {number}
     */
    index(step) {
        const ret = wasm.wasmsvdsteps_index(this.__wbg_ptr, step);
        return ret >>> 0;
    }
    /**
     * Number of steps, with the start and the end.
     * @returns {number}
     */
    get length() {
        const ret = wasm.wasmsvdsteps_length(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * Decomposes the matrix `a`, which must not have more columns than rows.
     * @param {number} rows
     * @param {number} cols
     * @param {Float64Array | number[]} a
     */
    constructor(rows, cols, a) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +rows;
            const val3 = +cols;
            const ptr0 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmsvdsteps_new(retptr, val2, val3, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmSvdStepsFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Unit vector at a right angle to the mirror of a step.
     * @param {number} step
     * @returns {Float64Array}
     */
    normal(step) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmsvdsteps_normal(retptr, this.__wbg_ptr, step);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The turns of a sweep. Four numbers each: 1 for a turn from the right, the two columns or
     * rows, and the angle in radians.
     * @param {number} step
     * @returns {Float64Array}
     */
    turns(step) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmsvdsteps_turns(retptr, this.__wbg_ptr, step);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * U so far.
     * @param {number} step
     * @returns {Float64Array}
     */
    u(step) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmsvdsteps_u(retptr, this.__wbg_ptr, step);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * V so far.
     * @param {number} step
     * @returns {Float64Array}
     */
    v(step) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmsvdsteps_v(retptr, this.__wbg_ptr, step);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmSvdSteps.prototype[Symbol.dispose] = WasmSvdSteps.prototype.free;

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
     * @param {Float64Array | number[]} labels
     * @returns {WasmSvmResult}
     */
    static train(x, labels) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(x, WasmMatrix);
            const ptr0 = passArrayF64ToWasm0(labels, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmsvm_train(retptr, x.__wbg_ptr, ptr0, len0);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
     * @param {Float64Array | number[]} labels
     * @param {number} gamma
     * @returns {WasmSvmRbfResult}
     */
    static train(x, labels, gamma) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(x, WasmMatrix);
            const val2 = +gamma;
            const ptr0 = passArrayF64ToWasm0(labels, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmsvmrbf_train(retptr, x.__wbg_ptr, ptr0, len0, val2);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
     * Predict labels for all rows of X. Returns array of +1 or -1.
     * @param {WasmMatrix} x
     * @returns {Float64Array}
     */
    predictAll(x) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(x, WasmMatrix);
            wasm.wasmsvmrbfresult_predictAll(retptr, this.__wbg_ptr, x.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Predict label for one sample: +1 or -1.
     * @param {Float64Array | number[]} sample
     * @returns {number}
     */
    predict(sample) {
        const ptr0 = passArrayF64ToWasm0(sample, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.wasmsvmrbfresult_predict(this.__wbg_ptr, ptr0, len0);
        return ret;
    }
}
if (Symbol.dispose) WasmSvmRbfResult.prototype[Symbol.dispose] = WasmSvmRbfResult.prototype.free;

/**
 * Trained linear SVM: weight vector and bias for prediction sign(w·x + b).
 */
export class WasmSvmResult {
    static __wrap(ptr) {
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
        const ret = wasm.wasmsvmresult_getBias(this.__wbg_ptr);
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
     * Predict labels for all rows of X. Returns array of +1 or -1.
     * @param {WasmMatrix} x
     * @returns {Float64Array}
     */
    predictAll(x) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(x, WasmMatrix);
            wasm.wasmsvmresult_predictAll(retptr, this.__wbg_ptr, x.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Predict label for one sample: +1 or -1. `sample` is a row of features (length = n_features).
     * @param {Float64Array | number[]} sample
     * @returns {number}
     */
    predict(sample) {
        const ptr0 = passArrayF64ToWasm0(sample, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.wasmsvmresult_predict(this.__wbg_ptr, ptr0, len0);
        return ret;
    }
}
if (Symbol.dispose) WasmSvmResult.prototype[Symbol.dispose] = WasmSvmResult.prototype.free;

/**
 * The training of an SVM for points in the plane.
 */
export class WasmSvmSteps {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmSvmStepsFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmsvmsteps_free(ptr, 0);
    }
    /**
     * How much two points disagree about the place of the border.
     * @param {number} k
     * @returns {number}
     */
    gap(k) {
        const ret = wasm.wasmsvmsteps_gap(this.__wbg_ptr, k);
        return ret;
    }
    /**
     * Number of steps. State 0 is the start, and the state with this number is the solution.
     * @returns {number}
     */
    get length() {
        const ret = wasm.wasmsvmsteps_length(this.__wbg_ptr);
        return ret >>> 0;
    }
    /**
     * The two numbers of w and the bias of a straight border, or nothing for a curved one.
     * @param {number} k
     * @returns {Float64Array}
     */
    line(k) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmsvmsteps_line(retptr, this.__wbg_ptr, k);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * `sides` has 1 or -1 for each point. With a `gamma` of 0, the border is straight.
     * @param {Float64Array | number[]} points
     * @param {Float64Array | number[]} sides
     * @param {number} gamma
     * @param {number} strictness
     */
    constructor(points, sides, gamma, strictness) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val3 = +gamma;
            const val4 = +strictness;
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passArrayF64ToWasm0(points, wasm.__wbindgen_export);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passArrayF64ToWasm0(sides, wasm.__wbindgen_export);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
                if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
                throw e;
            }
            wasm.wasmsvmsteps_new(retptr, ptr0, len0, ptr1, len1, val3, val4);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmSvmStepsFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The two points that the next step changes, or nothing at the end.
     * @param {number} k
     * @returns {Uint32Array}
     */
    pair(k) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmsvmsteps_pair(retptr, this.__wbg_ptr, k);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The decision value at each corner of a grid.
     * @param {number} k
     * @param {Float64Array | number[]} area
     * @param {number} columns
     * @param {number} rows
     * @returns {Float32Array}
     */
    picture(k, area, columns, rows) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +k;
            const val3 = +columns;
            const val4 = +rows;
            const ptr0 = passArrayF64ToWasm0(area, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmsvmsteps_picture(retptr, this.__wbg_ptr, val2, ptr0, len0, val3, val4);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v5 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v5;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The decision value at each point.
     * @param {number} k
     * @returns {Float64Array}
     */
    values(k) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmsvmsteps_values(retptr, this.__wbg_ptr, k);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The weight of each point.
     * @param {number} k
     * @returns {Float64Array}
     */
    weights(k) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmsvmsteps_weights(retptr, this.__wbg_ptr, k);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmSvmSteps.prototype[Symbol.dispose] = WasmSvmSteps.prototype.free;

/**
 * A particle swarm that moves one step at a time.
 */
export class WasmSwarm {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmSwarmFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmswarm_free(ptr, 0);
    }
    /**
     * The best place of the swarm and its height.
     * @returns {Float64Array}
     */
    best() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmswarm_best(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * `area` has the left, lower, right and upper end, and `weights` are the ones for going on, for the
     * own best place, and for the best place of the swarm.
     * @param {WasmLandscape} ground
     * @param {Float64Array | number[]} area
     * @param {number} count
     * @param {Float64Array | number[]} weights_
     * @param {number} seed
     */
    constructor(ground, area, count, weights_, seed) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(ground, WasmLandscape);
            const val3 = +count;
            const val4 = +seed;
            let ptr0, len0, ptr1, len1;
            try {
                ptr0 = passArrayF64ToWasm0(area, wasm.__wbindgen_export);
                len0 = WASM_VECTOR_LEN;
                ptr1 = passArrayF64ToWasm0(weights_, wasm.__wbindgen_export);
                len1 = WASM_VECTOR_LEN;
            } catch (e) {
                if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
                if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
                throw e;
            }
            wasm.wasmswarm_new(retptr, ground.__wbg_ptr, ptr0, len0, val3, ptr1, len1, val4);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmSwarmFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Eight numbers for each particle, always in the same order: its place, its velocity, its height,
     * its best place, and the height there.
     * @returns {Float64Array}
     */
    particles() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmswarm_particles(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Moves every particle once.
     */
    step() {
        wasm.wasmswarm_step(this.__wbg_ptr);
    }
}
if (Symbol.dispose) WasmSwarm.prototype[Symbol.dispose] = WasmSwarm.prototype.free;

/**
 * BFS or DFS, node by node.
 */
export class WasmTraversalSteps {
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        WasmTraversalStepsFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_wasmtraversalsteps_free(ptr, 0);
    }
    /**
     * `pairs` has two nodes for each edge. `deep` is DFS, otherwise it is BFS.
     * @param {number} nodes
     * @param {Uint32Array | number[]} pairs
     * @param {number} start
     * @param {boolean} deep
     */
    constructor(nodes, pairs, start, deep) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            const val2 = +nodes;
            const val3 = +start;
            const val4 = +deep;
            const ptr0 = passArray32ToWasm0(pairs, wasm.__wbindgen_export);
            const len0 = WASM_VECTOR_LEN;
            wasm.wasmtraversalsteps_new(retptr, val2, ptr0, len0, val3, val4);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
            }
            this.__wbg_ptr = r0;
            WasmTraversalStepsFinalization.register(this, this.__wbg_ptr, this);
            return this;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The nodes in the order of their visits.
     * @returns {Uint32Array}
     */
    nodes() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmtraversalsteps_nodes(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The node from which each step found its node, or −1.
     * @returns {Int32Array}
     */
    parents() {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmtraversalsteps_parents(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayI32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * The list after a step, with the newest entries at the end.
     * @param {number} i
     * @returns {Uint32Array}
     */
    waiting(i) {
        try {
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmtraversalsteps_waiting(retptr, this.__wbg_ptr, i);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            var v1 = getArrayU32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
            return v1;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
}
if (Symbol.dispose) WasmTraversalSteps.prototype[Symbol.dispose] = WasmTraversalSteps.prototype.free;

/**
 * A vector accessible from JavaScript.
 */
export class WasmVector {
    static __wrap(ptr) {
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(other, WasmVector);
            wasm.wasmvector_add(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(other, WasmVector);
            wasm.wasmvector_dot(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(other, WasmVector);
            wasm.wasmvector_euclideanDistance(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
            if (r3) {
                throw takeFromExternrefTable0(r2);
            }
            return r0;
        } finally {
            wasm.__wbindgen_add_to_stack_pointer(16);
        }
    }
    /**
     * Create a vector from a Float64Array.
     * @param {Float64Array | number[]} data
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
        const ret = wasm.wasmvector_len(this.__wbg_ptr);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(other, WasmVector);
            wasm.wasmvector_lerp(retptr, this.__wbg_ptr, other.__wbg_ptr, t);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
        this.__wbg_ptr = ret;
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            _assertClass(other, WasmVector);
            wasm.wasmvector_sub(retptr, this.__wbg_ptr, other.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
            if (r2) {
                throw takeFromExternrefTable0(r1);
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
            const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
            wasm.wasmvector_toArray(retptr, this.__wbg_ptr);
            var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
            var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
            var v1 = getArrayF64FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 8, 8);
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
 * @param {Float32Array | number[]} a
 * @param {Float32Array | number[]} b
 * @returns {Promise<any>}
 */
export function addF32GpuAsync(a, b) {
    let ptr0, len0, ptr1, len1;
    try {
        ptr0 = passArrayF32ToWasm0(a, wasm.__wbindgen_export);
        len0 = WASM_VECTOR_LEN;
        ptr1 = passArrayF32ToWasm0(b, wasm.__wbindgen_export);
        len1 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 4, 4); }
        if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 4, 4); }
        throw e;
    }
    const ret = wasm.addF32GpuAsync(ptr0, len0, ptr1, len1);
    return ret;
}

/**
 * Apply window to signal. Returns windowed signal (signal[i] * window[i]).
 * @param {Float64Array | number[]} signal
 * @param {Float64Array | number[]} window
 * @returns {Float64Array}
 */
export function applyWindow(signal, window) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(window, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.applyWindow(retptr, ptr0, len0, ptr1, len1);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * The ends of the arrows from `fourierArrows` at a time from 0 to 1, put end to end, as (re, im).
 * @param {Float64Array | number[]} arrows
 * @param {number} time
 * @returns {Float64Array}
 */
export function arrowChain(arrows, time) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +time;
        const ptr0 = passArrayF64ToWasm0(arrows, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.arrowChain(retptr, ptr0, len0, val2);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * The sum of the arrows at `count` even times from 0 to just before 1.
 * @param {Float64Array | number[]} arrows
 * @param {number} count
 * @returns {Float64Array}
 */
export function arrowSum(arrows, count) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +count;
        const ptr0 = passArrayF64ToWasm0(arrows, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.arrowSum(retptr, ptr0, len0, val2);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * A lens between a perspective (`amount` 0) and an orthographic view (`amount` 1). Things at
 * `distance` keep their size if both matrices show them equally large.
 * @param {WasmMatrix32} perspective
 * @param {WasmMatrix32} orthographic
 * @param {number} distance
 * @param {number} amount
 * @returns {WasmMatrix32}
 */
export function betweenLenses(perspective, orthographic, distance, amount) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        _assertClass(perspective, WasmMatrix32);
        _assertClass(orthographic, WasmMatrix32);
        wasm.betweenLenses(retptr, perspective.__wbg_ptr, orthographic.__wbg_ptr, distance, amount);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        if (r2) {
            throw takeFromExternrefTable0(r1);
        }
        return WasmMatrix32.__wrap(r0);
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
    const ret = wasm.bisectionRoot(f, a, b, tol);
    return WasmRootResult.__wrap(ret);
}

/**
 * Bisection with at most `max_iter` steps.
 * @param {Function} f
 * @param {number} a
 * @param {number} b
 * @param {number} tol
 * @param {number} max_iter
 * @returns {WasmRootResult}
 */
export function bisectionRootResult(f, a, b, tol, max_iter) {
    const ret = wasm.bisectionRootResult(f, a, b, tol, max_iter);
    return WasmRootResult.__wrap(ret);
}

/**
 * Blackman window.
 * @param {number} len
 * @returns {Float64Array}
 */
export function blackman(len) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.blackman(retptr, len);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * The curvatures of the bowl xᵀAx, the smallest first, and then its axes, one after the other.
 * @param {number} n
 * @param {Float64Array | number[]} a
 * @returns {Float64Array}
 */
export function bowlAxes(n, a) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +n;
        const ptr0 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.bowlAxes(retptr, val2, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v3;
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
    const ret = wasm.brentRoot(f, a, b, tol, max_iter);
    return WasmRootResult.__wrap(ret);
}

/**
 * Height of a hanging cable above its lowest point.
 * @param {number} span
 * @param {number} tightness
 * @param {number} x
 * @returns {number}
 */
export function cableHeight(span, tightness, x) {
    const ret = wasm.cableHeight(span, tightness, x);
    return ret;
}

/**
 * Length of a hanging cable, from the formula.
 * @param {number} span
 * @param {number} tightness
 * @returns {number}
 */
export function cableLength(span, tightness) {
    const ret = wasm.cableLength(span, tightness);
    return ret;
}

/**
 * Tightness of a cable whose lowest point is `sag` below the masts.
 * @param {number} span
 * @param {number} sag
 * @returns {number}
 */
export function cableTightness(span, sag) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.cableTightness(retptr, span, sag);
        var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        return r0;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * The part of a flat convex polygon that a camera sees. Points are x, y, z in a row.
 * @param {WasmMatrix32} view_projection
 * @param {Float32Array | number[]} points
 * @returns {Float32Array}
 */
export function clipToView(view_projection, points) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        _assertClass(view_projection, WasmMatrix32);
        const ptr0 = passArrayF32ToWasm0(points, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.clipToView(retptr, view_projection.__wbg_ptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v2 = getArrayF32FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 4, 4);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * A v as a mix of columns: for each column its part vⱼ aⱼ and the sum so far.
 * @param {number} rows
 * @param {Float64Array | number[]} a
 * @param {Float64Array | number[]} v
 * @returns {Float64Array}
 */
export function columnSteps(rows, a, v) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val3 = +rows;
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(v, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.columnSteps(retptr, val3, ptr0, len0, ptr1, len1);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v4 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v4;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Largest stretch of A divided by the smallest one. Infinite for a singular matrix.
 * @param {number} n
 * @param {Float64Array | number[]} a
 * @returns {number}
 */
export function conditionNumber(n, a) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +n;
        const ptr0 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.conditionNumber(retptr, val2, ptr0, len0);
        var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        return r0;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * 1D convolution (full).
 * @param {Float64Array | number[]} signal
 * @param {Float64Array | number[]} kernel
 * @returns {Float64Array}
 */
export function conv1d(signal, kernel) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(kernel, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.conv1d(retptr, ptr0, len0, ptr1, len1);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * 1D convolution same-length.
 * @param {Float64Array | number[]} signal
 * @param {Float64Array | number[]} kernel
 * @returns {Float64Array}
 */
export function conv1dSame(signal, kernel) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(kernel, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.conv1dSame(retptr, ptr0, len0, ptr1, len1);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Where a point of the projected cube (each number from -1 to 1) is in the world.
 * @param {WasmMatrix32} view
 * @param {WasmMatrix32} projection
 * @param {number} x
 * @param {number} y
 * @param {number} z
 * @returns {Float32Array}
 */
export function cubeToWorld(view, projection, x, y, z) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        _assertClass(view, WasmMatrix32);
        _assertClass(projection, WasmMatrix32);
        wasm.cubeToWorld(retptr, view.__wbg_ptr, projection.__wbg_ptr, x, y, z);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v1 = getArrayF32FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 4, 4);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Heights of the curve through the points (x, y), at the places `at`. The kind is lines, spline or
 * polynomial.
 * @param {string} kind
 * @param {Float64Array | number[]} x
 * @param {Float64Array | number[]} y
 * @param {Float64Array | number[]} at
 * @returns {Float64Array}
 */
export function curveThrough(kind, x, y, at) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        let ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3;
        try {
            ptr0 = passStringToWasm0(kind, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(x, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
            ptr2 = passArrayF64ToWasm0(y, wasm.__wbindgen_export);
            len2 = WASM_VECTOR_LEN;
            ptr3 = passArrayF64ToWasm0(at, wasm.__wbindgen_export);
            len3 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr3) { wasm.__wbindgen_export3(ptr3, len3 * 8, 8); }
            if (ptr2) { wasm.__wbindgen_export3(ptr2, len2 * 8, 8); }
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 1, 1); }
            throw e;
        }
        wasm.curveThrough(retptr, ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v5 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v5;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * σ / (σ² + λ²), the factor of a singular direction with damping.
 * @param {number} sigma
 * @param {number} lambda
 * @returns {number}
 */
export function dampedGain(sigma, lambda) {
    const ret = wasm.dampedGain(sigma, lambda);
    return ret;
}

/**
 * Error and size of the damped answer for each λ, in pairs.
 * @param {number} rows
 * @param {number} cols
 * @param {Float64Array | number[]} a
 * @param {Float64Array | number[]} b
 * @param {Float64Array | number[]} lambdas
 * @returns {Float64Array}
 */
export function dampedTradeOff(rows, cols, a, b, lambdas) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val4 = +rows;
        const val5 = +cols;
        let ptr0, len0, ptr1, len1, ptr2, len2;
        try {
            ptr0 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(b, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
            ptr2 = passArrayF64ToWasm0(lambdas, wasm.__wbindgen_export);
            len2 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr2) { wasm.__wbindgen_export3(ptr2, len2 * 8, 8); }
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.dampedTradeOff(retptr, val4, val5, ptr0, len0, ptr1, len1, ptr2, len2);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v6 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v6;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * For each radius, the number of groups that DBSCAN finds, and the number of points without a group.
 * @param {Float64Array | number[]} points
 * @param {number} min_pts
 * @param {Float64Array | number[]} radii
 * @returns {Uint32Array}
 */
export function dbscanForRadii(points, min_pts, radii) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val3 = +min_pts;
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF64ToWasm0(points, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(radii, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.dbscanForRadii(retptr, ptr0, len0, val3, ptr1, len1);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v4 = getArrayU32FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 4, 4);
        return v4;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * DCT-II forward.
 * @param {Float64Array | number[]} signal
 * @returns {Float64Array}
 */
export function dct2Forward(signal) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dct2Forward(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * DCT-III inverse.
 * @param {Float64Array | number[]} coeffs
 * @returns {Float64Array}
 */
export function dct2Inverse(coeffs) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const ptr0 = passArrayF64ToWasm0(coeffs, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dct2Inverse(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Each sample times the cosine pattern `k`. The sum is coefficient `k` of `dct2Forward`.
 * @param {Float64Array | number[]} signal
 * @param {number} k
 * @returns {Float64Array}
 */
export function dct2Products(signal, k) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +k;
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dct2Products(retptr, ptr0, len0, val2);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * How far apart two surfaces must be for a depth buffer with `bits` bits to tell them apart.
 * @param {WasmMatrix32} projection
 * @param {number} distance
 * @param {number} bits
 * @returns {number}
 */
export function depthStep(projection, distance, bits) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        _assertClass(projection, WasmMatrix32);
        wasm.depthStep(retptr, projection.__wbg_ptr, distance, bits);
        var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        return r0;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Determinant: the area or volume that A makes out of 1, negative if A turns space over.
 * @param {number} n
 * @param {Float64Array | number[]} a
 * @returns {number}
 */
export function determinant(n, a) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +n;
        const ptr0 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.determinant(retptr, val2, ptr0, len0);
        var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        return r0;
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
    const ret = wasm.diffCentral(f, x, h);
    return ret;
}

/**
 * The distance along the line of sight that gets a depth from -1 (near) to 1 (far).
 * @param {WasmMatrix32} projection
 * @param {number} depth
 * @returns {number}
 */
export function distanceAt(projection, depth) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        _assertClass(projection, WasmMatrix32);
        wasm.distanceAt(retptr, projection.__wbg_ptr, depth);
        var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        return r0;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Dot product of two f32 vectors (uses GPU when available and above threshold).
 * @param {Float32Array | number[]} a
 * @param {Float32Array | number[]} b
 * @returns {number}
 */
export function dotF32(a, b) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF32ToWasm0(a, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF32ToWasm0(b, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 4, 4); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 4, 4); }
            throw e;
        }
        wasm.dotF32(retptr, ptr0, len0, ptr1, len1);
        var r0 = getDataViewMemory0().getFloat32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        if (r2) {
            throw takeFromExternrefTable0(r1);
        }
        return r0;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Dot product of two f32 vectors on the GPU (async). Returns a Promise that resolves to
 * the scalar result or null if GPU is not initialized or the operation fails.
 * @param {Float32Array | number[]} a
 * @param {Float32Array | number[]} b
 * @returns {Promise<any>}
 */
export function dotF32GpuAsync(a, b) {
    let ptr0, len0, ptr1, len1;
    try {
        ptr0 = passArrayF32ToWasm0(a, wasm.__wbindgen_export);
        len0 = WASM_VECTOR_LEN;
        ptr1 = passArrayF32ToWasm0(b, wasm.__wbindgen_export);
        len1 = WASM_VECTOR_LEN;
    } catch (e) {
        if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 4, 4); }
        if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 4, 4); }
        throw e;
    }
    const ret = wasm.dotF32GpuAsync(ptr0, len0, ptr1, len1);
    return ret;
}

/**
 * Product and sum so far for each term of a · b.
 * @param {Float64Array | number[]} a
 * @param {Float64Array | number[]} b
 * @returns {Float64Array}
 */
export function dotSteps(a, b) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(b, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.dotSteps(retptr, ptr0, len0, ptr1, len1);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Sets the details of a wavelet transform to zero that are not larger than `limit`. The first
 * `averages` numbers stay.
 * @param {Float64Array | number[]} coefficients
 * @param {number} averages
 * @param {number} limit
 * @returns {Float64Array}
 */
export function dropSmallDetails(coefficients, averages, limit) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +averages;
        const val3 = +limit;
        const ptr0 = passArrayF64ToWasm0(coefficients, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dropSmallDetails(retptr, ptr0, len0, val2, val3);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v4 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v4;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Daubechies-4 (db4) forward wavelet transform.
 * @param {Float64Array | number[]} signal
 * @returns {Float64Array}
 */
export function dwtDb4Forward(signal) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dwtDb4Forward(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Daubechies-4 (db4) inverse wavelet transform.
 * @param {Float64Array | number[]} coeffs
 * @returns {Float64Array}
 */
export function dwtDb4Inverse(coeffs) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const ptr0 = passArrayF64ToWasm0(coeffs, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dwtDb4Inverse(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Multi-level Daubechies-4 (db4) forward wavelet transform.
 * @param {Float64Array | number[]} signal
 * @param {number} levels
 * @returns {Float64Array}
 */
export function dwtDb4MultilevelForward(signal, levels) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +levels;
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dwtDb4MultilevelForward(retptr, ptr0, len0, val2);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Multi-level Daubechies-4 (db4) inverse wavelet transform.
 * @param {Float64Array | number[]} coeffs
 * @param {number} levels
 * @returns {Float64Array}
 */
export function dwtDb4MultilevelInverse(coeffs, levels) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +levels;
        const ptr0 = passArrayF64ToWasm0(coeffs, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dwtDb4MultilevelInverse(retptr, ptr0, len0, val2);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Haar DWT forward (even length).
 * @param {Float64Array | number[]} signal
 * @returns {Float64Array}
 */
export function dwtHaarForward(signal) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dwtHaarForward(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Haar DWT inverse.
 * @param {Float64Array | number[]} coeffs
 * @returns {Float64Array}
 */
export function dwtHaarInverse(coeffs) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const ptr0 = passArrayF64ToWasm0(coeffs, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dwtHaarInverse(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Multi-level Haar DWT forward.
 * @param {Float64Array | number[]} signal
 * @param {number} levels
 * @returns {Float64Array}
 */
export function dwtHaarMultilevelForward(signal, levels) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +levels;
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dwtHaarMultilevelForward(retptr, ptr0, len0, val2);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Multi-level Haar DWT inverse.
 * @param {Float64Array | number[]} coeffs
 * @param {number} levels
 * @returns {Float64Array}
 */
export function dwtHaarMultilevelInverse(coeffs, levels) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +levels;
        const ptr0 = passArrayF64ToWasm0(coeffs, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.dwtHaarMultilevelInverse(retptr, ptr0, len0, val2);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * How far the ground falls below a flat line of some meters, in meters: as a difference in `f32`,
 * as a difference in `f64`, and in `f32` without a difference.
 * @param {number} way
 * @returns {Float64Array}
 */
export function earthDrop(way) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.earthDrop(retptr, way);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v1;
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
    const ret = wasm.eulerOde(dydt, y0, t0, dt, n);
    return WasmOdeResult.__wrap(ret);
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
 * The layers of `fbm2dPerlin` from number `first` to `last` as a picture, row by row from the top. A
 * layer can count in part: from 0 to 2.5, the third one has half its strength.
 * @param {Float64Array | number[]} area
 * @param {number} columns
 * @param {number} rows
 * @param {number} first
 * @param {number} last
 * @param {number} octaves
 * @param {number} lacunarity
 * @param {number} persistence
 * @returns {Float32Array}
 */
export function fbmPicture(area, columns, rows, first, last, octaves, lacunarity, persistence) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +columns;
        const val3 = +rows;
        const val4 = +first;
        const val5 = +last;
        const val6 = +octaves;
        const val7 = +lacunarity;
        const val8 = +persistence;
        const ptr0 = passArrayF64ToWasm0(area, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.fbmPicture(retptr, ptr0, len0, val2, val3, val4, val5, val6, val7, val8);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v9 = getArrayF32FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 4, 4);
        return v9;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Forward real FFT. Input length must be power of 2.
 * Returns spectrum as [re0, im0, re1, im1, ...] (interleaved).
 * @param {Float64Array | number[]} signal
 * @returns {Float64Array}
 */
export function fftForwardReal(signal) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.fftForwardReal(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Inverse FFT. Input as interleaved [re0, im0, re1, im1, ...]. Returns real part.
 * @param {Float64Array | number[]} spectrum
 * @returns {Float64Array}
 */
export function fftInverse(spectrum) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const ptr0 = passArrayF64ToWasm0(spectrum, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.fftInverse(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Every step of the FFT of a real signal. First, for each of the n places, the sample that stands
 * there at the start. Then 13 numbers for each butterfly: size of its block, place of a, place of
 * b, and as pairs (re, im) the turn, a, b, the sum and the difference.
 * @param {Float64Array | number[]} signal
 * @returns {Float64Array}
 */
export function fftTrace(signal) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.fftTrace(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Slope at each measured point, from a line through `reach` neighbors on each side.
 * @param {Float64Array | number[]} t
 * @param {Float64Array | number[]} y
 * @param {number} reach
 * @returns {Float64Array}
 */
export function fittedSlopes(t, y, reach) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val3 = +reach;
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF64ToWasm0(t, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(y, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.fittedSlopes(retptr, ptr0, len0, ptr1, len1, val3);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v4 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v4;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * The turning arrows whose sum is the signal, the longest first, as (frequency, length, angle).
 * @param {Float64Array | number[]} signal
 * @returns {Float64Array}
 */
export function fourierArrows(signal) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.fourierArrows(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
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
    const ret = wasm.gaussLegendreQuad(f, a, b, n);
    return ret;
}

/**
 * Places and weights of the Gauss-Legendre rule on -1 to 1: first all places, then all weights.
 * @param {number} n
 * @returns {Float64Array}
 */
export function gaussRule(n) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.gaussRule(retptr, n);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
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
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.gpuLastError(retptr);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        let v1;
        if (r0 !== 0) {
            v1 = getStringFromWasm0(r0, r1);
            wasm.__wbindgen_export3(r0, r1 * 1, 1);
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
    const ret = wasm.gpuMatmulAvailable();
    return ret !== 0;
}

/**
 * Adds one vector to another one on the graphics card `rounds` times, both with `n` numbers. The
 * promise gives the milliseconds for copying there, for computing and for copying back, or null if
 * the card is not ready or computed something wrong. See [`add_trip`](crate::gpu::add_trip) for `stops`.
 * @param {number} n
 * @param {number} rounds
 * @param {boolean} stops
 * @returns {Promise<any>}
 */
export function gpuTrip(n, rounds, stops) {
    const ret = wasm.gpuTrip(n, rounds, stops);
    return ret;
}

/**
 * The same integral with a grid and with random points, both with at most `points` looks at the function.
 * Returns the points of the grid on each side, the error of the grid, and the standard error of the
 * random points. The function is a round hill in 1 to 10 dimensions, and its integral is 1.
 * @param {number} dimensions
 * @param {number} points
 * @param {number} seed
 * @returns {Float64Array}
 */
export function gridAndChance(dimensions, points, seed) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.gridAndChance(retptr, dimensions, points, seed);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * The pairs of the Haar transform, as (level, index, left, right, average, half the difference).
 * @param {Float64Array | number[]} signal
 * @param {number} levels
 * @returns {Float64Array}
 */
export function haarSteps(signal, levels) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +levels;
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.haarSteps(retptr, ptr0, len0, val2);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Hamming window.
 * @param {number} len
 * @returns {Float64Array}
 */
export function hamming(len) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.hamming(retptr, len);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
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
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.hann(retptr, len);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Elevation-style colormap: blue (h=0) → cyan (h=0.5) → yellow (h=1).
 * `h` is clamped to [0, 1]. Returns [r, g, b] in 0..255.
 * @param {number} h
 * @returns {Uint8Array}
 */
export function heightToRgb(h) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.heightToRgb(retptr, h);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayU8FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 1, 1);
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
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        _assertClass(source, WasmMatrix);
        _assertClass(target, WasmMatrix);
        wasm.icpRun(retptr, source.__wbg_ptr, target.__wbg_ptr, epsilon, max_iter);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        if (r2) {
            throw takeFromExternrefTable0(r1);
        }
        return takeFromExternrefTable0(r0);
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * One ICP step: current transform applied to source, nearest-neighbor, best-fit rigid.
 * Returns the delta 4×4 (column-major, 16 elements) to apply as T = delta * T, and current error.
 * @param {WasmMatrix} source
 * @param {WasmMatrix} target
 * @param {Float64Array | number[]} transform_array
 * @returns {any}
 */
export function icpStep(source, target, transform_array) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        _assertClass(source, WasmMatrix);
        _assertClass(target, WasmMatrix);
        const ptr0 = passArrayF64ToWasm0(transform_array, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.icpStep(retptr, source.__wbg_ptr, target.__wbg_ptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        if (r2) {
            throw takeFromExternrefTable0(r1);
        }
        return takeFromExternrefTable0(r0);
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
    return ret;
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
 * True if a camera sees the point. The matrix is `projection.mul(view)`.
 * @param {WasmMatrix32} view_projection
 * @param {number} x
 * @param {number} y
 * @param {number} z
 * @returns {boolean}
 */
export function isInView(view_projection, x, y, z) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        _assertClass(view_projection, WasmMatrix32);
        wasm.isInView(retptr, view_projection.__wbg_ptr, x, y, z);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        if (r2) {
            throw takeFromExternrefTable0(r1);
        }
        return r0 !== 0;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Keeps the largest coefficients and sets the others to zero.
 * @param {Float64Array | number[]} coefficients
 * @param {number} count
 * @returns {Float64Array}
 */
export function keepLargest(coefficients, count) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +count;
        const ptr0 = passArrayF64ToWasm0(coefficients, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.keepLargest(retptr, ptr0, len0, val2);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * The rounds of a loop over two lists of the same length, with 8 numbers for each round: the first
 * index, the count of lanes, their four results, the sum so far, and the count of instructions.
 * @param {string} name
 * @param {number} factor
 * @param {Float64Array | number[]} a
 * @param {Float64Array | number[]} b
 * @param {boolean} double
 * @param {boolean} lanes
 * @returns {Float64Array}
 */
export function laneRounds(name, factor, a, b, double, lanes) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val4 = +factor;
        const val5 = +double;
        const val6 = +lanes;
        let ptr0, len0, ptr1, len1, ptr2, len2;
        try {
            ptr0 = passStringToWasm0(name, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
            ptr2 = passArrayF64ToWasm0(b, wasm.__wbindgen_export);
            len2 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr2) { wasm.__wbindgen_export3(ptr2, len2 * 8, 8); }
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 1, 1); }
            throw e;
        }
        wasm.laneRounds(retptr, ptr0, len0, val4, ptr1, len1, ptr2, len2, val5, val6);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v7 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v7;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Run L-BFGS-B to minimize a cost function over a box.
 *
 * `x0`: initial point (length must match lower/upper).
 * `cost_fn`: JS function `(position: Float64Array) => number`.
 * `gradient_fn`: JS function `(position: Float64Array) => Float64Array` (returns gradient at position).
 * Optional `max_iters` (default 1000), `tol` (default 1e-8), `m` (L-BFGS history size, default 10).
 * @param {Float64Array | number[]} x0
 * @param {Float64Array | number[]} lower
 * @param {Float64Array | number[]} upper
 * @param {Function} cost_fn
 * @param {Function} gradient_fn
 * @param {number | null} [max_iters]
 * @param {number | null} [tol]
 * @param {number | null} [m]
 * @returns {WasmLbfgsbResult}
 */
export function lbfgsbMinimize(x0, lower, upper, cost_fn, gradient_fn, max_iters, tol, m) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val4 = +(isLikeNone(max_iters) ? Number.MAX_SAFE_INTEGER : (max_iters) >>> 0);
        const val5 = +(isLikeNone(tol) ? 0 : tol);
        const val6 = +(isLikeNone(m) ? Number.MAX_SAFE_INTEGER : (m) >>> 0);
        let ptr0, len0, ptr1, len1, ptr2, len2;
        try {
            ptr0 = passArrayF64ToWasm0(x0, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(lower, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
            ptr2 = passArrayF64ToWasm0(upper, wasm.__wbindgen_export);
            len2 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr2) { wasm.__wbindgen_export3(ptr2, len2 * 8, 8); }
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.lbfgsbMinimize(retptr, ptr0, len0, ptr1, len1, ptr2, len2, cost_fn, gradient_fn, val4, !isLikeNone(tol), val5, val6);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        if (r2) {
            throw takeFromExternrefTable0(r1);
        }
        return WasmLbfgsbResult.__wrap(r0);
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Condition number and relative errors of x with the normal equations, Householder mirrors and
 * Gram–Schmidt, for two columns with a distance of about `epsilon`. NaN means: no answer.
 * @param {number} epsilon
 * @returns {Float64Array}
 */
export function leastSquaresErrors(epsilon) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.leastSquaresErrors(retptr, epsilon);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Backtracking line search: find step length α so that Armijo holds.
 *
 * `x` and `d` are the current point and search direction. `f` is the cost at `x`,
 * `g_dot_d` is the gradient at `x` dotted with `d`. `cost_fn` is a JS function
 * `(point: Float64Array) => number` that evaluates the cost at a point.
 * @param {Float64Array | number[]} x
 * @param {Float64Array | number[]} d
 * @param {number} f
 * @param {number} g_dot_d
 * @param {Function} cost_fn
 * @returns {number}
 */
export function lineSearchBacktracking(x, d, f, g_dot_d, cost_fn) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val3 = +f;
        const val4 = +g_dot_d;
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF64ToWasm0(x, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(d, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.lineSearchBacktracking(retptr, ptr0, len0, ptr1, len1, val3, val4, cost_fn);
        var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        return r0;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Levenberg-Marquardt for nonlinear least squares.
 * residual: (x: Float64Array) => Float64Array (length m)
 * jacobian: (x: Float64Array) => Float64Array (length m*n, column-major, m rows × n cols)
 * @param {Float64Array | number[]} x0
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
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +m;
        const val3 = +n;
        const val4 = +(isLikeNone(max_iters) ? Number.MAX_SAFE_INTEGER : (max_iters) >>> 0);
        const val5 = +(isLikeNone(tol) ? 0 : tol);
        const ptr0 = passArrayF64ToWasm0(x0, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.lmMinimize(retptr, ptr0, len0, val2, val3, residual_fn, jacobian_fn, val4, !isLikeNone(tol), val5);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        if (r2) {
            throw takeFromExternrefTable0(r1);
        }
        return WasmLmResult.__wrap(r0);
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * The steps of P A = L U, L y = P b and U x = y. Each step has the five numbers of its action, the
 * original places of the n rows, the n² numbers of L and U in one matrix, y and x. Numbers that
 * are not known yet are NaN.
 * @param {number} n
 * @param {Float64Array | number[]} a
 * @param {Float64Array | number[]} b
 * @param {boolean} swaps
 * @param {boolean} single
 * @returns {Float64Array}
 */
export function luSteps(n, a, b, swaps, single) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val3 = +n;
        const val4 = +swaps;
        const val5 = +single;
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(b, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.luSteps(retptr, val3, ptr0, len0, ptr1, len1, val4, val5);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v6 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v6;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Multiplications and divisions for one LU decomposition, and for one right side after it.
 * @param {number} n
 * @returns {Float64Array}
 */
export function luWork(n) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.luWork(retptr, n);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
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
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.mat3Inverse(retptr, m00, m01, m02, m10, m11, m12, m20, m21, m22);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        let v1;
        if (r0 !== 0) {
            v1 = getArrayF32FromWasm0(r0, r1).slice();
            wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.mat3Mul(retptr, a00, a01, a02, a10, a11, a12, a20, a21, a22, b00, b01, b02, b10, b11, b12, b20, b21, b22);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF32FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.mat3MulVec(retptr, m00, m01, m02, m10, m11, m12, m20, m21, m22, vx, vy, vz);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF32FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
    return ret;
}

/**
 * Matrix-vector product A×v on the GPU (async). Returns a Promise that resolves to
 * the result vector as Float32Array or null if GPU is not initialized or the operation fails.
 * @param {WasmMatrix32} a
 * @param {Float32Array | number[]} v
 * @returns {Promise<any>}
 */
export function matvecF32GpuAsync(a, v) {
    _assertClass(a, WasmMatrix32);
    const ptr0 = passArrayF32ToWasm0(v, wasm.__wbindgen_export);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.matvecF32GpuAsync(a.__wbg_ptr, ptr0, len0);
    return ret;
}

/**
 * Area under measured points: with straight lines, and with a spline.
 * @param {Float64Array | number[]} x
 * @param {Float64Array | number[]} y
 * @returns {Float64Array}
 */
export function measuredArea(x, y) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF64ToWasm0(x, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(y, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.measuredArea(retptr, ptr0, len0, ptr1, len1);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * The value of `hill`, `waves` or `peak` at a place. With one number, y is 1.
 * @param {string} kind
 * @param {number} x
 * @param {number} y
 * @returns {number}
 */
export function monteCarloFunction(kind, x, y) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +x;
        const val3 = +y;
        const ptr0 = passStringToWasm0(kind, wasm.__wbindgen_export, wasm.__wbindgen_export2);
        const len0 = WASM_VECTOR_LEN;
        wasm.monteCarloFunction(retptr, ptr0, len0, val2, val3);
        var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        return r0;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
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
    const ret = wasm.newtonRoot(f, df, x0, tol, max_iter);
    return WasmRootResult.__wrap(ret);
}

/**
 * The limit of Donoho and Johnstone below which noise hides, from the finest details of a
 * wavelet transform and the length of the signal.
 * @param {Float64Array | number[]} finest
 * @param {number} n
 * @returns {number}
 */
export function noiseLimit(finest, n) {
    const val2 = +n;
    const ptr0 = passArrayF64ToWasm0(finest, wasm.__wbindgen_export);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.noiseLimit(ptr0, len0, val2);
    return ret;
}

/**
 * Euclidean norm of an f32 vector on the GPU (async). Returns a Promise that resolves to
 * the scalar result or null if GPU is not initialized or the operation fails.
 * @param {Float32Array | number[]} v
 * @returns {Promise<any>}
 */
export function normF32GpuAsync(v) {
    const ptr0 = passArrayF32ToWasm0(v, wasm.__wbindgen_export);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.normF32GpuAsync(ptr0, len0);
    return ret;
}

/**
 * Random errors with a normal distribution.
 * @param {number} n
 * @param {number} spread
 * @param {number} seed
 * @returns {Float64Array}
 */
export function normalErrors(n, spread, seed) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.normalErrors(retptr, n, spread, seed);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Random points of the standard normal distribution, one after the other.
 * @param {number} dimension
 * @param {number} count
 * @param {number} seed
 * @returns {Float64Array}
 */
export function normalPoints(dimension, count, seed) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.normalPoints(retptr, dimension, count, seed);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * The bits of a number as text of 0 and 1, the sign first.
 * @param {number} x
 * @param {boolean} double
 * @returns {string}
 */
export function numberBits(x, double) {
    let deferred1_0;
    let deferred1_1;
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.numberBits(retptr, x, double);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        deferred1_0 = r0;
        deferred1_1 = r1;
        return getStringFromWasm0(r0, r1);
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
        wasm.__wbindgen_export3(deferred1_0, deferred1_1, 1);
    }
}

/**
 * Angle of a planet for a moment of its orbit, from 0 to 2π, and its place seen from the Sun:
 * `[angle, x, y]`. Lengths are in units of the long half axis.
 * @param {number} eccentricity
 * @param {number} mean
 * @returns {Float64Array}
 */
export function orbitPlace(eccentricity, mean) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.orbitPlace(retptr, eccentricity, mean);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Steps of one particle. `particle` has its place, its velocity, its own best place and the best place
 * of the swarm. Every four numbers of `random`, from 0 to 1, give another step: the new place and the
 * three parts of the velocity.
 * @param {Float64Array | number[]} particle
 * @param {Float64Array | number[]} weights_
 * @param {Float64Array | number[]} random
 * @returns {Float64Array}
 */
export function particleSteps(particle, weights_, random) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        let ptr0, len0, ptr1, len1, ptr2, len2;
        try {
            ptr0 = passArrayF64ToWasm0(particle, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(weights_, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
            ptr2 = passArrayF64ToWasm0(random, wasm.__wbindgen_export);
            len2 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr2) { wasm.__wbindgen_export3(ptr2, len2 * 8, 8); }
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.particleSteps(retptr, ptr0, len0, ptr1, len1, ptr2, len2);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v4 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v4;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * 2D Perlin noise at (x, y), between about −0.54 and 0.54.
 * @param {number} x
 * @param {number} y
 * @returns {number}
 */
export function perlin2d(x, y) {
    const ret = wasm.perlin2d(x, y);
    return ret;
}

/**
 * The curve that blends the corners.
 * @param {number} t
 * @returns {number}
 */
export function perlinFade(t) {
    const ret = wasm.perlinFade(t);
    return ret;
}

/**
 * How many cache lines an n × n matrix product fetches, in a model of a cache.
 * @param {number} n
 * @param {string} order
 * @param {number} block
 * @param {number} per_line
 * @param {number} capacity
 * @returns {number}
 */
export function productMisses(n, order, block, per_line, capacity) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +n;
        const val3 = +block;
        const val4 = +per_line;
        const val5 = +capacity;
        const ptr0 = passStringToWasm0(order, wasm.__wbindgen_export, wasm.__wbindgen_export2);
        const len0 = WASM_VECTOR_LEN;
        wasm.productMisses(retptr, val2, ptr0, len0, val3, val4, val5);
        var r0 = getDataViewMemory0().getFloat64(retptr + 8 * 0, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        return r0;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * The multiplications of an n × n matrix product in the order in which the loops reach them, three
 * numbers for each: i, j and k. Blocks of `block` × `block` for the order "blocked".
 * @param {number} n
 * @param {string} order
 * @param {number} block
 * @returns {Uint32Array}
 */
export function productSteps(n, order, block) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +n;
        const val3 = +block;
        const ptr0 = passStringToWasm0(order, wasm.__wbindgen_export, wasm.__wbindgen_export2);
        const len0 = WASM_VECTOR_LEN;
        wasm.productSteps(retptr, val2, ptr0, len0, val3);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v4 = getArrayU32FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 4, 4);
        return v4;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Where a camera sees points, given as x, y, z in a row. The result has four numbers for each: x, y
 * and z after the division by w, and then w. It also takes the matrix of `squeezeMatrix`.
 * @param {WasmMatrix32} matrix
 * @param {Float32Array | number[]} points
 * @returns {Float32Array}
 */
export function projectPoints(matrix, points) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        _assertClass(matrix, WasmMatrix32);
        const ptr0 = passArrayF32ToWasm0(points, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.projectPoints(retptr, matrix.__wbg_ptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v2 = getArrayF32FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 4, 4);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Run PSO to minimize a cost function over a box.
 *
 * `cost_fn` is a JS function `(position: Float64Array) => number`.
 * `lower` and `upper` define the search bounds per dimension.
 * Optional `seed` (number or undefined in JS): when provided, used for the RNG for reproducible or fresh runs; when omitted, the seed is derived from the bounds.
 * @param {Float64Array | number[]} lower
 * @param {Float64Array | number[]} upper
 * @param {number} num_particles
 * @param {number} max_iters
 * @param {Function} cost_fn
 * @param {number | null} [seed]
 * @returns {WasmPsoResult}
 */
export function psoMinimize(lower, upper, num_particles, max_iters, cost_fn, seed) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val3 = +num_particles;
        const val4 = +max_iters;
        const val5 = +(isLikeNone(seed) ? Number.MAX_SAFE_INTEGER : (seed) >>> 0);
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF64ToWasm0(lower, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(upper, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.psoMinimize(retptr, ptr0, len0, ptr1, len1, val3, val4, cost_fn, val5);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        if (r2) {
            throw takeFromExternrefTable0(r1);
        }
        return WasmPsoResult.__wrap(r0);
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Run PSO and return per-iteration global best (for trajectory viz).
 *
 * Same as `psoMinimize` but also returns `getHistoryPositions()` and `getHistoryCosts()`.
 * Optional `seed` (number or undefined in JS): when provided, used for the RNG; when omitted, the seed is derived from the bounds.
 * @param {Float64Array | number[]} lower
 * @param {Float64Array | number[]} upper
 * @param {number} num_particles
 * @param {number} max_iters
 * @param {Function} cost_fn
 * @param {number | null} [seed]
 * @returns {WasmPsoResultWithHistory}
 */
export function psoMinimizeWithHistory(lower, upper, num_particles, max_iters, cost_fn, seed) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val3 = +num_particles;
        const val4 = +max_iters;
        const val5 = +(isLikeNone(seed) ? Number.MAX_SAFE_INTEGER : (seed) >>> 0);
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF64ToWasm0(lower, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(upper, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.psoMinimizeWithHistory(retptr, ptr0, len0, ptr1, len1, val3, val4, cost_fn, val5);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        if (r2) {
            throw takeFromExternrefTable0(r1);
        }
        return WasmPsoResultWithHistory.__wrap(r0);
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Work on an air pump up to `x`, from the formula, in J.
 * @param {number} area
 * @param {number} length
 * @param {number} x
 * @returns {number}
 */
export function pumpWork(area, length, x) {
    const ret = wasm.pumpWork(area, length, x);
    return ret;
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
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.quatRotateVec(retptr, qw, qx, qy, qz, vx, vy, vz);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF32FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.quatToMat3(retptr, qw, qx, qy, qz);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF32FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 4, 4);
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
    const ret = wasm.rk4Ode(dydt, y0, t0, dt, n);
    return WasmOdeResult.__wrap(ret);
}

/**
 * Scalar multiply (scale) of an f32 buffer on the GPU (async).
 * Returns a Promise that resolves to Float32Array or null if GPU is not initialized.
 * @param {number} alpha
 * @param {Float32Array | number[]} a
 * @returns {Promise<any>}
 */
export function scaleF32GpuAsync(alpha, a) {
    const val2 = +alpha;
    const ptr0 = passArrayF32ToWasm0(a, wasm.__wbindgen_export);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.scaleF32GpuAsync(val2, ptr0, len0);
    return ret;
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
    const ret = wasm.secantRoot(f, x0, x1, tol, max_iter);
    return WasmRootResult.__wrap(ret);
}

/**
 * The shadow of a on the line through b: its length with a sign, the angle between a and b in
 * radians, the shadow itself, and the rest of a.
 * @param {Float64Array | number[]} a
 * @param {Float64Array | number[]} b
 * @returns {Float64Array}
 */
export function shadowOn(a, b) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(b, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.shadowOn(retptr, ptr0, len0, ptr1, len1);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * Path of a ball for an angle in degrees, x and height of each point.
 * @param {number} speed
 * @param {number} distance
 * @param {number} rise
 * @param {number} drag
 * @param {number} degrees
 * @returns {Float64Array}
 */
export function shotPath(speed, distance, rise, drag, degrees) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.shotPath(retptr, speed, distance, rise, drag, degrees);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * The tables of the simplex method for min c·x with A x = b and x ≥ 0, with A row by row. Each one has
 * 4 + m + (m + 1)(n + m + 1) numbers: whether it still looks for a start (1), what happens next (0 a
 * pivot, 1 the end, 2 no solution, 3 no limit), the row and the column of the pivot, the variable of
 * each row, and the table.
 * @param {Float64Array | number[]} c
 * @param {Float64Array | number[]} a
 * @param {Float64Array | number[]} b
 * @returns {Float64Array}
 */
export function simplexSteps(c, a, b) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        let ptr0, len0, ptr1, len1, ptr2, len2;
        try {
            ptr0 = passArrayF64ToWasm0(c, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
            ptr2 = passArrayF64ToWasm0(b, wasm.__wbindgen_export);
            len2 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr2) { wasm.__wbindgen_export3(ptr2, len2 * 8, 8); }
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.simplexSteps(retptr, ptr0, len0, ptr1, len1, ptr2, len2);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v4 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v4;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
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
    const ret = wasm.simpsonQuad(f, a, b, n);
    return ret;
}

/**
 * The singular directions of A, one after the other: σ, the share of b, the direction in the space
 * of b and the one in the space of x.
 * @param {number} rows
 * @param {number} cols
 * @param {Float64Array | number[]} a
 * @param {Float64Array | number[]} b
 * @returns {Float64Array}
 */
export function singularDirections(rows, cols, a, b) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val3 = +rows;
        const val4 = +cols;
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(b, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.singularDirections(retptr, val3, val4, ptr0, len0, ptr1, len1);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v5 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v5;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * What A x = b says about x. The first number is how many answers there are: 1 and x, 0 and the
 * row that cannot be true, or 2 for many, with one answer and the directions to the others.
 * @param {number} n
 * @param {Float64Array | number[]} a
 * @param {Float64Array | number[]} b
 * @returns {Float64Array}
 */
export function solveAnswer(n, a, b) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val3 = +n;
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(b, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.solveAnswer(retptr, val3, ptr0, len0, ptr1, len1);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v4 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v4;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * The answers for the 2ⁿ right sides whose numbers are each `error` too large or too small.
 * @param {number} n
 * @param {Float64Array | number[]} a
 * @param {Float64Array | number[]} b
 * @param {number} error
 * @returns {Float64Array}
 */
export function solveCorners(n, a, b, error) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val3 = +n;
        const val4 = +error;
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(b, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.solveCorners(retptr, val3, ptr0, len0, ptr1, len1, val4);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v5 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v5;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * The steps of Gaussian elimination on [A | b]. Each step has the five numbers of its action, the
 * original places of the n rows, the n² numbers of A and the n numbers of b.
 * @param {number} n
 * @param {Float64Array | number[]} a
 * @param {Float64Array | number[]} b
 * @returns {Float64Array}
 */
export function solveSteps(n, a, b) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val3 = +n;
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(b, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.solveSteps(retptr, val3, ptr0, len0, ptr1, len1);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v4 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v4;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * A matrix between the world (`amount` 0) and the cube of the projection (`amount` 1), which gets
 * edges of `2 * half`. Its result needs the division by w.
 * @param {WasmMatrix32} view
 * @param {WasmMatrix32} projection
 * @param {number} amount
 * @param {number} half
 * @returns {WasmMatrix32}
 */
export function squeezeMatrix(view, projection, amount, half) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        _assertClass(view, WasmMatrix32);
        _assertClass(projection, WasmMatrix32);
        wasm.squeezeMatrix(retptr, view.__wbg_ptr, projection.__wbg_ptr, amount, half);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        if (r2) {
            throw takeFromExternrefTable0(r1);
        }
        return WasmMatrix32.__wrap(r0);
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * How a loop over a matrix touches memory. Six numbers for each step: row, column, position in
 * memory, 1 if the number was in the cache and 0 if its line had to be fetched, the number of the
 * line, and the line that left the cache (-1 if none did).
 * @param {number} rows
 * @param {number} cols
 * @param {boolean} row_major
 * @param {boolean} by_row
 * @param {number} per_line
 * @param {number} capacity
 * @returns {Int32Array}
 */
export function storageWalk(rows, cols, row_major, by_row, per_line, capacity) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.storageWalk(retptr, rows, cols, row_major, by_row, per_line, capacity);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v1 = getArrayI32FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 4, 4);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * The number that is stored for `x`, and the distance to the next greater one.
 * @param {number} x
 * @param {boolean} double
 * @returns {Float64Array}
 */
export function storedNumber(x, double) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.storedNumber(retptr, x, double);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * A net of `columns` × `rows` knots that is pulled tight above the heights `limits`, found by L-BFGS-B
 * with one unknown for each knot. The knots at the edge stay at the heights of `start`; with one row,
 * it is a rope with two ends. Each step has the energy of the net, how many knots touch their limit,
 * and all heights.
 * @param {number} columns
 * @param {number} rows
 * @param {Float64Array | number[]} start
 * @param {Float64Array | number[]} limits
 * @param {number} max_steps
 * @returns {Float64Array}
 */
export function tightNet(columns, rows, start, limits, max_steps) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val3 = +columns;
        const val4 = +rows;
        const val5 = +max_steps;
        let ptr0, len0, ptr1, len1;
        try {
            ptr0 = passArrayF64ToWasm0(start, wasm.__wbindgen_export);
            len0 = WASM_VECTOR_LEN;
            ptr1 = passArrayF64ToWasm0(limits, wasm.__wbindgen_export);
            len1 = WASM_VECTOR_LEN;
        } catch (e) {
            if (ptr1) { wasm.__wbindgen_export3(ptr1, len1 * 8, 8); }
            if (ptr0) { wasm.__wbindgen_export3(ptr0, len0 * 8, 8); }
            throw e;
        }
        wasm.tightNet(retptr, val3, val4, ptr0, len0, ptr1, len1, val5);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v6 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v6;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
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
    const ret = wasm.trapezoidalQuad(f, a, b, n);
    return ret;
}

/**
 * Tukey window. Alpha in [0, 1]: 0=rectangular, 1=Hann.
 * @param {number} len
 * @param {number} alpha
 * @returns {Float64Array}
 */
export function tukey(len, alpha) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.tukey(retptr, len, alpha);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * A 2 × 2 matrix as turn, stretch and turn: angle of the first turn, the two singular values, −1 if
 * it also mirrors, and the angle of the last turn.
 * @param {Float64Array | number[]} a
 * @returns {Float64Array}
 */
export function turnStretchTurn(a) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const ptr0 = passArrayF64ToWasm0(a, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.turnStretchTurn(retptr, ptr0, len0);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var r2 = getDataViewMemory0().getInt32(retptr + 4 * 2, true);
        var r3 = getDataViewMemory0().getInt32(retptr + 4 * 3, true);
        if (r3) {
            throw takeFromExternrefTable0(r2);
        }
        var v2 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v2;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * A flat robot arm with two links of the lengths `l1` and `l2`, and joint angles in radians.
 * Returns the elbow, the hand and the Jacobian (row by row), 8 numbers.
 * @param {number} l1
 * @param {number} l2
 * @param {number} shoulder
 * @param {number} elbow
 * @returns {Float64Array}
 */
export function twoLinkArm(l1, l2, shoulder, elbow) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.twoLinkArm(retptr, l1, l2, shoulder, elbow);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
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
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.vec3Cross(retptr, ax, ay, az, bx, by, bz);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF32FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 4, 4);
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

/**
 * Rim of a wheel that is `distance` away from the origin: x and y of each point, as seen from its
 * center.
 * @param {number} distance
 * @param {number} radius
 * @param {number} turn
 * @param {number} points
 * @param {boolean} double
 * @returns {Float64Array}
 */
export function wheelRim(distance, radius, turn, points, double) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.wheelRim(retptr, distance, radius, turn, points, double);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v1 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v1;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

/**
 * The signal wound around a circle, as (re, im) for each sample.
 * @param {Float64Array | number[]} signal
 * @param {number} turns
 * @returns {Float64Array}
 */
export function winding(signal, turns) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        const val2 = +turns;
        const ptr0 = passArrayF64ToWasm0(signal, wasm.__wbindgen_export);
        const len0 = WASM_VECTOR_LEN;
        wasm.winding(retptr, ptr0, len0, val2);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        var v3 = getArrayF64FromWasm0(r0, r1).slice();
        wasm.__wbindgen_export3(r0, r1 * 8, 8);
        return v3;
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}
function __wbg_get_imports() {
    const import0 = {
        __proto__: null,
        __wbg_Error_562e9416b3d784fb: function(arg0, arg1) {
            const ret = Error(getStringFromWasm0(arg0, arg1));
            return ret;
        },
        __wbg_Window_2eea0e8c11667edf: function(arg0) {
            const ret = arg0.Window;
            return ret;
        },
        __wbg_WorkerGlobalScope_3c7dac1200510f9e: function(arg0) {
            const ret = arg0.WorkerGlobalScope;
            return ret;
        },
        __wbg___wbindgen_debug_string_dc1dadd35b3e7e2d: function(arg0, arg1) {
            const ret = debugString(arg1);
            const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            const len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 1, len1, true);
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 0, ptr1, true);
        },
        __wbg___wbindgen_is_function_4c000aa02c8b9599: function(arg0) {
            const ret = typeof(arg0) === 'function';
            return ret;
        },
        __wbg___wbindgen_is_null_8442f39dfd49072b: function(arg0) {
            const ret = arg0 === null;
            return ret;
        },
        __wbg___wbindgen_is_undefined_d7900680c4b516fa: function(arg0) {
            const ret = arg0 === undefined;
            return ret;
        },
        __wbg___wbindgen_number_get_b43464d9a51bf96f: function(arg0, arg1) {
            const obj = arg1;
            const ret = typeof(obj) === 'number' ? obj : undefined;
            getDataViewMemory0().setFloat64((arg0 >>> 0) + 8 * 1, isLikeNone(ret) ? 0 : ret, true);
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 0, !isLikeNone(ret), true);
        },
        __wbg___wbindgen_throw_a69a1cfc42edeaa0: function(arg0, arg1) {
            throw new Error(getStringFromWasm0(arg0, arg1));
        },
        __wbg__wbg_cb_unref_9baf4a35d4541521: function(arg0) {
            arg0._wbg_cb_unref();
        },
        __wbg_beginComputePass_217b869c92423fd3: function(arg0, arg1) {
            const ret = arg0.beginComputePass(arg1);
            return ret;
        },
        __wbg_call_1ed2cbd31c4fe009: function() { return handleError(function (arg0, arg1, arg2, arg3) {
            const ret = arg0.call(arg1, arg2, arg3);
            return ret;
        }, arguments); },
        __wbg_call_a3262fb19e5defc3: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = arg0.call(arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_configure_508f3035b606bb74: function() { return handleError(function (arg0, arg1) {
            arg0.configure(arg1);
        }, arguments); },
        __wbg_copyBufferToBuffer_058fe5a11db95e39: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4) {
            arg0.copyBufferToBuffer(arg1, arg2, arg3, arg4);
        }, arguments); },
        __wbg_copyBufferToBuffer_ab515d9e18aba1b2: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5) {
            arg0.copyBufferToBuffer(arg1, arg2, arg3, arg4, arg5);
        }, arguments); },
        __wbg_createBindGroupLayout_db62c0c8d59c1362: function() { return handleError(function (arg0, arg1) {
            const ret = arg0.createBindGroupLayout(arg1);
            return ret;
        }, arguments); },
        __wbg_createBindGroup_e6598a031aa86476: function(arg0, arg1) {
            const ret = arg0.createBindGroup(arg1);
            return ret;
        },
        __wbg_createBuffer_abdff9466d60b4ee: function() { return handleError(function (arg0, arg1) {
            const ret = arg0.createBuffer(arg1);
            return ret;
        }, arguments); },
        __wbg_createCommandEncoder_2bf53c21b5947b1d: function(arg0, arg1) {
            const ret = arg0.createCommandEncoder(arg1);
            return ret;
        },
        __wbg_createComputePipeline_52bc43fee5ce6adb: function(arg0, arg1) {
            const ret = arg0.createComputePipeline(arg1);
            return ret;
        },
        __wbg_createPipelineLayout_cfa06d2b432b7035: function(arg0, arg1) {
            const ret = arg0.createPipelineLayout(arg1);
            return ret;
        },
        __wbg_createShaderModule_e97d2748d02dfa91: function(arg0, arg1) {
            const ret = arg0.createShaderModule(arg1);
            return ret;
        },
        __wbg_destroy_8a62fca90b215bdb: function(arg0) {
            arg0.destroy();
        },
        __wbg_dispatchWorkgroups_cc6e45e0753d875d: function(arg0, arg1, arg2, arg3) {
            arg0.dispatchWorkgroups(arg1 >>> 0, arg2 >>> 0, arg3 >>> 0);
        },
        __wbg_end_aca75d4ac2b04bad: function(arg0) {
            arg0.end();
        },
        __wbg_finish_19a97d34cce03dd8: function(arg0, arg1) {
            const ret = arg0.finish(arg1);
            return ret;
        },
        __wbg_finish_8642c0ffd4348612: function(arg0) {
            const ret = arg0.finish();
            return ret;
        },
        __wbg_getContext_52ce4bcb04b63dca: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = arg0.getContext(getStringFromWasm0(arg1, arg2));
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        }, arguments); },
        __wbg_getMappedRange_7793601815075041: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = arg0.getMappedRange(arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_get_index_1d73e02025e344b0: function(arg0, arg1) {
            const ret = arg0[arg1 >>> 0];
            return ret;
        },
        __wbg_gpu_d3192d6ec3a8dfb0: function(arg0) {
            const ret = arg0.gpu;
            return ret;
        },
        __wbg_instanceof_Float64Array_95b0d7ad1103ff3c: function(arg0) {
            let result;
            try {
                result = arg0 instanceof Float64Array;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_label_41404e58f675de82: function(arg0, arg1) {
            const ret = arg1.label;
            const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_export, wasm.__wbindgen_export2);
            const len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 1, len1, true);
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 0, ptr1, true);
        },
        __wbg_length_6aff8fe3b517f5ec: function(arg0) {
            const ret = arg0.length;
            return ret;
        },
        __wbg_length_f910e4387e9c59ad: function(arg0) {
            const ret = arg0.length;
            return ret;
        },
        __wbg_limits_217740ad49b007bc: function(arg0) {
            const ret = arg0.limits;
            return ret;
        },
        __wbg_limits_2a594a4714068364: function(arg0) {
            const ret = arg0.limits;
            return ret;
        },
        __wbg_mapAsync_ce2b6eca2cec92cb: function(arg0, arg1, arg2, arg3) {
            const ret = arg0.mapAsync(arg1 >>> 0, arg2, arg3);
            return ret;
        },
        __wbg_maxBindGroupsPlusVertexBuffers_10dc68261d86255f: function(arg0) {
            const ret = arg0.maxBindGroupsPlusVertexBuffers;
            return ret;
        },
        __wbg_maxBindGroups_5891004bb0ead0d3: function(arg0) {
            const ret = arg0.maxBindGroups;
            return ret;
        },
        __wbg_maxBindingsPerBindGroup_c923a00c206afc1d: function(arg0) {
            const ret = arg0.maxBindingsPerBindGroup;
            return ret;
        },
        __wbg_maxBufferSize_4dc582b84f35b452: function(arg0) {
            const ret = arg0.maxBufferSize;
            return ret;
        },
        __wbg_maxColorAttachmentBytesPerSample_36c5e897e052d205: function(arg0) {
            const ret = arg0.maxColorAttachmentBytesPerSample;
            return ret;
        },
        __wbg_maxColorAttachments_ff23b26e06544226: function(arg0) {
            const ret = arg0.maxColorAttachments;
            return ret;
        },
        __wbg_maxComputeInvocationsPerWorkgroup_18eefb5aa0d4729c: function(arg0) {
            const ret = arg0.maxComputeInvocationsPerWorkgroup;
            return ret;
        },
        __wbg_maxComputeWorkgroupSizeX_1d2702ced49c81ee: function(arg0) {
            const ret = arg0.maxComputeWorkgroupSizeX;
            return ret;
        },
        __wbg_maxComputeWorkgroupSizeY_e69c4a7a3dcf643b: function(arg0) {
            const ret = arg0.maxComputeWorkgroupSizeY;
            return ret;
        },
        __wbg_maxComputeWorkgroupSizeZ_c64537dd6d429659: function(arg0) {
            const ret = arg0.maxComputeWorkgroupSizeZ;
            return ret;
        },
        __wbg_maxComputeWorkgroupStorageSize_a64e2260457552c3: function(arg0) {
            const ret = arg0.maxComputeWorkgroupStorageSize;
            return ret;
        },
        __wbg_maxComputeWorkgroupsPerDimension_cd44fb38897441be: function(arg0) {
            const ret = arg0.maxComputeWorkgroupsPerDimension;
            return ret;
        },
        __wbg_maxDynamicStorageBuffersPerPipelineLayout_0f7a4ebc038d1bd5: function(arg0) {
            const ret = arg0.maxDynamicStorageBuffersPerPipelineLayout;
            return ret;
        },
        __wbg_maxDynamicUniformBuffersPerPipelineLayout_e206396c89eae2bc: function(arg0) {
            const ret = arg0.maxDynamicUniformBuffersPerPipelineLayout;
            return ret;
        },
        __wbg_maxInterStageShaderVariables_acb3b503d423a119: function(arg0) {
            const ret = arg0.maxInterStageShaderVariables;
            return ret;
        },
        __wbg_maxSampledTexturesPerShaderStage_9cad5010c7e6b12c: function(arg0) {
            const ret = arg0.maxSampledTexturesPerShaderStage;
            return ret;
        },
        __wbg_maxSamplersPerShaderStage_d374babc6b0bec10: function(arg0) {
            const ret = arg0.maxSamplersPerShaderStage;
            return ret;
        },
        __wbg_maxStorageBufferBindingSize_de9dac1adf65a8d9: function(arg0) {
            const ret = arg0.maxStorageBufferBindingSize;
            return ret;
        },
        __wbg_maxStorageBuffersInFragmentStage_d6eb21492a980305: function(arg0) {
            const ret = arg0.maxStorageBuffersInFragmentStage;
            return ret;
        },
        __wbg_maxStorageBuffersInVertexStage_64158125beb817cb: function(arg0) {
            const ret = arg0.maxStorageBuffersInVertexStage;
            return ret;
        },
        __wbg_maxStorageBuffersPerShaderStage_d6666b36d8a58c4c: function(arg0) {
            const ret = arg0.maxStorageBuffersPerShaderStage;
            return ret;
        },
        __wbg_maxStorageTexturesInFragmentStage_41166a530778c580: function(arg0) {
            const ret = arg0.maxStorageTexturesInFragmentStage;
            return ret;
        },
        __wbg_maxStorageTexturesInVertexStage_c4756948aa1dbdd0: function(arg0) {
            const ret = arg0.maxStorageTexturesInVertexStage;
            return ret;
        },
        __wbg_maxStorageTexturesPerShaderStage_e680d021dd03ac70: function(arg0) {
            const ret = arg0.maxStorageTexturesPerShaderStage;
            return ret;
        },
        __wbg_maxTextureArrayLayers_58e9d2886a4b0add: function(arg0) {
            const ret = arg0.maxTextureArrayLayers;
            return ret;
        },
        __wbg_maxTextureDimension1D_5a1e99864203f07b: function(arg0) {
            const ret = arg0.maxTextureDimension1D;
            return ret;
        },
        __wbg_maxTextureDimension2D_aa34e0d100f5a7f2: function(arg0) {
            const ret = arg0.maxTextureDimension2D;
            return ret;
        },
        __wbg_maxTextureDimension3D_6aaea51c6d7a9419: function(arg0) {
            const ret = arg0.maxTextureDimension3D;
            return ret;
        },
        __wbg_maxUniformBufferBindingSize_37848d298b8c6776: function(arg0) {
            const ret = arg0.maxUniformBufferBindingSize;
            return ret;
        },
        __wbg_maxUniformBuffersPerShaderStage_492a0b7cb16b7933: function(arg0) {
            const ret = arg0.maxUniformBuffersPerShaderStage;
            return ret;
        },
        __wbg_maxVertexAttributes_0c72c6ed8119a209: function(arg0) {
            const ret = arg0.maxVertexAttributes;
            return ret;
        },
        __wbg_maxVertexBufferArrayStride_4aafc891cbb65b62: function(arg0) {
            const ret = arg0.maxVertexBufferArrayStride;
            return ret;
        },
        __wbg_maxVertexBuffers_38953892261a41bf: function(arg0) {
            const ret = arg0.maxVertexBuffers;
            return ret;
        },
        __wbg_minStorageBufferOffsetAlignment_6a3c39f4ad7f4951: function(arg0) {
            const ret = arg0.minStorageBufferOffsetAlignment;
            return ret;
        },
        __wbg_minUniformBufferOffsetAlignment_69446cf939c0dbd6: function(arg0) {
            const ret = arg0.minUniformBufferOffsetAlignment;
            return ret;
        },
        __wbg_navigator_23cd02b802c98eee: function(arg0) {
            const ret = arg0.navigator;
            return ret;
        },
        __wbg_navigator_7fc364f1deea8613: function(arg0) {
            const ret = arg0.navigator;
            return ret;
        },
        __wbg_new_6c8302ee24a11b7b: function() {
            const ret = new Object();
            return ret;
        },
        __wbg_new_814b620467f04fed: function() { return handleError(function (arg0, arg1) {
            const ret = new OffscreenCanvas(arg0 >>> 0, arg1 >>> 0);
            return ret;
        }, arguments); },
        __wbg_new_from_slice_4bd4024164ba6f8a: function(arg0, arg1) {
            const ret = new Float64Array(getArrayF64FromWasm0(arg0, arg1));
            return ret;
        },
        __wbg_new_typed_53e9d24a6676363a: function() {
            const ret = new Object();
            return ret;
        },
        __wbg_new_typed_f67d2741c99cb848: function(arg0, arg1) {
            try {
                var state0 = {a: arg0, b: arg1};
                var cb0 = (arg0, arg1) => {
                    const a = state0.a;
                    state0.a = 0;
                    try {
                        return __wasm_bindgen_func_elem_2923(a, state0.b, arg0, arg1);
                    } finally {
                        state0.a = a;
                    }
                };
                const ret = new Promise(cb0);
                return ret;
            } finally {
                state0.a = 0;
            }
        },
        __wbg_new_with_byte_offset_and_length_0449c8b02235ea1c: function(arg0, arg1, arg2) {
            const ret = new Uint8Array(arg0, arg1 >>> 0, arg2 >>> 0);
            return ret;
        },
        __wbg_new_with_length_5291d22f077a937f: function(arg0) {
            const ret = new Float64Array(arg0 >>> 0);
            return ret;
        },
        __wbg_new_with_length_b48048cd23ad86d6: function(arg0) {
            const ret = new Float32Array(arg0 >>> 0);
            return ret;
        },
        __wbg_now_8061cc989d697c69: function() {
            const ret = performance.now();
            return ret;
        },
        __wbg_onSubmittedWorkDone_c3071df8f9e882bb: function(arg0) {
            const ret = arg0.onSubmittedWorkDone();
            return ret;
        },
        __wbg_prototypesetcall_252d83ed817b27c3: function(arg0, arg1, arg2) {
            Float64Array.prototype.set.call(getArrayF64FromWasm0(arg0, arg1), arg2);
        },
        __wbg_prototypesetcall_bbd428f999d16198: function(arg0, arg1, arg2) {
            Uint8Array.prototype.set.call(getArrayU8FromWasm0(arg0, arg1), arg2);
        },
        __wbg_queueMicrotask_843aafe15bfde377: function(arg0) {
            queueMicrotask(arg0);
        },
        __wbg_queueMicrotask_ecc9d783687d74a2: function(arg0) {
            const ret = arg0.queueMicrotask;
            return ret;
        },
        __wbg_queue_2fe18f51dae24ad8: function(arg0) {
            const ret = arg0.queue;
            return ret;
        },
        __wbg_reject_4d05f0f5a3f3f8cd: function(arg0) {
            const ret = Promise.reject(arg0);
            return ret;
        },
        __wbg_requestAdapter_585159593620fb46: function(arg0, arg1) {
            const ret = arg0.requestAdapter(arg1);
            return ret;
        },
        __wbg_requestDevice_e45d8656c8ce010d: function(arg0, arg1) {
            const ret = arg0.requestDevice(arg1);
            return ret;
        },
        __wbg_resolve_7beb272f3dce1fba: function(arg0) {
            const ret = Promise.resolve(arg0);
            return ret;
        },
        __wbg_setBindGroup_88b7fb085437fb4e: function(arg0, arg1, arg2) {
            arg0.setBindGroup(arg1 >>> 0, arg2);
        },
        __wbg_setBindGroup_cf21e26b898ea560: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6) {
            arg0.setBindGroup(arg1 >>> 0, arg2, getArrayU32FromWasm0(arg3, arg4), arg5, arg6 >>> 0);
        }, arguments); },
        __wbg_setPipeline_03892baf5dd74a5d: function(arg0, arg1) {
            arg0.setPipeline(arg1);
        },
        __wbg_set_3912bdb7f7ef34c4: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = Reflect.set(arg0, arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_set_80275bc2d2b1b3b5: function(arg0, arg1, arg2) {
            arg0.set(getArrayF64FromWasm0(arg1, arg2));
        },
        __wbg_set_97747964ef13481b: function(arg0, arg1, arg2) {
            arg0.set(arg1, arg2 >>> 0);
        },
        __wbg_set_access_765ccaa76b436f54: function(arg0, arg1) {
            arg0.access = __wbindgen_enum_GpuStorageTextureAccess[arg1];
        },
        __wbg_set_beginning_of_pass_write_index_edbd356340a505b2: function(arg0, arg1) {
            arg0.beginningOfPassWriteIndex = arg1 >>> 0;
        },
        __wbg_set_bind_group_layouts_5329f6a47819b2e9: function(arg0, arg1, arg2) {
            arg0.bindGroupLayouts = getArrayJsValueViewFromWasm0(arg1, arg2);
        },
        __wbg_set_binding_2a0bed71de1fe704: function(arg0, arg1) {
            arg0.binding = arg1 >>> 0;
        },
        __wbg_set_binding_3d9d4b7a26fe2e2e: function(arg0, arg1) {
            arg0.binding = arg1 >>> 0;
        },
        __wbg_set_buffer_49291c4c965118d4: function(arg0, arg1) {
            arg0.buffer = arg1;
        },
        __wbg_set_buffer_f3cfae17d1ada91e: function(arg0, arg1) {
            arg0.buffer = arg1;
        },
        __wbg_set_code_b90c14daa54c8978: function(arg0, arg1, arg2) {
            arg0.code = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_compute_5aafda558b85703e: function(arg0, arg1) {
            arg0.compute = arg1;
        },
        __wbg_set_default_queue_36841423ab02cc9c: function(arg0, arg1) {
            arg0.defaultQueue = arg1;
        },
        __wbg_set_device_e1989a9753656b32: function(arg0, arg1) {
            arg0.device = arg1;
        },
        __wbg_set_end_of_pass_write_index_0dd598186753cc51: function(arg0, arg1) {
            arg0.endOfPassWriteIndex = arg1 >>> 0;
        },
        __wbg_set_entries_83553e0d824e7225: function(arg0, arg1, arg2) {
            arg0.entries = getArrayJsValueViewFromWasm0(arg1, arg2);
        },
        __wbg_set_entries_a81c802d23f96bf0: function(arg0, arg1, arg2) {
            arg0.entries = getArrayJsValueViewFromWasm0(arg1, arg2);
        },
        __wbg_set_entry_point_f6c84d10001d439f: function(arg0, arg1, arg2) {
            arg0.entryPoint = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_external_texture_13401fa1bd40c47a: function(arg0, arg1) {
            arg0.externalTexture = arg1;
        },
        __wbg_set_format_529223e60c23e379: function(arg0, arg1) {
            arg0.format = __wbindgen_enum_GpuTextureFormat[arg1];
        },
        __wbg_set_format_866d67f28c039002: function(arg0, arg1) {
            arg0.format = __wbindgen_enum_GpuTextureFormat[arg1];
        },
        __wbg_set_has_dynamic_offset_164fb4a2b4721362: function(arg0, arg1) {
            arg0.hasDynamicOffset = arg1 !== 0;
        },
        __wbg_set_index_c834f98e09067efa: function(arg0, arg1, arg2) {
            arg0[arg1 >>> 0] = arg2;
        },
        __wbg_set_label_1e222b35c5da959d: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_28b02734f1f03ead: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_3128cf7873e92d5b: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_496e885ab069e462: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_510a72e0966ccd97: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_57f38231237c863c: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_5b17d3ac9a5e25bc: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_62dea017efeb3cd5: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_7f5e4047ed2f8586: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_bf0ea6dd771be417: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_label_bf51a1d84477ec41: function(arg0, arg1, arg2) {
            arg0.label = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_layout_b6354d9656935a96: function(arg0, arg1) {
            arg0.layout = arg1;
        },
        __wbg_set_layout_d8388bf40a3a730e: function(arg0, arg1) {
            arg0.layout = arg1;
        },
        __wbg_set_layout_gpu_auto_layout_mode_e47bd2855a716f51: function(arg0, arg1) {
            arg0.layout = __wbindgen_enum_GpuAutoLayoutMode[arg1];
        },
        __wbg_set_mapped_at_creation_0616361b10981ac1: function(arg0, arg1) {
            arg0.mappedAtCreation = arg1 !== 0;
        },
        __wbg_set_min_binding_size_f64_d8b4e8185b1ce74d: function(arg0, arg1) {
            arg0.minBindingSize = arg1;
        },
        __wbg_set_module_f147ed4a69e3be88: function(arg0, arg1) {
            arg0.module = arg1;
        },
        __wbg_set_multisampled_d6ed016fc0043a05: function(arg0, arg1) {
            arg0.multisampled = arg1 !== 0;
        },
        __wbg_set_offset_f64_0a6e44a63de4bac0: function(arg0, arg1) {
            arg0.offset = arg1;
        },
        __wbg_set_power_preference_5c924792c0b7d1a5: function(arg0, arg1) {
            arg0.powerPreference = __wbindgen_enum_GpuPowerPreference[arg1];
        },
        __wbg_set_query_set_ecc6d618eba8d470: function(arg0, arg1) {
            arg0.querySet = arg1;
        },
        __wbg_set_required_features_c44faf98b88d8c08: function(arg0, arg1, arg2) {
            arg0.requiredFeatures = getArrayJsValueViewFromWasm0(arg1, arg2);
        },
        __wbg_set_required_limits_e2c075dba989e66d: function(arg0, arg1) {
            arg0.requiredLimits = arg1;
        },
        __wbg_set_resource_e4f3d29c3864a285: function(arg0, arg1) {
            arg0.resource = arg1;
        },
        __wbg_set_resource_gpu_buffer_binding_f2479c87d3e760af: function(arg0, arg1) {
            arg0.resource = arg1;
        },
        __wbg_set_resource_gpu_external_texture_e8df66e0fcb42bd6: function(arg0, arg1) {
            arg0.resource = arg1;
        },
        __wbg_set_resource_gpu_texture_view_8bb84664b75cd0f5: function(arg0, arg1) {
            arg0.resource = arg1;
        },
        __wbg_set_sample_type_211f00b57d41bf06: function(arg0, arg1) {
            arg0.sampleType = __wbindgen_enum_GpuTextureSampleType[arg1];
        },
        __wbg_set_sampler_23763dc73f0bab3d: function(arg0, arg1) {
            arg0.sampler = arg1;
        },
        __wbg_set_size_f64_022e714b45b83beb: function(arg0, arg1) {
            arg0.size = arg1;
        },
        __wbg_set_size_f64_9f13972c2ee3222a: function(arg0, arg1) {
            arg0.size = arg1;
        },
        __wbg_set_storage_texture_9c4a1180856c82b6: function(arg0, arg1) {
            arg0.storageTexture = arg1;
        },
        __wbg_set_texture_996d791f1f9a8b68: function(arg0, arg1) {
            arg0.texture = arg1;
        },
        __wbg_set_timestamp_writes_0e7636ef4635ad55: function(arg0, arg1) {
            arg0.timestampWrites = arg1;
        },
        __wbg_set_type_31e20f0b61e50f2e: function(arg0, arg1) {
            arg0.type = __wbindgen_enum_GpuSamplerBindingType[arg1];
        },
        __wbg_set_type_8dbdcbfa0280e69f: function(arg0, arg1) {
            arg0.type = __wbindgen_enum_GpuBufferBindingType[arg1];
        },
        __wbg_set_usage_c8b7e3dd0386c7f2: function(arg0, arg1) {
            arg0.usage = arg1 >>> 0;
        },
        __wbg_set_view_dimension_5ea01bec4c723843: function(arg0, arg1) {
            arg0.viewDimension = __wbindgen_enum_GpuTextureViewDimension[arg1];
        },
        __wbg_set_view_dimension_9f23d7f33f12b18f: function(arg0, arg1) {
            arg0.viewDimension = __wbindgen_enum_GpuTextureViewDimension[arg1];
        },
        __wbg_set_visibility_d8ea3574e0e137eb: function(arg0, arg1) {
            arg0.visibility = arg1 >>> 0;
        },
        __wbg_static_accessor_GLOBAL_5b59c807dad946c8: function() {
            const ret = typeof global === 'undefined' ? undefined : global;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_static_accessor_GLOBAL_THIS_50347cf7bb427660: function() {
            const ret = typeof globalThis === 'undefined' ? undefined : globalThis;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_static_accessor_SELF_88fdba72e177fcf4: function() {
            const ret = typeof self === 'undefined' ? undefined : self;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_static_accessor_WINDOW_7cd050778d82f47e: function() {
            const ret = typeof window === 'undefined' ? undefined : window;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_submit_8d87f9cb410e6352: function(arg0, arg1, arg2) {
            arg0.submit(getArrayJsValueViewFromWasm0(arg1, arg2));
        },
        __wbg_then_50c4cf7c4d3bbb80: function(arg0, arg1, arg2) {
            const ret = arg0.then(arg1, arg2);
            return ret;
        },
        __wbg_then_e2c8d38f1d0ac48e: function(arg0, arg1) {
            const ret = arg0.then(arg1);
            return ret;
        },
        __wbg_unconfigure_9b44be57c8467275: function(arg0) {
            arg0.unconfigure();
        },
        __wbg_unmap_48f231ef442cb798: function(arg0) {
            arg0.unmap();
        },
        __wbg_wasmmatrix32_new: function(arg0) {
            const ret = WasmMatrix32.__wrap(arg0);
            return ret;
        },
        __wbg_wasmsvd_new: function(arg0) {
            const ret = WasmSvd.__wrap(arg0);
            return ret;
        },
        __wbg_writeBuffer_9e17fa50d69736ec: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4, arg5, arg6) {
            arg0.writeBuffer(arg1, arg2, getArrayU8FromWasm0(arg3, arg4), arg5, arg6);
        }, arguments); },
        __wbindgen_generic_0000000000000001: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [Externref], shim_idx: 277, ret: Result(Unit), inner_ret: Some(Result(Unit)) }, mutable: true }) -> Externref`.
            const ret = makeMutClosure(arg0, arg1, __wasm_bindgen_func_elem_2906);
            return ret;
        },
        __wbindgen_generic_0000000000000002: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [NamedExternref("GPUDevice")], shim_idx: 237, ret: Result(Unit), inner_ret: Some(Result(Unit)) }, mutable: true }) -> Externref`.
            const ret = makeMutClosure(arg0, arg1, __wasm_bindgen_func_elem_1889);
            return ret;
        },
        __wbindgen_generic_0000000000000003: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [NamedExternref("any")], shim_idx: 237, ret: Result(Unit), inner_ret: Some(Result(Unit)) }, mutable: true }) -> Externref`.
            const ret = makeMutClosure(arg0, arg1, __wasm_bindgen_func_elem_1889_468);
            return ret;
        },
        __wbindgen_generic_0000000000000004: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [NamedExternref("undefined")], shim_idx: 237, ret: Result(Unit), inner_ret: Some(Result(Unit)) }, mutable: true }) -> Externref`.
            const ret = makeMutClosure(arg0, arg1, __wasm_bindgen_func_elem_1889_469);
            return ret;
        },
        __wbindgen_generic_0000000000000005: function(arg0) {
            // Cast intrinsic for `F64 -> Externref`.
            const ret = arg0;
            return ret;
        },
        __wbindgen_generic_0000000000000006: function(arg0, arg1) {
            // Cast intrinsic for `Ref(Slice(U8)) -> NamedExternref("Uint8Array")`.
            const ret = getArrayU8FromWasm0(arg0, arg1);
            return ret;
        },
        __wbindgen_generic_0000000000000007: function(arg0, arg1) {
            // Cast intrinsic for `Ref(String) -> Externref`.
            const ret = getStringFromWasm0(arg0, arg1);
            return ret;
        },
        __wbindgen_init_externref_table: function() {
            const table = wasm.__wbindgen_externrefs;
            table.set(0, undefined);
            table.set(1024, undefined);
            table.set(1025, null);
            table.set(1026, true);
            table.set(1027, false);
        },
    };
    return {
        __proto__: null,
        "./mathlib_bg.js": import0,
    };
}

function __wasm_bindgen_func_elem_2923(arg0, arg1, arg2, arg3) {
    wasm.__wasm_bindgen_func_elem_2923(arg0, arg1, arg2, arg3);
}

function __wasm_bindgen_func_elem_2906(arg0, arg1, arg2) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.__wasm_bindgen_func_elem_2906(retptr, arg0, arg1, arg2);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        if (r1) {
            throw takeFromExternrefTable0(r0);
        }
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

function __wasm_bindgen_func_elem_1889(arg0, arg1, arg2) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.__wasm_bindgen_func_elem_1889(retptr, arg0, arg1, arg2);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        if (r1) {
            throw takeFromExternrefTable0(r0);
        }
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

function __wasm_bindgen_func_elem_1889_468(arg0, arg1, arg2) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.__wasm_bindgen_func_elem_1889_468(retptr, arg0, arg1, arg2);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        if (r1) {
            throw takeFromExternrefTable0(r0);
        }
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}

function __wasm_bindgen_func_elem_1889_469(arg0, arg1, arg2) {
    try {
        const retptr = wasm.__wbindgen_add_to_stack_pointer(-16) >>> 0;
        wasm.__wasm_bindgen_func_elem_1889_469(retptr, arg0, arg1, arg2);
        var r0 = getDataViewMemory0().getInt32(retptr + 4 * 0, true);
        var r1 = getDataViewMemory0().getInt32(retptr + 4 * 1, true);
        if (r1) {
            throw takeFromExternrefTable0(r0);
        }
    } finally {
        wasm.__wbindgen_add_to_stack_pointer(16);
    }
}


const __wbindgen_enum_GpuAutoLayoutMode = ["auto"];


const __wbindgen_enum_GpuBufferBindingType = ["uniform", "storage", "read-only-storage"];


const __wbindgen_enum_GpuPowerPreference = ["low-power", "high-performance"];


const __wbindgen_enum_GpuSamplerBindingType = ["filtering", "non-filtering", "comparison"];


const __wbindgen_enum_GpuStorageTextureAccess = ["write-only", "read-only", "read-write"];


const __wbindgen_enum_GpuTextureFormat = ["r8unorm", "r8snorm", "r8uint", "r8sint", "r16unorm", "r16snorm", "r16uint", "r16sint", "r16float", "rg8unorm", "rg8snorm", "rg8uint", "rg8sint", "r32uint", "r32sint", "r32float", "rg16unorm", "rg16snorm", "rg16uint", "rg16sint", "rg16float", "rgba8unorm", "rgba8unorm-srgb", "rgba8snorm", "rgba8uint", "rgba8sint", "bgra8unorm", "bgra8unorm-srgb", "rgb9e5ufloat", "rgb10a2uint", "rgb10a2unorm", "rg11b10ufloat", "rg32uint", "rg32sint", "rg32float", "rgba16unorm", "rgba16snorm", "rgba16uint", "rgba16sint", "rgba16float", "rgba32uint", "rgba32sint", "rgba32float", "stencil8", "depth16unorm", "depth24plus", "depth24plus-stencil8", "depth32float", "depth32float-stencil8", "bc1-rgba-unorm", "bc1-rgba-unorm-srgb", "bc2-rgba-unorm", "bc2-rgba-unorm-srgb", "bc3-rgba-unorm", "bc3-rgba-unorm-srgb", "bc4-r-unorm", "bc4-r-snorm", "bc5-rg-unorm", "bc5-rg-snorm", "bc6h-rgb-ufloat", "bc6h-rgb-float", "bc7-rgba-unorm", "bc7-rgba-unorm-srgb", "etc2-rgb8unorm", "etc2-rgb8unorm-srgb", "etc2-rgb8a1unorm", "etc2-rgb8a1unorm-srgb", "etc2-rgba8unorm", "etc2-rgba8unorm-srgb", "eac-r11unorm", "eac-r11snorm", "eac-rg11unorm", "eac-rg11snorm", "astc-4x4-unorm", "astc-4x4-unorm-srgb", "astc-5x4-unorm", "astc-5x4-unorm-srgb", "astc-5x5-unorm", "astc-5x5-unorm-srgb", "astc-6x5-unorm", "astc-6x5-unorm-srgb", "astc-6x6-unorm", "astc-6x6-unorm-srgb", "astc-8x5-unorm", "astc-8x5-unorm-srgb", "astc-8x6-unorm", "astc-8x6-unorm-srgb", "astc-8x8-unorm", "astc-8x8-unorm-srgb", "astc-10x5-unorm", "astc-10x5-unorm-srgb", "astc-10x6-unorm", "astc-10x6-unorm-srgb", "astc-10x8-unorm", "astc-10x8-unorm-srgb", "astc-10x10-unorm", "astc-10x10-unorm-srgb", "astc-12x10-unorm", "astc-12x10-unorm-srgb", "astc-12x12-unorm", "astc-12x12-unorm-srgb"];


const __wbindgen_enum_GpuTextureSampleType = ["float", "unfilterable-float", "depth", "sint", "uint"];


const __wbindgen_enum_GpuTextureViewDimension = ["1d", "2d", "2d-array", "cube", "cube-array", "3d"];
const BenchJobFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_benchjob_free(ptr, 1));
const CurveFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_curve_free(ptr, 1));
const FrameClockFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_frameclock_free(ptr, 1));
const OdeLabFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_odelab_free(ptr, 1));
const OdePathFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_odepath_free(ptr, 1));
const SparseLabFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_sparselab_free(ptr, 1));
const SpeedJobFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_speedjob_free(ptr, 1));
const TiledStepsFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_tiledsteps_free(ptr, 1));
const WasmAstarResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmastarresult_free(ptr, 1));
const WasmBfsResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmbfsresult_free(ptr, 1));
const WasmCgFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmcg_free(ptr, 1));
const WasmCholeskyFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmcholesky_free(ptr, 1));
const WasmCholeskyStepsFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmcholeskysteps_free(ptr, 1));
const WasmCloudFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmcloud_free(ptr, 1));
const WasmColoringStepsFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmcoloringsteps_free(ptr, 1));
const WasmDStarLiteResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmdstarliteresult_free(ptr, 1));
const WasmDampedStepsFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmdampedsteps_free(ptr, 1));
const WasmDbscanFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmdbscan_free(ptr, 1));
const WasmDbscanStepsFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmdbscansteps_free(ptr, 1));
const WasmDijkstraResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmdijkstraresult_free(ptr, 1));
const WasmDijkstraStepsFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmdijkstrasteps_free(ptr, 1));
const WasmDistanceFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmdistance_free(ptr, 1));
const WasmDualQuatFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmdualquat_free(ptr, 1));
const WasmFitFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmfit_free(ptr, 1));
const WasmGraphFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmgraph_free(ptr, 1));
const WasmHeightMapFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmheightmap_free(ptr, 1));
const WasmHouseholderStepsFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmhouseholdersteps_free(ptr, 1));
const WasmKmeansFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmkmeans_free(ptr, 1));
const WasmLandscapeFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmlandscape_free(ptr, 1));
const WasmLayersFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmlayers_free(ptr, 1));
const WasmLbfgsbResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmlbfgsbresult_free(ptr, 1));
const WasmLmResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmlmresult_free(ptr, 1));
const WasmLuFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmlu_free(ptr, 1));
const WasmMatrixFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmmatrix_free(ptr, 1));
const WasmMatrix32Finalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmmatrix32_free(ptr, 1));
const WasmMonteCarloFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmmontecarlo_free(ptr, 1));
const WasmOdeResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmoderesult_free(ptr, 1));
const WasmPcaFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmpca_free(ptr, 1));
const WasmPerlinFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmperlin_free(ptr, 1));
const WasmPsoResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmpsoresult_free(ptr, 1));
const WasmPsoResultWithHistoryFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmpsoresultwithhistory_free(ptr, 1));
const WasmQrFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmqr_free(ptr, 1));
const WasmRepairStepsFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmrepairsteps_free(ptr, 1));
const WasmRobotPlanFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmrobotplan_free(ptr, 1));
const WasmRootResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmrootresult_free(ptr, 1));
const WasmSimplexResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmsimplexresult_free(ptr, 1));
const WasmSvdFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmsvd_free(ptr, 1));
const WasmSvdStepsFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmsvdsteps_free(ptr, 1));
const WasmSvmFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmsvm_free(ptr, 1));
const WasmSvmRbfFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmsvmrbf_free(ptr, 1));
const WasmSvmRbfResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmsvmrbfresult_free(ptr, 1));
const WasmSvmResultFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmsvmresult_free(ptr, 1));
const WasmSvmStepsFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmsvmsteps_free(ptr, 1));
const WasmSwarmFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmswarm_free(ptr, 1));
const WasmTraversalStepsFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmtraversalsteps_free(ptr, 1));
const WasmVectorFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_wasmvector_free(ptr, 1));

function addToExternrefTable0(obj) {
    const idx = wasm.__wbindgen_export5();
    wasm.__wbindgen_externrefs.set(idx, obj);
    return idx;
}

function _assertClass(instance, klass) {
    if (!(instance instanceof klass)) {
        throw new Error(`expected instance of ${klass.name}`);
    }
}

const CLOSURE_DTORS = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(state => wasm.__wbindgen_export6(state.a, state.b));

function debugString(val) {
    switch (typeof val) {
        // primitive types
        case 'number':
        case 'boolean':
        case 'undefined':
        return `${val}`;
        case 'string':
        return JSON.stringify(val);
        case 'bigint':
        return `${val}n`;
        case 'symbol':
        return val.description !== undefined
            ? `Symbol(${val.description})`
            : 'Symbol';
        case 'function':
        return typeof val.name === 'string' && val.name !== ''
            ? `Function(${val.name})`
            : 'Function';
        case 'object': {
            if (val === null) {
                return 'null';
            }
            // objects
            if (Array.isArray(val)) {
                return '[' + Array.from(val, debugString).join(', ') + ']';
            }
            // errors
            if (val instanceof Error) {
                return `${val.name}: ${val.message}\n${val.stack}`;
            }

            const toStringOutput = toString.call(val);
            // Test for built-in
            const className = /\[object ([^\]]+)\]/.exec(toStringOutput)?.[1];

            // Failed to match the standard '[object ClassName]'
            if (className === undefined) {
                return toStringOutput;
            }
            if (className === 'Object') {
                // we're a user defined class or Object
                // JSON.stringify avoids problems with cycles, and is generally much
                // easier than looping through ownProperties of `val`.
                try {
                    return 'Object(' + JSON.stringify(val) + ')';
                } catch (_) {
                    return 'Object';
                }
            }
            // TODO we could test for more things here, like `Set`s and `Map`s.
            return className;
        }
        // Per MDN: 'This list of values is exhaustive.'
        // https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Operators/typeof#description
    }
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

function getArrayJsValueViewFromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    const mem = getDataViewMemory0();
    const result = [];
    for (let i = ptr; i < ptr + 4 * len; i += 4) {
        result.push(wasm.__wbindgen_externrefs.get(mem.getUint32(i, true)));
    }
    return result;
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
    if (len <= 12) {
        const mem = getUint8ArrayMemory0();
        const end = ptr + len;
        let str = '';
        let i = ptr;
        for (; i + 4 <= end; i += 4) {
            const a = mem[i], b = mem[i + 1], c = mem[i + 2], d = mem[i + 3];
            if ((a | b | c | d) > 0x7F) break;
            str += String.fromCharCode(a, b, c, d);
        }
        for (; i < end; i++) {
            if (mem[i] > 0x7F) break;
            str += String.fromCharCode(mem[i]);
        }
        if (i === end) return str;
    }
    return decodeText(getUint8ArrayMemory0().subarray(ptr, ptr + len));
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

function handleError(f, args) {
    try {
        return f.apply(this, args);
    } catch (e) {
        const idx = addToExternrefTable0(e);
        wasm.__wbindgen_export4(idx);
        return null;
    }
}

function isLikeNone(x) {
    return x === undefined || x === null;
}

function makeMutClosure(arg0, arg1, f) {
    const state = { a: arg0, b: arg1, cnt: 1 };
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
            wasm.__wbindgen_export6(state.a, state.b);
            state.a = 0;
            CLOSURE_DTORS.unregister(state);
        }
    };
    CLOSURE_DTORS.register(real, state, state);
    return real;
}

function passArray32ToWasm0(arg, malloc) {
    const ptr = malloc(arg.length * 4, 4) >>> 0;
    getUint32ArrayMemory0().set(arg, ptr / 4);
    WASM_VECTOR_LEN = arg.length;
    return ptr;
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

function takeFromExternrefTable0(idx) {
    const value = wasm.__wbindgen_externrefs.get(idx);
    wasm.__wbindgen_export7(idx);
    return value;
}

let cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
cachedTextDecoder.decode();
const MAX_SAFARI_DECODE_BYTES = 2146435072;
let numBytesDecoded = 0;
function decodeText(bytes) {
    numBytesDecoded += bytes.length;
    if (numBytesDecoded >= MAX_SAFARI_DECODE_BYTES) {
        cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
        cachedTextDecoder.decode();
        numBytesDecoded = bytes.length;
    }
    return cachedTextDecoder.decode(bytes);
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

let wasmModule, wasmInstance, wasm;
function __wbg_finalize_init(instance, module) {
    wasmInstance = instance;
    wasm = instance.exports;
    wasmModule = module;
    cachedDataViewMemory0 = null;
    cachedFloat32ArrayMemory0 = null;
    cachedFloat64ArrayMemory0 = null;
    cachedInt32ArrayMemory0 = null;
    cachedUint32ArrayMemory0 = null;
    cachedUint8ArrayMemory0 = null;
    wasm.__wbindgen_start();
    return wasm;
}

async function __wbg_load(module, imports) {
    if (typeof Response === 'function' && module instanceof Response) {
        if (!module.ok) {
            throw new Error(`failed to fetch Wasm: ${module.status} ${module.statusText} fetching '${module.url}'`);
        }

        if (typeof WebAssembly.instantiateStreaming === 'function') {
            try {
                return await WebAssembly.instantiateStreaming(module, imports);
            } catch (e) {
                const validResponse = expectedResponseType(module.type);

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

let __wbg_init_promise;
async function __wbg_init(module_or_path) {
    if (wasm !== undefined) return wasm;
    if (__wbg_init_promise === undefined) {
        __wbg_init_promise = __wbg_init_once(module_or_path);
        __wbg_init_promise.catch(() => { __wbg_init_promise = undefined; });
    }
    return __wbg_init_promise;
}

async function __wbg_init_once(module_or_path) {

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
