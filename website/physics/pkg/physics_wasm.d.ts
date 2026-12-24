/* tslint:disable */
/* eslint-disable */

/**
 * Return the bodies tree as a newline-separated string for the HTML tree panel. Updated each frame.
 */
export function get_bodies_tree(): string;

/**
 * Return current body count (rigid + soft, excluding ground) for HTML display.
 */
export function get_body_count(): number;

/**
 * Return whether debug logging is enabled.
 */
export function get_debug_physics(): boolean;

/**
 * Return total momentum magnitude as a string.
 */
export function get_total_momentum(): string;

export function main_js(): void;

/**
 * r" Drops a block of water in the next frame.
 */
export function pour_water(): void;

/**
 * r" Starts the scene again. The chosen solvers stay.
 */
export function reset_scene(): void;

/**
 * Enable or disable verbose debug logging. Use `?debug=1` in URL to auto-enable.
 */
export function set_debug_physics(enabled: boolean): void;

/**
 * Chooses the soft-body solver: "vbd", "xpbd" or "neural".
 */
export function set_soft_solver(name: string): void;

/**
 * Chooses the rigid-body solver: "soft-step", "xpbd" or "avbd".
 */
export function set_solver(name: string): void;

/**
 * r" Drops a box in the next frame.
 */
export function spawn_box_body(): void;

/**
 * r" Drops a capsule in the next frame.
 */
export function spawn_capsule(): void;

/**
 * r" Drops a soft cube in the next frame.
 */
export function spawn_jelly(): void;

/**
 * r" Drops a ball in the next frame.
 */
export function spawn_sphere(): void;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly get_bodies_tree: () => [number, number];
    readonly get_body_count: () => number;
    readonly get_debug_physics: () => number;
    readonly get_total_momentum: () => [number, number];
    readonly main_js: () => void;
    readonly pour_water: () => void;
    readonly reset_scene: () => void;
    readonly set_debug_physics: (a: number) => void;
    readonly set_soft_solver: (a: number, b: number) => [number, number];
    readonly set_solver: (a: number, b: number) => [number, number];
    readonly spawn_box_body: () => void;
    readonly spawn_capsule: () => void;
    readonly spawn_jelly: () => void;
    readonly spawn_sphere: () => void;
    readonly main: (a: number, b: number) => number;
    readonly wasm_bindgen_5d1a9ca2d6c4a5cc___closure__destroy___dyn_core_6a51abefd5362b2___ops__function__FnMut__wasm_bindgen_5d1a9ca2d6c4a5cc___JsValue____Output_______: (a: number, b: number) => void;
    readonly wasm_bindgen_5d1a9ca2d6c4a5cc___convert__closures_____invoke___wasm_bindgen_5d1a9ca2d6c4a5cc___JsValue_____: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_5d1a9ca2d6c4a5cc___convert__closures_____invoke______: (a: number, b: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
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
