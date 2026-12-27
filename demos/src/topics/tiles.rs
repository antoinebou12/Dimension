//! Bindings of `algorithms::images::tiles` for the page about wave function collapse.

use algorithms::images::tiles::{
    Order, Patterns, Rules, Step, Tile, Wave, land, roads, roads_and_rivers, village,
};
use algorithms::more_statistic::Pcg32;
use wasm_bindgen::prelude::*;

/// Finds a set of tiles by its name on the page.
fn set(name: &str) -> Result<Vec<Tile>, String> {
    Ok(match name {
        "roads" => roads(),
        "rivers" => roads_and_rivers(),
        "village" => village(),
        "coast" => land(2, 3.0),
        "land" => land(5, 7.0),
        _ => return Err(format!("no set of tiles is called {name}")),
    })
}

/// The labels of the right, lower, left and upper edge of each tile in a set.
#[wasm_bindgen(js_name = tileEdges)]
pub fn tile_edges(name: &str) -> Result<Vec<u8>, String> {
    Ok(set(name)?.iter().flat_map(|tile| tile.edges).collect())
}

fn size(columns: usize, rows: usize) -> Result<(), String> {
    if (1..=10_000).contains(&(columns.saturating_mul(rows))) {
        Ok(())
    } else {
        Err(format!("a grid cannot have {columns} × {rows} places"))
    }
}

fn order(any: bool) -> Order {
    if any { Order::Any } else { Order::LeastChoice }
}

/// One moment of a [`TileStory`]: the grid, and what led to it.
struct Moment {
    wave: Wave,
    random: Pcg32,
    /// 0 for the start, 1 for a choice, 2 for taking one back, 3 for a new start and 4 for a
    /// choice of the reader. Then the place and the option.
    event: [u32; 3],
}

/// A small grid with every step of the search, so that the reader can go back and forth.
#[wasm_bindgen]
pub struct TileStory {
    rules: Rules,
    places: usize,
    moments: Vec<Moment>,
}

/// A search in a random order can be very long.
const LONGEST_STORY: usize = 400;

#[wasm_bindgen]
impl TileStory {
    /// `any` picks places by chance instead of the ones with the least choice.
    #[wasm_bindgen(constructor)]
    pub fn new(
        name: &str,
        columns: usize,
        rows: usize,
        seed: u32,
        any: bool,
    ) -> Result<Self, String> {
        size(columns, rows)?;
        let tiles = set(name)?;
        if tiles.len() > 32 {
            return Err(format!("{name} has too many tiles to show all of them"));
        }
        let rules = Rules::of_tiles(&tiles);
        let mut random = Pcg32::new(seed.into());
        let mut wave = Wave::new(&rules, columns, rows, &mut random);
        wave.order = order(any);
        let start = Moment {
            wave,
            random,
            event: [0; 3],
        };
        let mut story = Self {
            rules,
            places: columns * rows,
            moments: vec![start],
        };
        story.go_on();
        Ok(story)
    }

    /// Adds steps until the grid is full.
    fn go_on(&mut self) {
        while self.moments.len() <= LONGEST_STORY {
            let last = &self.moments[self.moments.len() - 1];
            let (mut wave, mut random) = (last.wave.clone(), last.random.clone());
            let event = match wave.step(&self.rules, &mut random) {
                Step::Chose { place, option } => [1, place as u32, option as u32],
                Step::TookBack { place, option } => [2, place as u32, option as u32],
                Step::StartedAgain => [3, 0, 0],
                Step::Done | Step::Impossible => return,
            };
            self.moments.push(Moment {
                wave,
                random,
                event,
            });
        }
    }

    fn moment(&self, step: usize) -> &Moment {
        &self.moments[step.min(self.moments.len() - 1)]
    }

    /// The number of steps after the start.
    #[wasm_bindgen(getter)]
    pub fn steps(&self) -> usize {
        self.moments.len() - 1
    }

    /// What happened in a step: 0 for the start, 1 for a choice, 2 for taking one back, 3 for a new
    /// start and 4 for a choice of the reader. Then the place and the option.
    pub fn event(&self, step: usize) -> Vec<u32> {
        self.moment(step).event.to_vec()
    }

    /// The options of each place after a step, with one bit for each tile.
    pub fn options(&self, step: usize) -> Vec<u32> {
        let wave = &self.moment(step).wave;
        let bits = |place| wave.options(place).fold(0, |all, option| all | 1 << option);
        (0..self.places).map(bits).collect()
    }

    /// The place that has no option left after a step, or −1.
    #[wasm_bindgen(js_name = deadEnd)]
    pub fn dead_end(&self, step: usize) -> i32 {
        let place = self.moment(step).wave.dead_end();
        place.map_or(-1, |place| place as i32)
    }

    /// Goes back to a step and takes another way from there: the reader chooses a tile.
    ///
    /// Returns `false` if this tile is not left there.
    pub fn choose(&mut self, step: usize, place: usize, option: usize) -> bool {
        if place >= self.places {
            return false;
        }
        let from = self.moment(step);
        let (mut wave, random) = (from.wave.clone(), from.random.clone());
        if !wave.choose(&self.rules, place, option) {
            return false;
        }
        self.moments.truncate(step + 1);
        self.moments.push(Moment {
            wave,
            random,
            event: [4, place as u32, option as u32],
        });
        self.go_on();
        true
    }
}

