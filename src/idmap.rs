use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hash, Hasher};

/// Map keyed by node ids or list keys; one multiply instead of SipHash.
pub(crate) type IdMap<V> = HashMap<u64, V, BuildHasherDefault<IdHasher>>;
pub(crate) type IdSet = HashSet<u64, BuildHasherDefault<IdHasher>>;

/// `v` hashed with [`IdHasher`], for ids and cache keys.
pub(crate) fn hash(v: impl Hash) -> u64 {
    let mut h = IdHasher::default();
    v.hash(&mut h);
    h.finish()
}

/// Multiply-xor hasher (FxHash's scheme); not DoS-resistant, so only for
/// keys the app itself produces.
#[derive(Default)]
pub(crate) struct IdHasher(u64);

impl Hasher for IdHasher {
    fn write(&mut self, bytes: &[u8]) {
        let (chunks, rest) = bytes.as_chunks::<8>();
        for &c in chunks {
            self.write_u64(u64::from_le_bytes(c));
        }
        if !rest.is_empty() {
            let mut b = [0; 8];
            b[..rest.len()].copy_from_slice(rest);
            // The length tells "ab" from "ab\0" despite the zero padding.
            b[7] = rest.len() as u8;
            self.write_u64(u64::from_le_bytes(b));
        }
    }
    fn write_u8(&mut self, n: u8) {
        self.write_u64(n as u64);
    }
    fn write_u16(&mut self, n: u16) {
        self.write_u64(n as u64);
    }
    fn write_u32(&mut self, n: u32) {
        self.write_u64(n as u64);
    }
    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0 ^ n).wrapping_mul(0xf135_7aea_2e62_a9c5);
    }
    fn finish(&self) -> u64 {
        // hashbrown buckets by the low bits and tags by the top 7.
        self.0.rotate_left(26)
    }
}

#[cfg(test)]
mod tests {
    use super::hash;

    #[test]
    fn short_tails_and_order_differ() {
        assert_ne!(hash("ab"), hash("ab\0"));
        assert_ne!(hash(("ab", "c")), hash(("a", "bc")));
        assert_ne!(hash((1u64, 2u64)), hash((2u64, 1u64)));
        assert_ne!(hash("abcdefgh1"), hash("abcdefgh2"));
    }
}
