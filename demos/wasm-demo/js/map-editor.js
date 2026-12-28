// Paint walls on a map of squares, and drag its start and its goal.

/**
 * `board` tells about the map: `layout()` with the left upper corner and the side of a square in
 * pixels, `width` and `height` in squares, and `ends`, the start and the goal as column and row. With
 * `corners`, both are where lines cross, and otherwise they are squares. The rest are functions:
 * `free(spot)` tells whether an end can be there, `paint(x, y)` changes a square, and `changed()` is
 * called afterwards.
 */
export function editable(canvas, board) {
  canvas.tabIndex = 0;
  canvas.style.touchAction = "none";
  canvas.style.cursor = "crosshair";
  const middle = board.corners ? 0 : 0.5;
  const last = board.corners ? [board.width, board.height] : [board.width - 1, board.height - 1];
  /** What the pointer holds: the number of an end, or the last painted square. */
  let end = null;
  let painted = null;

  const under = (e) => {
    const area = canvas.getBoundingClientRect();
    const { x, y, side } = board.layout();
    return [(e.clientX - area.left - x) / side, (e.clientY - area.top - y) / side];
  };
  const inside = (spot) => spot.every((k, i) => k >= 0 && k <= last[i]);

  function move(number, spot) {
    const [old, other] = [board.ends[number], board.ends[1 - number]];
    const same = (a, b) => a[0] === b[0] && a[1] === b[1];
    if (!inside(spot) || same(spot, old) || same(spot, other) || !board.free(spot)) return;
    board.ends[number] = spot;
    board.changed();
  }

  /** Paints all squares from the last one to this one, because a quick pointer skips some. */
  function paint(to) {
    const from = painted ?? to;
    const count = Math.max(1, Math.ceil(2 * Math.hypot(to[0] - from[0], to[1] - from[1])));
    for (let i = 0; i <= count; i++) {
      const [x, y] = from.map((k, axis) => Math.floor(k + ((to[axis] - k) * i) / count));
      if (x >= 0 && y >= 0 && x < board.width && y < board.height) board.paint(x, y);
    }
    painted = to;
    board.changed();
  }

  canvas.addEventListener("pointerdown", (e) => {
    const at = under(e);
    canvas.setPointerCapture(e.pointerId);
    const reach = Math.max(0.75, 18 / board.layout().side);
    const far = board.ends.map((spot) => Math.hypot(spot[0] + middle - at[0], spot[1] + middle - at[1]));
    const nearest = far[0] < far[1] ? 0 : 1;
    if (far[nearest] < reach) end = nearest;
    else paint(at);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (end !== null) move(end, under(e).map((k) => (board.corners ? Math.round(k) : Math.floor(k))));
    else if (painted) paint(under(e));
  });
  for (const event of ["pointerup", "pointercancel"]) canvas.addEventListener(event, () => (end = painted = null));
  canvas.addEventListener("keydown", (e) => {
    const by = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    if (!by) return;
    e.preventDefault();
    move(1, board.ends[1].map((k, i) => k + by[i]));
  });
}
