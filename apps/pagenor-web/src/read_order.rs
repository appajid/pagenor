//! Retain request order while browser reads complete independently.
use std::collections::VecDeque;

pub(crate) struct ReadOrder<T> {
    first: u64,
    next: u64,
    slots: VecDeque<Option<Option<T>>>,
}
impl<T> Default for ReadOrder<T> {
    fn default() -> Self {
        Self { first: 0, next: 0, slots: VecDeque::new() }
    }
}
impl<T> ReadOrder<T> {
    pub(crate) fn reserve(&mut self) -> Option<u64> {
        let ticket = self.next;
        self.next = self.next.checked_add(1)?;
        self.slots.push_back(None);
        Some(ticket)
    }
    /// None completes a cancelled/failed read; successors must not remain blocked.
    pub(crate) fn complete(&mut self, ticket: u64, value: Option<T>) -> Vec<T> {
        let Some(index) = ticket.checked_sub(self.first).and_then(|i| usize::try_from(i).ok()) else {
            return vec![];
        };
        let Some(slot) = self.slots.get_mut(index) else {
            return vec![];
        };
        if slot.is_some() {
            return vec![];
        }
        *slot = Some(value);
        let mut ready = vec![];
        while self.slots.front().is_some_and(Option::is_some) {
            if let Some(Some(Some(value))) = self.slots.pop_front() {
                ready.push(value);
            }
            self.first = self.first.saturating_add(1);
        }
        ready
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn later_reads_wait_for_previous_requests_and_duplicate_completion_is_ignored() {
        let mut q = ReadOrder::default();
        let a = q.reserve().unwrap();
        let b = q.reserve().unwrap();
        let c = q.reserve().unwrap();
        assert!(q.complete(c, Some("Third")).is_empty());
        assert!(q.complete(b, Some("Second")).is_empty());
        assert!(q.complete(b, Some("Wrong")).is_empty());
        assert_eq!(q.complete(a, Some("First")), ["First", "Second", "Third"]);
        assert!(q.complete(a, Some("Late")).is_empty());
    }
    #[test]
    fn cancelled_failed_and_successive_batches_release_in_order() {
        let mut q = ReadOrder::default();
        let a = q.reserve().unwrap();
        let b = q.reserve().unwrap();
        assert!(q.complete(b, Some("B")).is_empty());
        let c = q.reserve().unwrap();
        assert!(q.complete(c, None).is_empty());
        assert_eq!(q.complete(a, None), ["B"]);
        let d = q.reserve().unwrap();
        assert_eq!(q.complete(d, Some("D")), ["D"]);
        assert!(q.slots.is_empty());
    }
}
