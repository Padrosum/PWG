/// Küçük, hızlı ve serileştirilebilir PCG32.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Pcg32 {
    state: u64,
    inc: u64,
}

impl Pcg32 {
    pub fn new(seed: u64) -> Self {
        let mut r = Self {
            state: 0,
            inc: (seed << 1) | 1,
        };
        r.next_u32();
        r.state = r.state.wrapping_add(seed);
        r.next_u32();
        r
    }

    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(6364136223846793005).wrapping_add(self.inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    /// [0, n) aralığında; n = 0 ise 0.
    pub fn below(&mut self, n: u32) -> u32 {
        if n == 0 { 0 } else { self.next_u32() % n }
    }

    pub fn range(&mut self, lo: u32, hi: u32) -> u32 {
        if hi <= lo {
            lo
        } else {
            lo + self.below(hi - lo)
        }
    }

    /// Yalnız ilk `k` öğeyi rastgele seçer (kısmi Fisher-Yates): baştaki `k`
    /// öğe bütün dilimden eşit olasılıkla seçilmiş olur, geri kalanın sırası
    /// belirsizdir. Büyük listede yalnız baştan birkaç öğe gerekiyorsa
    /// `shuffle`'dan çok daha ucuz.
    pub fn sample_front<T>(&mut self, items: &mut [T], k: usize) {
        let n = items.len();
        for i in 0..k.min(n.saturating_sub(1)) {
            let j = i + self.below((n - i) as u32) as usize;
            items.swap(i, j);
        }
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.below(i as u32 + 1) as usize;
            items.swap(i, j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence() {
        let mut a = Pcg32::new(1234);
        let mut b = Pcg32::new(1234);
        for _ in 0..100 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
    }

    #[test]
    fn sample_front_is_a_permutation_and_spreads() {
        let mut r = Pcg32::new(5);
        let mut hits = [0u32; 10];
        for _ in 0..5_000 {
            let mut v: Vec<u32> = (0..10).collect();
            r.sample_front(&mut v, 3);
            let mut s = v.clone();
            s.sort_unstable();
            assert_eq!(s, (0..10).collect::<Vec<_>>());
            for &x in &v[..3] {
                hits[x as usize] += 1;
            }
        }
        // Her öğe başa yaklaşık 1500 kez gelmeli.
        assert!(hits.iter().all(|&h| (1300..1700).contains(&h)), "{hits:?}");
    }

    #[test]
    fn range_is_bounded() {
        let mut r = Pcg32::new(9);
        for _ in 0..10_000 {
            assert!((3..7).contains(&r.range(3, 7)));
        }
    }
}
