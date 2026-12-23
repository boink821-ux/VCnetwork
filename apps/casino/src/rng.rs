//! Fair random numbers: xoshiro256** started from the system's randomness.

use std::hash::{BuildHasher, Hasher};

pub struct Rng([u64; 4]);

impl Rng {
    pub fn new() -> Rng {
        let mut s = [0u64; 4];
        for (i, v) in s.iter_mut().enumerate() {
            // Each RandomState has the system's own random keys.
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_usize(i);
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
            h.write_u64(t);
            *v = h.finish();
        }
        s[0] |= 1;
        Rng(s)
    }

    pub fn from_seed(seed: u64) -> Rng {
        let mut z = seed;
        Rng(std::array::from_fn(|_| {
            z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut x = z;
            x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            x ^ (x >> 31)
        }))
    }

    pub fn next(&mut self) -> u64 {
        let s = &mut self.0;
        let out = s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        out
    }

    /// 0 up to `n`, every value as likely as another.
    pub fn below(&mut self, n: u32) -> u32 {
        let n = u64::from(n.max(1));
        let zone = u64::MAX - u64::MAX % n;
        loop {
            let v = self.next();
            if v < zone {
                return (v % n) as u32;
            }
        }
    }

    pub fn shuffle<T>(&mut self, all: &mut [T]) {
        for i in (1..all.len()).rev() {
            all.swap(i, self.below(i as u32 + 1) as usize);
        }
    }
}
