# Scenes through the MCP server

The server `dimension-studio` builds, runs and draws scenes without a browser. [How to start it](../../editor/README.md#mcp-server). Units are meters, kilograms, seconds and degrees. y is up, and the floor is at y = 0 and has the id 1.

## The order that works

1. `new_scene`, or `load_preset` to begin with something.
2. `studio_schema` with a `kind` before you set a property that you do not know. Names are not guessable, ranges neither.
3. `edit_scene` with everything that belongs together. It counts as a whole or not at all.
4. `render_screenshot` before the first step: does everything stand where it should?
5. `step_simulation`, and read the `warnings`. 60 steps are one second.
6. `render_screenshot` again, then `export_scene` as `json`. It returns a link that opens the scene in the Studio.

## Liquids

`water`, `honey` and `lava` are ready kinds. `water.liquid` turns one into any other, and `studio_schema` lists them.

| Property | Meaning |
|---|---|
| `water.count`, `water.spacing` | Drops along x, y and z, and their distance in m. Each drop costs time, and thick liquids cost more than water. |
| `water.thickness` | How thick it is, in Pa·s: water 0.001, honey about 10 |
| `water.yield_stress` | Below this push it does not flow at all: ketchup, toothpaste |
| `water.power` | Less than 1: thinner when stirred. More than 1: thicker, such as starch in water. |
| `water.temperature`, `water.cooling`, `water.decade` | Lava gets stiff while it cools |

Two liquids push each other aside, but water does not cool lava.

A liquid needs walls or a hollow, otherwise it runs over the floor. Keep the spacing above 0.05 m unless the scene is small.

## Terrain

`terrain` is a block with a landscape on top. `shape.land` picks one, `shape.seed` changes it, `shape.rain` carves valleys.

To dig by hand, use `flat` and the command `sculpt`: `raise` the whole, then `lower` along the points of a river bed. The bed has to fall by 5 cm per meter or more, or the liquid stands still.

`heights` takes a table of numbers, such as from a map.

## Robots

`car` and `rover` drive by themselves: `vehicle.drive` is `path`, `explore` or `stop`, and `vehicle.path` is the id of a path. Add a `lidar`, a `camera` and `slam` while the vehicle is selected, or use `reparent`, and they ride along. SLAM needs a LiDAR or a camera with `camera.depth` above 0, and walls that the sensor can see.

## What goes wrong

| It shows | Do |
|---|---|
| Bodies jump apart in the first step | They overlap. Leave a gap of 1 mm. |
| A stack trembles | Raise `world.substeps`, and keep the masses within 1 : 50 |
| The picture has grains | A smaller picture reaches more samples in the same time. `offline.denoise` also helps. |
| Liquid runs through a wall | The wall is thinner than two drops |

[lava-valley.json](../../editor/src/mcp/calls/lava-valley.json) is a complete list of calls: a valley dug with the brush, lava, water and a camera.