/// What a search has done so far.
#[derive(Default)]
struct Counts {
    choices: u32,
    dead_ends: u32,
    starts: u32,
}

impl Counts {
    /// Takes at most this many steps. Returns whether the grid is full.
    fn run(&mut self, wave: &mut Wave, rules: &Rules, random: &mut Pcg32, steps: u32) -> bool {
        for _ in 0..steps {
            match wave.step(rules, random) {
                Step::Chose { .. } => self.choices += 1,
                Step::TookBack { .. } => self.dead_ends += 1,
                Step::StartedAgain => self.starts += 1,
                Step::Done | Step::Impossible => return true,
            }
        }
        false
    }

    fn list(&self) -> Vec<u32> {
        vec![self.choices, self.dead_ends, self.starts]
    }
}

/// A large map that fills itself.
#[wasm_bindgen]
pub struct TileMap {
    rules: Rules,
    wave: Wave,
    random: Pcg32,
    places: usize,
    counts: Counts,
}

#[wasm_bindgen]
impl TileMap {
    #[wasm_bindgen(constructor)]
    pub fn new(
        name: &str,
        columns: usize,
        rows: usize,
        seed: u32,
        any: bool,
    ) -> Result<Self, String> {
        size(columns, rows)?;
        let rules = Rules::of_tiles(&set(name)?);
        let mut random = Pcg32::new(seed.into());
        let mut wave = Wave::new(&rules, columns, rows, &mut random);
        wave.order = order(any);
        Ok(Self {
            rules,
            wave,
            random,
            places: columns * rows,
            counts: Counts::default(),
        })
    }

    /// Takes at most this many steps. Returns whether the map is full.
    pub fn run(&mut self, steps: u32) -> bool {
        self.counts
            .run(&mut self.wave, &self.rules, &mut self.random, steps)
    }

    /// For each place its tile, or minus the number of tiles that are still possible.
    pub fn tiles(&self) -> Vec<i32> {
        let tile = |place| {
            let count = self.wave.options(place).count() as i32;
            match self.wave.options(place).next() {
                Some(only) if count == 1 => only as i32,
                _ => -count,
            }
        };
        (0..self.places).map(tile).collect()
    }

    /// The number of choices, of dead ends and of new starts so far.
    pub fn counts(&self) -> Vec<u32> {
        self.counts.list()
    }
}

/// A large picture that only has small squares from a drawing.
#[wasm_bindgen]
pub struct TileDrawing {
    patterns: Patterns,
    wave: Wave,
    random: Pcg32,
    width: usize,
    height: usize,
    size: usize,
    counts: Counts,
}

#[wasm_bindgen]
impl TileDrawing {
    /// `drawing` has the number of a color for each pixel, and `square` pixels are the side of the
    /// squares to learn. The large picture gets `width` × `height` pixels.
    #[wasm_bindgen(constructor)]
    pub fn new(
        drawing: &[u8],
        drawing_width: usize,
        square: usize,
        turned: bool,
        width: usize,
        height: usize,
        seed: u32,
    ) -> Result<Self, String> {
        size(width, height)?;
        if drawing_width == 0 || drawing.is_empty() || !drawing.len().is_multiple_of(drawing_width)
        {
            return Err("the drawing must have full rows".into());
        }
        if !(1..=4).contains(&square) || square > width.min(height) || drawing.len() > 400 {
            return Err("the drawing or its squares are too large".into());
        }
        let patterns = Patterns::learn(drawing, drawing_width, square, turned);
        let mut random = Pcg32::new(seed.into());
        let (columns, rows) = (width - square + 1, height - square + 1);
        let wave = Wave::new(patterns.rules(), columns, rows, &mut random);
        Ok(Self {
            patterns,
            wave,
            random,
            width,
            height,
            size: square,
            counts: Counts::default(),
        })
    }

    /// Takes at most this many steps. Returns whether the picture is ready.
    pub fn run(&mut self, steps: u32) -> bool {
        let rules = self.patterns.rules();
        self.counts
            .run(&mut self.wave, rules, &mut self.random, steps)
    }

    /// Red, green, blue and opacity for each pixel. Where several colors are still possible, it is
    /// their mean. `palette` has red, green and blue for each number of the drawing.
    pub fn picture(&self, palette: &[u8]) -> Vec<u8> {
        let (colors, _) = palette.as_chunks::<3>();
        let (columns, rows) = (self.width - self.size + 1, self.height - self.size + 1);
        let pixel = |i: usize| {
            let (x, y) = (i % self.width, i / self.width);
            let (place, part) = self.patterns.source(x, y, columns, rows);
            let (mut sum, mut count) = ([0_u32; 3], 0);
            for option in self.wave.options(place) {
                let number = usize::from(self.patterns.square(option)[part]);
                for (sum, value) in sum.iter_mut().zip(colors.get(number).unwrap_or(&[0; 3])) {
                    *sum += u32::from(*value);
                }
                count += 1;
            }
            let [r, g, b] = sum.map(|sum| (sum / count.max(1)) as u8);
            [r, g, b, 255]
        };
        (0..self.width * self.height).flat_map(pixel).collect()
    }

