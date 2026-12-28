//! Each renderer thread owns its CPU snapshots. A guest address only
//! locates a candidate. Callers must check contents before using a result.
use std::collections::{HashMap, VecDeque};
use std::hash::Hash;

pub(super) struct MeshCache<K, V> {
    budget: usize,
    bytes: usize,
    entries: HashMap<K, (usize, V)>,
    order: VecDeque<K>,
}

impl<K: Copy + Eq + Hash, V> MeshCache<K, V> {
    pub(super) fn new(budget: usize) -> Self {
        Self {
            budget,
            bytes: 0,
            entries: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    pub(super) fn get(&self, key: K) -> Option<&V> {
        self.entries.get(&key).map(|(_, snapshot)| snapshot)
    }

    pub(super) fn insert(&mut self, key: K, bytes: usize, snapshot: V) {
        if bytes > self.budget {
            return;
        }
        if let Some((old, _)) = self.entries.remove(&key) {
            self.bytes -= old;
            self.order.retain(|k| *k != key);
        }
        while self.bytes > self.budget - bytes || self.entries.len() >= 1024 {
            let Some(first) = self.order.pop_front() else {
                return;
            };
            if let Some((size, _)) = self.entries.remove(&first) {
                self.bytes -= size;
            }
        }
        self.bytes += bytes;
        self.order.push_back(key);
        self.entries.insert(key, (bytes, snapshot));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replacement_and_fifo_eviction_respect_the_byte_budget() {
        let mut cache = MeshCache::new(10);
        cache.insert(1, 4, 'a');
        cache.insert(2, 5, 'b');
        cache.insert(1, 5, 'c');
        cache.insert(3, 4, 'd');
        cache.insert(4, 11, 'e');
        assert_eq!(cache.get(2), None);
        assert_eq!(cache.get(1), Some(&'c'));
        assert_eq!(cache.get(3), Some(&'d'));
        assert_eq!(cache.get(4), None);
        assert_eq!(cache.bytes, 9);
    }
}
