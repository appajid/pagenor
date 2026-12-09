//! Shared bounded chunks keep command rollback snapshots cheap during edits too.
use std::{collections::VecDeque, sync::Arc};
const CHUNK: usize = 64;

#[derive(Clone, Debug)]
pub struct HistoryStack<T: Clone = crate::HistoryEntry> {
    chunks: VecDeque<Arc<Vec<Arc<T>>>>,
    len: usize,
}
impl<T: Clone> Default for HistoryStack<T> {
    fn default() -> Self {
        Self { chunks: VecDeque::new(), len: 0 }
    }
}
impl<T: Clone> HistoryStack<T> {
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn last(&self) -> Option<&T> {
        self.chunks.back().and_then(|c| c.last()).map(Arc::as_ref)
    }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &T> {
        self.chunks.iter().flat_map(|c| c.iter().map(Arc::as_ref))
    }
    pub fn push(&mut self, item: T) {
        if self.chunks.back().is_none_or(|c| c.len() >= CHUNK) {
            self.chunks.push_back(Arc::new(Vec::with_capacity(CHUNK)));
        }
        if let Some(last) = self.chunks.back_mut() {
            Arc::make_mut(last).push(Arc::new(item));
            self.len += 1;
        }
    }
    pub fn pop(&mut self) -> Option<T> {
        if self.is_empty() {
            return None;
        }
        let item = Arc::make_mut(self.chunks.back_mut()?).pop()?;
        self.len -= 1;
        if self.len == 0 {
            self.chunks.clear();
        } else if self.chunks.back().is_some_and(|c| c.is_empty()) {
            self.chunks.pop_back();
        }
        Some(Arc::try_unwrap(item).unwrap_or_else(|item| (*item).clone()))
    }
    pub(crate) fn discard_oldest(&mut self) {
        if self.is_empty() {
            return;
        }
        if let Some(front) = self.chunks.front_mut() {
            let values = Arc::make_mut(front);
            if !values.is_empty() {
                values.remove(0);
                self.len -= 1;
            }
        }
        if self.chunks.front().is_some_and(|c| c.is_empty()) {
            self.chunks.pop_front();
        }
        if self.len == 0 {
            self.chunks.clear();
        }
    }
    /// Drop newer entries without cloning their source documents, including when
    /// a command's rollback snapshot still owns the same chunks.
    pub fn truncate(&mut self, len: usize) {
        while self.len > len {
            let Some(chunk) = self.chunks.back() else { return };
            let start = self.len.saturating_sub(chunk.len());
            if len <= start {
                self.chunks.pop_back();
                self.len = start;
            } else {
                if let Some(chunk) = self.chunks.back_mut() {
                    Arc::make_mut(chunk).truncate(len - start);
                }
                self.len = len;
            }
        }
    }
    /// Vec-compatible fixture/setup operation; normal history evicts with discard_oldest.
    pub fn resize(&mut self, len: usize, value: T) {
        self.truncate(len);
        while self.len < len {
            self.push(value.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn branching_snapshots_and_bounded_eviction_match_a_vec_model() {
        let mut stack = HistoryStack::default();
        let mut model = Vec::new();
        let mut saved = Vec::new();
        let mut seed = 7u64;
        for step in 0..12000 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            match (seed >> 32) % 8 {
                0 => {
                    assert_eq!(stack.pop(), model.pop());
                }
                1 if !model.is_empty() => {
                    stack.discard_oldest();
                    model.remove(0);
                }
                2 => saved.push((stack.clone(), model.clone())),
                3 => {
                    let keep = ((seed >> 16) as usize) % 1200;
                    stack.truncate(keep);
                    model.truncate(keep);
                }
                _ => {
                    stack.push(step);
                    model.push(step);
                }
            }
            if model.len() > 1000 {
                stack.discard_oldest();
                model.remove(0);
            }
            assert_eq!(stack.len(), model.len());
            assert_eq!(stack.last(), model.last());
            assert!(stack.iter().eq(model.iter()));
            assert!(stack.iter().rev().eq(model.iter().rev()));
            if saved.len() > 20 {
                let (old, values) = saved.remove(0);
                assert!(old.iter().eq(values.iter()));
            }
        }
        for (old, values) in saved {
            assert!(old.iter().eq(values.iter()));
        }
        while !model.is_empty() {
            assert_eq!(stack.pop(), model.pop());
        }
        assert!(stack.pop().is_none());
        stack.push(42);
        assert_eq!(stack.last(), Some(&42));
    }
    #[test]
    fn snapshot_edit_clones_at_most_one_chunk_and_eviction_clones_no_entries() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        #[derive(Debug)]
        struct Counted(Arc<AtomicUsize>);
        impl Clone for Counted {
            fn clone(&self) -> Self {
                self.0.fetch_add(1, Ordering::Relaxed);
                Self(self.0.clone())
            }
        }
        let count = Arc::new(AtomicUsize::new(0));
        let mut stack = Arc::new(HistoryStack::default());
        for _ in 0..1000 {
            Arc::make_mut(&mut stack).push(Counted(count.clone()));
        }
        count.store(0, Ordering::Relaxed);
        let snapshot = stack.clone();
        assert_eq!(count.load(Ordering::Relaxed), 0);
        Arc::make_mut(&mut stack).push(Counted(count.clone()));
        assert_eq!(count.load(Ordering::Relaxed), 0);
        let n = count.load(Ordering::Relaxed);
        Arc::make_mut(&mut stack).discard_oldest();
        assert_eq!(count.load(Ordering::Relaxed), n);
        assert_eq!(snapshot.len(), 1000);
        assert_eq!(stack.len(), 1000);
        let snap = stack.clone();
        count.store(0, Ordering::Relaxed);
        Arc::make_mut(&mut stack).pop();
        assert!(count.load(Ordering::Relaxed) <= 1);
        assert_eq!(snap.len(), 1000);
        let retained = stack.clone();
        count.store(0, Ordering::Relaxed);
        Arc::make_mut(&mut stack).truncate(40);
        assert_eq!(stack.len(), 40);
        assert_eq!(retained.len(), 999);
        assert_eq!(count.load(Ordering::Relaxed), 0);
        Arc::make_mut(&mut stack).truncate(100);
        assert_eq!(stack.len(), 40);
        Arc::make_mut(&mut stack).truncate(0);
        assert!(stack.is_empty());
        assert_eq!(count.load(Ordering::Relaxed), 0);
    }
    #[test]
    fn eviction_releases_removed_entries_after_the_rollback_snapshot_drops() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct Live(Arc<AtomicUsize>);
        impl Live {
            fn new(n: Arc<AtomicUsize>) -> Self {
                n.fetch_add(1, Ordering::Relaxed);
                Self(n)
            }
        }
        impl Clone for Live {
            fn clone(&self) -> Self {
                Self::new(self.0.clone())
            }
        }
        impl Drop for Live {
            fn drop(&mut self) {
                self.0.fetch_sub(1, Ordering::Relaxed);
            }
        }
        let live = Arc::new(AtomicUsize::new(0));
        let mut stack = Arc::new(HistoryStack::default());
        for _ in 0..1000 {
            Arc::make_mut(&mut stack).push(Live::new(live.clone()));
        }
        for _ in 0..250 {
            let guard = stack.clone();
            let current = Arc::make_mut(&mut stack);
            current.push(Live::new(live.clone()));
            current.discard_oldest();
            assert_eq!(current.len(), 1000);
            assert_eq!(live.load(Ordering::Relaxed), 1001);
            drop(guard);
            assert_eq!(live.load(Ordering::Relaxed), 1000);
        }
        let saved = stack.clone();
        Arc::make_mut(&mut stack).truncate(25);
        assert_eq!(stack.len(), 25);
        assert_eq!(live.load(Ordering::Relaxed), 1000);
        drop(saved);
        assert_eq!(live.load(Ordering::Relaxed), 25);
        drop(stack);
        assert_eq!(live.load(Ordering::Relaxed), 0);
    }
}
