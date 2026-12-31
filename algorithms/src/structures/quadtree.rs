//! A quadtree: a square that splits into four when too many things are in it.
//!
//! Each thing is a box, and a point is a box without a size. It goes down to the smallest cell that
//! holds all of it, so a query can skip whole cells. Things may move: most of them stay in their
//! cell, and then nothing changes but their numbers.
//!
//! A box on the line between two cells fits in neither, and stays in the large cell above. With many
//! of them, the tree does not help. Loose cells are larger than their part of the map and overlap,
//! so that a box always gets down to the cells of about its own size.
//!
//! After Finkel and Bentley, "Quad Trees: A Data Structure for Retrieval on Composite Keys" (1974),
//! and Ulrich, "Loose Octrees", in Game Programming Gems (2000).

/// A box as `[left, bottom, right, top]`.
pub type Rect = [f32; 4];

const NONE: u32 = u32::MAX;

/// Whether two boxes share a point. Touching counts.
#[inline]
#[must_use]
pub fn overlap(a: &Rect, b: &Rect) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

/// Whether `outer` holds all of `inner`.
#[inline]
#[must_use]
pub fn holds(outer: &Rect, inner: &Rect) -> bool {
    outer[0] <= inner[0] && outer[1] <= inner[1] && inner[2] <= outer[2] && inner[3] <= outer[3]
}

/// What happens to a cell on the way of an item or a query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The item or the query looks at this cell.
    Enter(usize),
    /// The query does not reach this cell, so everything below is left out.
    Skip(usize),
    /// The query covers this cell, so everything below is found without a test.
    Take(usize),
    /// The cell was full and has four children now. The number is the first of them.
    Split(usize, usize),
    /// The query tests this item.
    Test(usize),
}

/// One square of the tree, for drawing it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    /// Number of the cell. The root is 0.
    pub number: usize,
    /// Its part of the map, without the loose edge.
    pub area: Rect,
    /// 0 for the root.
    pub depth: usize,
    /// Items that are stored right here.
    pub own: usize,
    /// Items here and in all cells below.
    pub total: usize,
    /// If it was split.
    pub split: bool,
}

#[derive(Debug, Clone, Copy)]
struct Node {
    middle: [f32; 2],
    half: f32,
    parent: u32,
    /// The first of four cells in a row, or `NONE`.
    children: u32,
    /// The first item of a chain.
    first: u32,
    own: u32,
    total: u32,
    depth: u8,
}

impl Node {
    const fn new(middle: [f32; 2], half: f32, parent: u32, depth: u8) -> Self {
        Self {
            middle,
            half,
            parent,
            children: NONE,
            first: NONE,
            own: 0,
            total: 0,
            depth,
        }
    }

    fn area(&self, loose: f32) -> Rect {
        let half = self.half * loose;
        [
            self.middle[0] - half,
            self.middle[1] - half,
            self.middle[0] + half,
            self.middle[1] + half,
        ]
    }
}

#[derive(Debug, Clone, Copy)]
struct Item {
    rect: Rect,
    /// The cell that holds it, or `NONE` for a number that is free.
    node: u32,
    next: u32,
    previous: u32,
}

/// Boxes and points in cells that split where it is crowded.
///
/// # Examples
///
/// ```
/// use algorithms::structures::quadtree::Quadtree;
///
/// let mut tree = Quadtree::new([0.0, 0.0], 8.0);
/// for i in 0..64 {
///     tree.insert_point([(i % 8) as f32 + 0.5, (i / 8) as f32 + 0.5]);
/// }
/// let mut found = tree.query(&[0.0, 0.0, 2.0, 1.0]);
/// found.sort_unstable();
/// assert_eq!(found, [0, 1]);
/// // The nearest one to the upper right corner.
/// assert_eq!(tree.nearest([9.0, 9.0]), Some(63));
/// ```
#[derive(Debug, Clone)]
pub struct Quadtree {
    nodes: Vec<Node>,
    /// Groups of four cells that nobody uses.
    spare: Vec<u32>,
    items: Vec<Item>,
    free: Vec<u32>,
    capacity: u32,
    deepest: u8,
    loose: f32,
}

impl Quadtree {
    /// An empty square with its lower left corner. Eight items fit into a cell before it splits, and
    /// the cells are not loose.
    ///
    /// Items outside of the square are fine, but they all stay in the root.
    #[must_use]
    pub fn new(corner: [f32; 2], side: f32) -> Self {
        Self::with(corner, side, 8, 10, 1.0)
    }

