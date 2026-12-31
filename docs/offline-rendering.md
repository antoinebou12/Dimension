# Offline rendering

`dimension-render` makes pictures and animations from scenes of [Dimension Studio](studio.md). It is written in Rust only, needs no graphics card and no browser, and works on all cores.

![Balls of gold, copper, steel, glass, wood, marble and more in front of a brick wall](images/offline-materials.webp)

```bash
cargo build --release -p editor --bin dimension-render
```

The program is in `target/release` then. `just render ...` builds and starts it in one step.

## From the Studio to a picture

1. Open "File", "Render offline…", or press F12. Every setting there also changes the command below the picture.
2. "Save file" gives the scene as `.dimension.json`.
3. "Copy" the command and run it in the folder of the file:

```bash
dimension-render scene.dimension.json -o out.png --size 1920x1080 --samples 256 --integrator path
```

The scene file has the settings of the tab "Offline" too, and options on the command line win over them. So `dimension-render scene.dimension.json -o out.png` is enough. The camera of the view is only in the command.

If you look through a camera of the scene, an animation does so too, and moves with it.

## Animations

```bash
dimension-render scene.dimension.json -o frames/ --frames 0..240 --fps 30
```

The program simulates the scene and renders each frame. 240 is not part of the range, so these are 8 seconds. Frame 0 is the start of the scene, or the moment of `--time`.

- **Stopped?** The same command with `--resume` keeps the frames that are there. A file only gets its name when it is complete.
- **Several computers?** Give each one a part, such as `--frames 0..120` and `--frames 120..240`. The numbers stay the same.
- **One file for the web:** `-o film.apng` makes an animated PNG, alone or next to the frames. For a video, use the frames: `ffmpeg -framerate 30 -i frames/%04d.png -pix_fmt yuv420p film.mp4`.
- **Exactly what you saw?** A simulation can end up differently on another processor. "Recording" in the Studio saves a `.dimshot` file with every recorded frame, and the program renders it like a scene.

## Files

| Name | Contents |
|---|---|
| `.png` | The finished picture, with exposure and tone curve. `--transparent` leaves out the sky. |
| `.exr` | Linear light without limits (16 bit), for compositing. `--extra` adds layers: distance `Z` and object `id` with 32 bits, `normal.X`, `normal.Y`, `normal.Z`, and `albedo.R`, `albedo.G`, `albedo.B`. |
| `.hdr` | Linear light as Radiance RGBE. |
| `.apng` | An animation that browsers show like a picture. |

`-o` can be there several times. `--extra depth,normal,albedo,id` without an `.exr` file writes PNG files next to the picture, such as `out.depth.png`. Files are never replaced without `--overwrite`.

## Methods

`--integrator` chooses how light is found. `path`, `photons` and `naive` find the same light, and a test compares them. The other three leave light out to be fast or simple.

| Method | What it does | Good for |
|---|---|---|
| `path` | Follows light backwards from the camera, and asks a lamp at each turn | Nearly everything |
| `photons` | The same, but light that glass and mirrors throw on other things comes from photons | Patterns of light behind glass, on the floor of a pool, below metal |
| `naive` | Finds lamps only by chance | To see how much looking for lamps helps. Small lamps make a lot of noise |
| `direct` | Only light that comes straight from lamps and sky | Fast previews |
| `whitted` | Sharp shadows, perfect mirrors, no random numbers | Clean previews, the look of 1980 |
| `occlusion` | Only dark corners, up to the distance `--reach` | Checking shapes |

A path can find a lamp by looking at it, or by bumping into it. The first is better for small lamps, and the second for smooth metal below large ones. `--mixing` says how the two share the work: `power` and `balance` weigh both by how likely they were (multiple importance sampling), and `lights` and `surfaces` use only one of them.

### Glass and water

![Water, honey, ketchup, starch, toothpaste and lava flow down six lanes](images/offline-liquids.webp)

Glass and liquids take their color from `material.clear`, the way in meters after which light has the color of the material.

Lamps shine straight through them, which is not exact but free of noise. `--caustics` bends this light too, and then it gathers in bright patterns on the floor. A path finds a small lamp behind glass only by luck, so this takes thousands of samples. `--integrator photons` always bends it and needs far fewer.

### Less noise

- `--quality draft`, `good`, `fine` or `glass` sets samples, bounces and caustics like the tab "Offline". Single options win over it.
- `--samples` is the number of paths per pixel. Four times as many give half the noise.
- `--noise 0.01` lets parts of the picture rest when their noise is below 1 %, and only the difficult parts go on until `--samples`.
- The denoiser takes the rest of the noise out, along the edges of things. `--no-denoise` leaves it in.
- `--time-limit 60` stops each picture after 60 seconds, with whatever is there.

### Camera and motion

The picture is as bright as in the page. `--exposure` takes the place of the exposure of the scene, in stops: 0 changes nothing, and each step up is twice as bright.

`--aperture 0.05 --focus 4` blurs what is not 4 m away. `--shutter 1/60` blurs what moves in that time: bodies and cloth, but not liquids and not the camera. In animations, half the time between two frames looks like film: `--fps 24 --shutter 1/48`.

## Speed

The picture is the same for any number of threads, bit by bit, because the random numbers belong to the pixel and not to the thread.

A picture takes a minute or two, and not seconds. This is `--preset materials --size 1280x720 --bounces 10` on a Ryzen 7 5700X with 8 cores, while other programs were running too:

| Samples | Time |
|---|---|
| 64 | 18 s |
| 256 | 1 min 5 s |
| 512 | 2 min 19 s |

Twice the width and height take four times as long. For a first look, `--quality draft --size 640x360` is enough. `--threads 4` leaves the other cores to you.

## How it works

| Part | Source |
|---|---|
| Paths and the rendering equation | J. Kajiya, *The Rendering Equation*, 1986 |
| Two ways to find a lamp | E. Veach and L. Guibas, *Optimally Combining Sampling Techniques for Monte Carlo Rendering*, 1995 |
| Photons with circles that shrink | C. Knaus and M. Zwicker, *Progressive Photon Mapping: A Probabilistic Approach*, 2011 |
| Parts that can rest | H. Dammertz and others, *A Hierarchical Automatic Stopping Condition for Monte Carlo Global Illumination*, 2010 |
| Motion blur | R. Cook, T. Porter and L. Carpenter, *Distributed Ray Tracing*, 1984 |

The photons start on glass and polished metal, not at the lamp, and look for a lamp from there. So none of them is lost in an empty room. Only light that glass or a mirror throws on a surface which scatters it comes from them, and paths leave exactly this light out. Light of the sky always comes from paths.

The code is in `algorithms/src/rendering/mesh_tracing.rs` (the renderer, which knows nothing of the Studio), `editor/src/offline.rs` (from a scene to the renderer) and `editor/src/offline/program.rs` (the program). The page [hdr-lighting](https://antoinebou12.github.io/Dimension/demos/hdr-lighting/) shows the same renderer in the browser.

## Limits

- 2D scenes cannot be rendered.
- A liquid has a new surface at each step of the simulation, so it is never blurred. Between two steps it stays as it was, which shows when the frame rate does not divide the 60 steps of a second.
- There is no bidirectional path tracing.
- Motion blur follows straight lines between the start and the end of the exposure, also for things that turn.
- The browser traces on up to eight cores, away from the page, and each needs a copy of the scene. With `--noise`, each of them looks only at its own tiles, so parts of the picture may rest a little earlier or later than in the program.