    /// The number of different squares in the drawing.
    #[wasm_bindgen(getter)]
    pub fn squares(&self) -> usize {
        self.patterns.rules().count()
    }

    /// The number of choices, of dead ends and of new starts so far.
    pub fn counts(&self) -> Vec<u32> {
        self.counts.list()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_story_ends_with_one_tile_everywhere() {
        for name in ["roads", "rivers", "village", "coast"] {
            let story = TileStory::new(name, 8, 6, 1, false).unwrap();
            let end = story.options(story.steps());
            assert!(end.iter().all(|bits| bits.count_ones() == 1), "{name}");
            assert_eq!(story.dead_end(story.steps()), -1);
        }
        assert!(TileStory::new("land", 8, 6, 1, false).is_err());
        assert!(TileStory::new("moon", 8, 6, 1, false).is_err());
        assert!(TileStory::new("roads", 0, 6, 1, false).is_err());
    }

    #[test]
    fn the_reader_can_change_the_story() {
        let mut story = TileStory::new("rivers", 8, 6, 1, false).unwrap();
        let bits = story.options(3);
        let place = bits.iter().position(|b| b.count_ones() > 3).unwrap();
        let option = bits[place].trailing_zeros() as usize;
        assert!(story.choose(3, place, option));
        assert_eq!(story.event(4), [4, place as u32, option as u32]);
        assert_eq!(story.options(4)[place], 1 << option);
        // The first steps are as before, and the tile is not free any more.
        assert_eq!(story.options(3), bits);
        assert!(!story.choose(4, place, option + 1));
        assert!(!story.choose(4, 999, 0));
    }

    #[test]
    fn maps_and_drawings_finish() {
        for name in ["roads", "rivers", "village", "coast", "land"] {
            let mut map = TileMap::new(name, 24, 16, 2, false).unwrap();
            assert!(map.run(24 * 16 + 1), "{name}");
            assert!(map.tiles().iter().all(|tile| *tile >= 0));
            assert_eq!(map.counts()[1], 0, "{name}");
        }
        let drawing: Vec<u8> = (0..144)
            .map(|i| u8::from(i % 12 == 3 || i / 12 == 5))
            .collect();
        let mut picture = TileDrawing::new(&drawing, 12, 3, true, 30, 20, 1).unwrap();
        while !picture.run(100) {}
        let pixels = picture.picture(&[255, 255, 255, 0, 0, 0]);
        assert_eq!(pixels.len(), 4 * 30 * 20);
        let mixed = pixels.as_chunks::<4>().0.iter();
        assert_eq!(mixed.filter(|p| p[0] != 0 && p[0] != 255).count(), 0);
    }

    #[test]
    fn flowers_grow_as_the_page_says() {
        let drawing = b"............\
            ............\
            ....r.......\
            ...ryr...b..\
            ....r...byb.\
            ....g....b..\
            ....g....g..\
            ..g.g....g..\
            ...gg.g..g..\
            ....g.g.gg..\
            ....gg...g..\
            kkkkkkkkkkkk";
        // The gray of a pixel is the letter of its color.
        let letters: Vec<u8> = (0..=255).flat_map(|c| [c; 3]).collect();
        for seed in 1..=5 {
            let (w, h) = (48, 36);
            let mut large = TileDrawing::new(drawing, 12, 3, false, w, h, seed).unwrap();
            assert!(large.run(100_000));
            let picture: Vec<u8> = large.picture(&letters).into_iter().step_by(4).collect();
            let (mut blossoms, mut stems) = (0, 0);
            for i in (1..h - 1).flat_map(|y| (1..w - 1).map(move |x| y * w + x)) {
                let around = [i - w, i - 1, i + 1, i + w].map(|j| picture[j]);
                if picture[i] == b'y' {
                    assert!(around == [b'r'; 4] || around == [b'b'; 4], "{around:?}");
                    blossoms += 1;
                }
                // The lowest pixel of a stem, and what is under it.
                if picture[i] == b'g' && around[0] == b'g' && around[3] != b'g' {
                    let under = [i + w - 1, i + w + 1].map(|j| picture[j]);
                    assert!(around[3] == b'k' || under.contains(&b'g'), "{under:?}");
                    stems += 1;
                }
            }
            assert!(blossoms > 0 && stems > 0, "{blossoms} {stems}");
        }
    }

    #[test]
    fn wrong_drawings_are_an_error() {
        assert!(TileDrawing::new(&[0; 7], 3, 2, false, 9, 9, 1).is_err());
        assert!(TileDrawing::new(&[], 3, 2, false, 9, 9, 1).is_err());
        assert!(TileDrawing::new(&[0; 9], 3, 0, false, 9, 9, 1).is_err());
        assert!(TileDrawing::new(&[0; 9], 3, 3, false, 2, 9, 1).is_err());
    }
}