    /// The same with all choices: how many items a cell holds, how often it can split (at most 16
    /// times), and how much larger a loose cell is than its part of the map, from 1 to 2.
    ///
    /// Items of one size and more than `side / 2^deepest` always find a cell of about their size if
    /// `loose` is 2.
    #[must_use]
    pub fn with(corner: [f32; 2], side: f32, capacity: usize, deepest: u8, loose: f32) -> Self {
        let half = 0.5 * side;
        let middle = corner.map(|c| c + half);
        Self {
            nodes: vec![Node::new(middle, half, NONE, 0)],
            spare: Vec::new(),
            items: Vec::new(),
            free: Vec::new(),
            capacity: capacity.max(1) as u32,
            deepest: deepest.min(16),
            loose: loose.clamp(1.0, 2.0),
        }
    }

    /// Items in the tree.
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes[0].total as usize
    }

    /// If no item is in the tree.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Removes all items and cells, and keeps the memory.
    pub fn clear(&mut self) {
        let root = self.nodes[0];
        self.nodes.clear();
        self.nodes.push(Node::new(root.middle, root.half, NONE, 0));
        self.spare.clear();
        self.items.clear();
        self.free.clear();
    }

    /// The box of an item, or nothing if it was removed.
    #[must_use]
    pub fn rect(&self, item: usize) -> Option<Rect> {
        let item = self.items.get(item)?;
        (item.node != NONE).then_some(item.rect)
    }

    /// Adds a box and returns its number. Numbers of removed items are used again.
    pub fn insert(&mut self, rect: Rect) -> usize {
        self.insert_watched(rect, |_| {})
    }

    /// Adds a point and returns its number.
    pub fn insert_point(&mut self, [x, y]: [f32; 2]) -> usize {
        self.insert([x, y, x, y])
    }

    /// Like [`insert`](Self::insert), and tells about the cells on the way.
    pub fn insert_watched(&mut self, rect: Rect, mut watch: impl FnMut(Step)) -> usize {
        let item = Item {
            rect,
            node: NONE,
            next: NONE,
            previous: NONE,
        };
        let number = if let Some(number) = self.free.pop() {
            self.items[number as usize] = item;
            number
        } else {
            self.items.push(item);
            self.items.len() as u32 - 1
        };
        self.put(number, 0, &mut watch);
        number as usize
    }

    /// Takes an item out. Cells that are nearly empty now become one again.
    ///
    /// Returns if the item was there.
    pub fn remove(&mut self, item: usize) -> bool {
        if self.rect(item).is_none() {
            return false;
        }
        let node = self.unlink(item as u32);
        self.items[item].node = NONE;
        self.free.push(item as u32);
        self.fold(node);
        true
    }

    /// Moves or resizes an item. Returns if it had to go to another cell.
    ///
    /// Numbers that are not in the tree are ignored.
    pub fn update(&mut self, item: usize, rect: Rect) -> bool {
        if self.rect(item).is_none() {
            return false;
        }
        self.items[item].rect = rect;
        let node = self.items[item].node;
        let fits = node == 0 || holds(&self.nodes[node as usize].area(self.loose), &rect);
        // In a cell with children, a box whose middle has left the cell could go deeper next to it.
        let stays = self.nodes[node as usize].children == NONE || self.owns(node, &rect);
        if fits && stays && self.child_for(node, &rect).is_none() {
            return false;
        }
        // Up to the first cell that holds the box and its middle, and down again from there.
        let mut start = node;
        while start != 0
            && !(self.owns(start, &rect)
                && holds(&self.nodes[start as usize].area(self.loose), &rect))
        {
            start = self.nodes[start as usize].parent;
        }
        self.unlink(item as u32);
        self.put(item as u32, start, &mut |_| {});
        self.fold(node);
        true
    }

    /// If the middle of a box is in the part of the map that belongs to a cell.
    fn owns(&self, node: u32, rect: &Rect) -> bool {
        let Node { middle, half, .. } = self.nodes[node as usize];
        let off = |k: usize| (f32::midpoint(rect[k], rect[k + 2]) - middle[k]).abs();
        off(0) <= half && off(1) <= half
    }

    /// The child of a cell that holds a box, or nothing if the box has to stay.
    fn child_for(&self, node: u32, rect: &Rect) -> Option<u32> {
        let Node {
            middle, children, ..
        } = self.nodes[node as usize];
        if children == NONE {
            return None;
        }
        let right = f32::midpoint(rect[0], rect[2]) >= middle[0];
        let upper = f32::midpoint(rect[1], rect[3]) >= middle[1];
        let child = children + u32::from(right) + 2 * u32::from(upper);
        holds(&self.nodes[child as usize].area(self.loose), rect).then_some(child)
    }

    /// Brings an item down from a cell that holds it, and counts it in this cell, above and below.
    fn put(&mut self, item: u32, start: u32, watch: &mut impl FnMut(Step)) {
        let rect = self.items[item as usize].rect;
        let mut above = start;
        while above != 0 {
            above = self.nodes[above as usize].parent;
            self.nodes[above as usize].total += 1;
        }
        let mut node = start;
        loop {
            watch(Step::Enter(node as usize));
            self.nodes[node as usize].total += 1;
            match self.child_for(node, &rect) {
                Some(child) => node = child,
                None => break,
            }
        }
        self.link(item, node);
        while self.nodes[node as usize].children == NONE
            && self.nodes[node as usize].own > self.capacity
            && self.nodes[node as usize].depth < self.deepest
        {
            self.split(node);
            watch(Step::Split(
                node as usize,
                self.nodes[node as usize].children as usize,
            ));
            // All items can be in the same child, and then that one is full as well.
            let first = self.nodes[node as usize].children;
            let full = |c: &u32| self.nodes[*c as usize].own > self.capacity;
            match (first..first + 4).find(full) {
                Some(child) => node = child,
                None => break,
            }
        }
    }

    fn link(&mut self, item: u32, node: u32) {
        let cell = &mut self.nodes[node as usize];
        let next = std::mem::replace(&mut cell.first, item);
        cell.own += 1;
        if next != NONE {
            self.items[next as usize].previous = item;
        }
        let item = &mut self.items[item as usize];
        (item.node, item.next, item.previous) = (node, next, NONE);
    }

    /// Takes an item out of the chain of its cell, and returns the cell.
    fn unlink(&mut self, item: u32) -> u32 {
        let Item {
            node,
            next,
            previous,
            ..
        } = self.items[item as usize];
        if previous == NONE {
            self.nodes[node as usize].first = next;
        } else {
            self.items[previous as usize].next = next;
        }
        if next != NONE {
            self.items[next as usize].previous = previous;
        }
        self.nodes[node as usize].own -= 1;
        let mut above = node;
        while above != NONE {
            self.nodes[above as usize].total -= 1;
            above = self.nodes[above as usize].parent;
        }
        node
    }

    fn split(&mut self, node: u32) {
        let Node {
            middle,
            half,
            depth,
            ..
        } = self.nodes[node as usize];
        let quarter = 0.5 * half;
        let corner = |k: u32| {
            let side = |right: bool| if right { quarter } else { -quarter };
            let middle = [middle[0] + side(k & 1 == 1), middle[1] + side(k & 2 == 2)];
            Node::new(middle, quarter, node, depth + 1)
        };
        let children = if let Some(first) = self.spare.pop() {
            for k in 0..4 {
                self.nodes[(first + k) as usize] = corner(k);
            }
            first
        } else {
            self.nodes.extend((0..4).map(corner));
            self.nodes.len() as u32 - 4
        };
        self.nodes[node as usize].children = children;
        let mut item = std::mem::replace(&mut self.nodes[node as usize].first, NONE);
        self.nodes[node as usize].own = 0;
        while item != NONE {
            let Item { rect, next, .. } = self.items[item as usize];
            let child = self.child_for(node, &rect);
            if let Some(child) = child {
                self.nodes[child as usize].total += 1;
            }
            self.link(item, child.unwrap_or(node));
            item = next;
        }
    }

    /// Turns cells back into one, from here up, while all of their items fit into it. A cell with
    /// half as many items as it can hold is far from splitting again.
    fn fold(&mut self, from: u32) {
        let mut node = from;
        while node != NONE {
            let Node {
                children,
                total,
                parent,
                ..
            } = self.nodes[node as usize];
            if children != NONE && total <= self.capacity / 2 {
                self.gather(children, node);
                self.nodes[node as usize].children = NONE;
            }
            node = parent;
        }
    }

    /// Moves all items of four cells into the one above, and gives the cells back.
    fn gather(&mut self, children: u32, node: u32) {
        for child in children..children + 4 {
            if self.nodes[child as usize].children != NONE {
                self.gather(self.nodes[child as usize].children, node);
            }
            let mut item = self.nodes[child as usize].first;
            while item != NONE {
                let next = self.items[item as usize].next;
                self.link(item, node);
                item = next;
            }
        }
        self.spare.push(children);
    }

    fn chain(&self, node: usize) -> impl Iterator<Item = u32> + '_ {
        let first = self.nodes[node].first;
        std::iter::successors((first != NONE).then_some(first), |&item| {
            let next = self.items[item as usize].next;
            (next != NONE).then_some(next)
        })
    }

    /// All items that touch a box, in no order.
    #[must_use]
    pub fn query(&self, rect: &Rect) -> Vec<usize> {
        let mut found = Vec::new();
        self.visit(rect, |item| found.push(item), |_| {});
        found
    }

    /// Calls `found` for every item that touches a box, and tells about the cells and the tests.
    pub fn visit(&self, rect: &Rect, mut found: impl FnMut(usize), mut watch: impl FnMut(Step)) {
        let mut stack = [0_u32; 3 * 16 + 4];
        let mut left = 1;
        while left > 0 {
            left -= 1;
            let node = stack[left] as usize;
            let cell = &self.nodes[node];
            // The root also has the items from outside of the square.
            if node != 0 {
                if cell.total == 0 {
                    continue;
                }
                let area = cell.area(self.loose);
                if !overlap(&area, rect) {
                    watch(Step::Skip(node));
                    continue;
                }
                if holds(rect, &area) {
                    watch(Step::Take(node));
                    self.take(node, &mut found);
                    continue;
                }
            }
            watch(Step::Enter(node));
            for item in self.chain(node) {
                watch(Step::Test(item as usize));
                if overlap(&self.items[item as usize].rect, rect) {
                    found(item as usize);
                }
            }
            if cell.children != NONE {
                for child in (cell.children..cell.children + 4).rev() {
                    stack[left] = child;
                    left += 1;
                }
            }
        }
    }

    fn take(&self, node: usize, found: &mut impl FnMut(usize)) {
        self.chain(node).for_each(|item| found(item as usize));
        let children = self.nodes[node].children;
        if children != NONE {
            for child in children..children + 4 {
                self.take(child as usize, found);
            }
        }
    }

    /// Calls `found` once for every two items whose boxes touch, and returns how many times it
    /// compared two boxes. Without a tree, that would be n·(n − 1) / 2 times.
    pub fn pairs(&self, mut found: impl FnMut(usize, usize)) -> usize {
        let mut tests = 0;
        for (a, item) in self.items.iter().enumerate() {
            if item.node == NONE {
                continue;
            }
            let own = |b| {
                if a < b {
                    found(a, b);
                }
            };
            self.visit(&item.rect, own, |step| {
                tests += usize::from(matches!(step, Step::Test(_)));
            });
        }
        tests
    }

    /// The item whose box is closest to a point.
    #[must_use]
    pub fn nearest(&self, point: [f32; 2]) -> Option<usize> {
        self.nearest_watched(point, |_| {})
    }

    /// Like [`nearest`](Self::nearest), and tells about the cells and the tests.
    ///
    /// It looks into the closest cell first. Then most of the others are farther away than the best
    /// item so far, and nobody has to look into them.
    pub fn nearest_watched(&self, point: [f32; 2], mut watch: impl FnMut(Step)) -> Option<usize> {
        let mut best = (f32::INFINITY, None);
        self.search(0, point, &mut best, &mut watch);
        best.1
    }

    fn search(
        &self,
        node: usize,
        point: [f32; 2],
        best: &mut (f32, Option<usize>),
        watch: &mut impl FnMut(Step),
    ) {
        watch(Step::Enter(node));
        for item in self.chain(node) {
            watch(Step::Test(item as usize));
            let far = distance(&self.items[item as usize].rect, point);
            if far < best.0 {
                *best = (far, Some(item as usize));
            }
        }
        let children = self.nodes[node].children;
        if children == NONE {
            return;
        }
        let mut order = [0, 1, 2, 3].map(|k| {
            let child = (children + k) as usize;
            (distance(&self.nodes[child].area(self.loose), point), child)
        });
        order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (far, child) in order {
            if self.nodes[child].total == 0 {
                continue;
            }
            if far < best.0 {
                self.search(child, point, best, watch);
            } else {
                watch(Step::Skip(child));
            }
        }
    }

    /// All cells from the root down, with every cell before the ones inside of it.
    #[must_use]
    pub fn cells(&self) -> Vec<Cell> {
        let mut out = Vec::new();
        let mut stack = vec![0_usize];
        while let Some(number) = stack.pop() {
            let node = &self.nodes[number];
            out.push(Cell {
                number,
                area: node.area(1.0),
                depth: node.depth as usize,
                own: node.own as usize,
                total: node.total as usize,
                split: node.children != NONE,
            });
            if node.children != NONE {
                stack.extend((node.children..node.children + 4).rev().map(|c| c as usize));
            }
        }
        out
    }
}

/// The square of the distance from a box to a point, or 0 inside of it.
fn distance(rect: &Rect, [x, y]: [f32; 2]) -> f32 {
    let beside = (rect[0] - x).max(x - rect[2]).max(0.0);
    let above = (rect[1] - y).max(y - rect[3]).max(0.0);
    beside * beside + above * above
}
