//! PageRank: a page is important if important pages link to it.
//!
//! Think of a surfer who follows a random link again and again, and sometimes jumps to any page.
//! The rank of a page is the share of time that the surfer spends there. The ranks come from power
//! iteration: every page gives its rank to the pages that it links to, in equal parts, until
//! nothing changes. One round looks at each link once, so there is no need for a matrix.
//!
//! Brin and Page, *The Anatomy of a Large-Scale Hypertextual Web Search Engine*, 1998.

use super::Pcg32;
use std::fmt;

/// A link names a page that does not exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownPage(pub u32);

impl fmt::Display for UnknownPage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "there is no page {}", self.0)
    }
}

impl std::error::Error for UnknownPage {}

/// The links between pages, stored as two flat lists (compressed sparse rows).
///
/// The links of page `p` are `targets[starts[p]..starts[p + 1]]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Web {
    starts: Vec<u32>,
    targets: Vec<u32>,
}

impl Web {
    /// Sorts links, given as pairs `(from, to)`, by the page that they start from.
    ///
    /// A pair that comes twice counts twice, and a page may link to itself.
    ///
    /// # Errors
    ///
    /// If a link names a page that is not below `pages`.
    ///
    /// # Panics
    ///
    /// If there are more than 2³² − 1 links.
    pub fn new(pages: u32, links: &[(u32, u32)]) -> Result<Self, UnknownPage> {
        let count = u32::try_from(links.len()).expect("too many links for 32 bits");
        let mut starts = vec![0; pages as usize + 1];
        for &(from, to) in links {
            if from.max(to) >= pages {
                return Err(UnknownPage(from.max(to)));
            }
            starts[from as usize] += 1;
        }
        // Each entry becomes the end of its page, and moves back to the start while links go in.
        let mut end = 0;
        for start in &mut starts {
            end += *start;
            *start = end;
        }
        debug_assert_eq!(end, count);
        let mut targets = vec![0; links.len()];
        for &(from, to) in links.iter().rev() {
            starts[from as usize] -= 1;
            targets[starts[from as usize] as usize] = to;
        }
        Ok(Self { starts, targets })
    }

    /// A random web that grows page by page, with up to `links` links from each new page to older
    /// ones.
    ///
    /// Half of the links go to any older page, and the other half copy the target of an older
    /// link. So pages with many links get even more, like in the real web, and a few pages become
    /// very popular (Kumar and others, 2000).
    ///
    /// # Panics
    ///
    /// If there would be more than 2³² − 1 links.
    #[must_use]
    pub fn random(pages: u32, links: u32, random: &mut Pcg32) -> Self {
        let mut starts = Vec::with_capacity(pages as usize + 1);
        let mut targets: Vec<u32> = Vec::with_capacity(pages as usize * links as usize);
        starts.push(0);
        for page in 0..pages {
            let older = targets.len() as u32;
            // The first page has no older one, so it links to nothing.
            let count = if page == 0 {
                0
            } else {
                random.below(2 * links + 1)
            };
            for _ in 0..count {
                let copy = older > 0 && random.below(2) == 0;
                targets.push(if copy {
                    targets[random.below(older) as usize]
                } else {
                    random.below(page)
                });
            }
            starts.push(u32::try_from(targets.len()).expect("too many links for 32 bits"));
        }
        Self { starts, targets }
    }

    /// The number of pages.
    #[must_use]
    pub fn pages(&self) -> usize {
        self.starts.len() - 1
    }

    /// The number of links.
    #[must_use]
    pub fn links(&self) -> usize {
        self.targets.len()
    }

    /// The pages that this page links to.
    #[inline]
    #[must_use]
    pub fn links_from(&self, page: usize) -> &[u32] {
        &self.targets[self.starts[page] as usize..self.starts[page + 1] as usize]
    }

    /// One round: reads the ranks from `now`, writes the new ones to `after`, and returns the sum
    /// of all changes.
    ///
    /// With the chance `damping`, the surfer follows a link of the page. Otherwise, or if the page
    /// has no links, the next page is any page. The sum of all ranks stays 1.
    ///
    /// # Panics
    ///
    /// If a slice does not have one entry for each page.
    pub fn round(&self, damping: f64, now: &[f64], after: &mut [f64]) -> f64 {
        let pages = self.pages();
        assert!(now.len() == pages && after.len() == pages);
        after.fill(0.0);
        let mut stuck = 0.0;
        for (page, &rank) in now.iter().enumerate() {
            let links = self.links_from(page);
            if links.is_empty() {
                stuck += rank;
                continue;
            }
            let share = rank / links.len() as f64;
            for &to in links {
                after[to as usize] += share;
            }
        }
        let anywhere = (1.0 - damping + damping * stuck) / pages as f64;
        let mut change = 0.0;
        for (new, old) in after.iter_mut().zip(now) {
            *new = anywhere + damping * *new;
            change += (*new - old).abs();
        }
        change
    }

    /// The ranks of all pages, and the number of rounds.
    ///
    /// Starts with equal ranks and stops when the sum of all changes is at most `tolerance`, or
    /// after `most` rounds. The change shrinks at least by the factor `damping` in each round, so
    /// 0.85 needs about 14 rounds for each digit.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::more_statistic::pagerank::Web;
    ///
    /// // Pages 1 and 2 link to page 0, and page 0 links back to page 1.
    /// let web = Web::new(3, &[(1, 0), (2, 0), (0, 1)])?;
    /// let (ranks, _) = web.rank(0.85, 1e-12, 1000);
    /// assert!(ranks[0] > ranks[1] && ranks[1] > ranks[2]);
    /// # Ok::<(), algorithms::more_statistic::pagerank::UnknownPage>(())
    /// ```
    #[must_use]
    pub fn rank(&self, damping: f64, tolerance: f64, most: usize) -> (Vec<f64>, usize) {
        let pages = self.pages();
        let mut now = vec![1.0 / pages as f64; pages];
        let mut after = now.clone();
        for rounds in 1..=most {
            let change = self.round(damping, &now, &mut after);
            std::mem::swap(&mut now, &mut after);
            if change <= tolerance {
                return (now, rounds);
            }
        }
        (now, most)
    }

    /// The page after `page` for a random surfer.
    pub fn surf(&self, page: u32, damping: f64, random: &mut Pcg32) -> u32 {
        let links = self.links_from(page as usize);
        if links.is_empty() || random.unit() >= damping {
            random.below(self.pages() as u32)
        } else {
            links[random.below(links.len() as u32) as usize]
        }
    }
}
