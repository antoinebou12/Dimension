//! A hash table: finds a key in one or two steps, no matter how many keys there are.
//!
//! A hash turns each key into the number of a slot, its home. If the slot is taken, the key goes to
//! the next free one, which is called linear probing. Some keys then end up far from home, and a
//! search for them is slow. The Robin Hood rule makes it fair: a key that is far from home takes the
//! slot of one that is closer to its own home, and that one has to move on.
//!
//! Celis, Larson and Munro, *Robin Hood Hashing*, 1985.

/// What happens when two keys want the same slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Probing {
    /// Who was there first stays.
    Linear,
    /// Who is farther from home gets the slot.
    RobinHood,
}

/// What a key does at a slot while it looks for a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The slot is taken, so it goes to the next one.
    Next,
    /// It takes the slot, and the key that was there moves on.
    Swap,
    /// The slot is empty, so it stays there.
    Stay,
}

#[derive(Debug, Clone)]
struct Entry<K, V> {
    hash: u64,
    key: K,
    value: V,
}

/// A map in one flat list of slots.
///
/// The number of slots is a power of two, and the table doubles when it is more than ⅞ full. Give
/// it a function that turns a key into a hash, for example one of [`hashing`](super::hashing).
///
/// # Examples
///
/// ```
/// use algorithms::structures::{hash_table::HashTable, hashing::fnv1a};
///
/// let mut stock = HashTable::new(|name: &&str| fnv1a(name.as_bytes()));
/// stock.insert("apples", 12);
/// stock.insert("pears", 7);
/// assert_eq!(stock.get(&"pears"), Some(&7));
/// assert_eq!(stock.remove(&"apples"), Some(12));
/// assert_eq!(stock.get(&"apples"), None);
/// ```
#[derive(Debug, Clone)]
pub struct HashTable<K, V> {
    slots: Vec<Option<Entry<K, V>>>,
    len: usize,
    hash: fn(&K) -> u64,
    probing: Probing,
}

impl<K: Eq, V> HashTable<K, V> {
    /// An empty table with 8 slots and the Robin Hood rule.
    #[must_use]
    pub fn new(hash: fn(&K) -> u64) -> Self {
        Self::with_slots(8, hash, Probing::RobinHood)
    }

    /// An empty table with a number of slots, which is rounded up to a power of two.
    #[must_use]
    pub fn with_slots(slots: usize, hash: fn(&K) -> u64, probing: Probing) -> Self {
        Self {
            slots: empty(slots.max(8).next_power_of_two()),
            len: 0,
            hash,
            probing,
        }
    }

    /// Number of keys.
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether there are no keys.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Number of slots.
    #[must_use]
    pub fn slots(&self) -> usize {
        self.slots.len()
    }

    /// The key in a slot, and how many slots it is away from its home.
    #[must_use]
    pub fn slot(&self, slot: usize) -> Option<(&K, usize)> {
        let entry = self.slots[slot].as_ref()?;
        Some((&entry.key, self.distance(entry.hash, slot)))
    }

    /// The value of a key.
    #[must_use]
    pub fn get(&self, key: &K) -> Option<&V> {
        let slot = self.find(key)?;
        self.slots[slot].as_ref().map(|entry| &entry.value)
    }

    /// The slots that a search looks at. If the table has the key, it is in the last one.
    pub fn visited(&self, key: &K) -> impl Iterator<Item = usize> {
        let hash = (self.hash)(key);
        let mut next = Some(self.home(hash));
        std::iter::from_fn(move || {
            let slot = next?;
            let done = match &self.slots[slot] {
                None => true,
                Some(entry) => {
                    let away = self.distance(hash, slot);
                    // With the Robin Hood rule, the key would have taken this slot. So it is not
                    // in the table, and the search ends early.
                    entry.hash == hash && entry.key == *key || self.takes(away, entry.hash, slot)
                }
            };
            next = (!done).then_some(self.after(slot));
            Some(slot)
        })
    }

    fn find(&self, key: &K) -> Option<usize> {
        let slot = self.visited(key).last()?;
        let entry = self.slots[slot].as_ref()?;
        (entry.key == *key).then_some(slot)
    }

    /// Adds a key, or changes its value and returns the old one.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.insert_watched(key, value, &mut |_, _, _| {})
    }

    /// Like [`insert`](Self::insert), and tells `watch` about each slot on the way: its number, the
    /// key that looks for a place, and what it does there.
    pub fn insert_watched(
        &mut self,
        key: K,
        value: V,
        watch: &mut impl FnMut(usize, &K, Step),
    ) -> Option<V> {
        if let Some(slot) = self.find(&key) {
            let entry = self.slots[slot].as_mut()?;
            return Some(std::mem::replace(&mut entry.value, value));
        }
        if 8 * (self.len + 1) > 7 * self.slots.len() {
            let more = empty(2 * self.slots.len());
            for entry in std::mem::replace(&mut self.slots, more)
                .into_iter()
                .flatten()
            {
                self.place(entry, &mut |_, _, _| {});
            }
        }
        let hash = (self.hash)(&key);
        self.place(Entry { hash, key, value }, watch);
        self.len += 1;
        None
    }

    /// Finds a slot for a key that is not in the table yet.
    fn place(&mut self, mut hand: Entry<K, V>, watch: &mut impl FnMut(usize, &K, Step)) {
        let mut slot = self.home(hand.hash);
        loop {
            let away = self.distance(hand.hash, slot);
            let Some(there) = &self.slots[slot] else {
                watch(slot, &hand.key, Step::Stay);
                self.slots[slot] = Some(hand);
                return;
            };
            if self.takes(away, there.hash, slot) {
                watch(slot, &hand.key, Step::Swap);
                if let Some(there) = &mut self.slots[slot] {
                    std::mem::swap(there, &mut hand);
                }
            } else {
                watch(slot, &hand.key, Step::Next);
            }
            slot = self.after(slot);
        }
    }

    /// Removes a key and returns its value.
    ///
    /// The keys behind it move back by one slot, until one of them is at home or a slot is empty.
    /// So a search never meets a gap, and no slot has to be marked as deleted.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        let mut gap = self.find(key)?;
        let removed = self.slots[gap].take()?;
        self.len -= 1;
        let mut slot = self.after(gap);
        while let Some(entry) = &self.slots[slot] {
            let step = slot.wrapping_sub(gap) & (self.slots.len() - 1);
            if self.distance(entry.hash, slot) >= step {
                self.slots.swap(gap, slot);
                gap = slot;
            } else if self.probing == Probing::RobinHood {
                break; // This key is at home, and with this rule, all keys behind it are too close.
            }
            slot = self.after(slot);
        }
        Some(removed.value)
    }

    /// The Robin Hood rule: a key that is `away` slots from home takes the slot if the key there is
    /// closer to its own home.
    fn takes(&self, away: usize, there: u64, slot: usize) -> bool {
        self.probing == Probing::RobinHood && away > self.distance(there, slot)
    }

    fn home(&self, hash: u64) -> usize {
        hash as usize & (self.slots.len() - 1)
    }

    fn after(&self, slot: usize) -> usize {
        (slot + 1) & (self.slots.len() - 1)
    }

    /// How many slots a key with this hash is away from home. After the last slot comes the first.
    fn distance(&self, hash: u64, slot: usize) -> usize {
        slot.wrapping_sub(self.home(hash)) & (self.slots.len() - 1)
    }
}

fn empty<K, V>(slots: usize) -> Vec<Option<Entry<K, V>>> {
    std::iter::repeat_with(|| None).take(slots).collect()
}
