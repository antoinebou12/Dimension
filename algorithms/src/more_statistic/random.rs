//! A small and fast generator of random numbers.

/// PCG-XSH-RR: 16 bytes of state, and the same numbers on every computer for the same seed.
///
/// A linear congruential generator moves the state, and a rotation that depends on the state hides
/// its patterns. It is good for simulations and games. An attacker can predict it, so never use it
/// for passwords or keys.
///
/// O'Neill, *PCG: A Family of Simple Fast Space-Efficient Statistically Good Algorithms for Random
/// Number Generation*, 2014.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::Pcg32;
///
/// let mut random = Pcg32::new(7);
/// let roll = random.below(6) + 1;
/// assert!((1..=6).contains(&roll));
/// assert!((0.0..1.0).contains(&random.unit()));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pcg32 {
    state: u64,
    stream: u64,
}

impl Pcg32 {
    /// Starts at a seed. Different seeds give unrelated numbers.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self::with_stream(seed, 0xda3e_39cb_94b9_5bdb)
    }

    /// Starts at a seed in one of 2⁶³ streams. The same seed gives other numbers in each stream,
    /// so every pixel or thread can have its own.
    #[must_use]
    pub fn with_stream(seed: u64, stream: u64) -> Self {
        let mut new = Self {
            state: 0,
            stream: (stream << 1) | 1,
        };
        new.next_u32();
        new.state = new.state.wrapping_add(seed);
        new.next_u32();
        new
    }

    /// The next 32 random bits.
    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(self.stream);
        let mixed = (((old >> 18) ^ old) >> 27) as u32;
        mixed.rotate_right((old >> 59) as u32)
    }

    /// The next 64 random bits.
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        (u64::from(self.next_u32()) << 32) | u64::from(self.next_u32())
    }

    /// A number from 0 up to, but not including, 1, with all 53 bits of an `f64`.
    #[inline]
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1_u64 << 53) as f64
    }

    /// Like [`unit`](Self::unit), but with the 24 bits of an `f32` and half the work.
    #[inline]
    pub fn unit_f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / (1_u32 << 24) as f32
    }

    /// A whole number from 0 up to, but not including, `limit`, all equally likely.
    ///
    /// Uses a multiplication instead of a remainder, and draws again in the rare case where some
    /// numbers would be more likely (Lemire, 2019).
    ///
    /// # Panics
    ///
    /// If `limit` is 0.
    #[inline]
    pub fn below(&mut self, limit: u32) -> u32 {
        assert!(limit > 0, "there is no number below 0");
        let mut wide = u64::from(self.next_u32()) * u64::from(limit);
        if (wide as u32) < limit {
            let unfair = limit.wrapping_neg() % limit;
            while (wide as u32) < unfair {
                wide = u64::from(self.next_u32()) * u64::from(limit);
            }
        }
        (wide >> 32) as u32
    }

    /// Puts a slice into random order, where every order is equally likely (Fisher-Yates).
    ///
    /// # Panics
    ///
    /// If the slice has more than 2³² − 1 items.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        let count = u32::try_from(items.len()).expect("too many items for 32 bits");
        for i in (1..count).rev() {
            items.swap(i as usize, self.below(i + 1) as usize);
        }
    }
}
