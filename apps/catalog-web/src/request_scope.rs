//! Request generations survive route disposal without retaining disposed signals.
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
#[cfg(target_arch = "wasm32")]
use std::{cell::RefCell, collections::HashMap};

#[cfg(target_arch = "wasm32")]
thread_local! {
    // Browser objects stay on the JS thread; RequestScope remains Send + Sync
    // for Leptos StoredValue. Registrations are removed when each read finishes.
    static READS: RefCell<HashMap<usize, HashMap<u64, web_sys::AbortController>>> = Default::default();
}
#[cfg(target_arch = "wasm32")]
static READ_ID: AtomicU64 = AtomicU64::new(0);
#[derive(Clone, Default)]
pub struct RequestScope {
    generation: Arc<AtomicU64>,
    disposed: Arc<AtomicBool>,
}
impl RequestScope {
    #[cfg(target_arch = "wasm32")]
    pub fn new() -> Self {
        let scope = Self::default();
        let cleanup = scope.clone();
        leptos::prelude::on_cleanup(move || cleanup.dispose());
        scope
    }
    pub fn begin(&self) -> Ticket {
        let next = self
            .generation
            .fetch_add(1, Ordering::SeqCst)
            .wrapping_add(1);
        #[cfg(target_arch = "wasm32")]
        self.abort_reads();
        Ticket { scope: self.clone(), generation: next }
    }
    #[cfg(any(target_arch = "wasm32", test))]
    fn dispose(&self) {
        self.disposed.store(true, Ordering::SeqCst);
        #[cfg(target_arch = "wasm32")]
        self.abort_reads();
    }
    #[cfg(target_arch = "wasm32")]
    fn key(&self) -> usize {
        Arc::as_ptr(&self.generation) as usize
    }
    #[cfg(target_arch = "wasm32")]
    fn abort_reads(&self) {
        // Release the RefCell borrow before abort dispatches browser events.
        let reads =
            READS.with(|registry| registry.borrow_mut().remove(&self.key()));
        for controller in
            reads.into_iter().flat_map(|reads| reads.into_values())
        {
            controller.abort();
        }
    }
}
pub struct Ticket {
    scope: RequestScope,
    generation: u64,
}
impl Ticket {
    #[cfg(target_arch = "wasm32")]
    pub fn register_read(
        &self,
        controller: web_sys::AbortController,
    ) -> ReadRegistration {
        let id = READ_ID.fetch_add(1, Ordering::SeqCst);
        if self.is_current() {
            READS.with(|registry| {
                registry
                    .borrow_mut()
                    .entry(self.scope.key())
                    .or_default()
                    .insert(id, controller.clone())
            });
        } else {
            controller.abort();
        }
        ReadRegistration { key: self.scope.key(), id, controller }
    }
    pub fn is_current(&self) -> bool {
        !self.scope.disposed.load(Ordering::SeqCst)
            && self.scope.generation.load(Ordering::SeqCst) == self.generation
    }
}
#[cfg(target_arch = "wasm32")]
pub struct ReadRegistration {
    key: usize,
    id: u64,
    controller: web_sys::AbortController,
}
#[cfg(target_arch = "wasm32")]
impl Drop for ReadRegistration {
    fn drop(&mut self) {
        READS.with(|registry| {
            let mut registry = registry.borrow_mut();
            if let Some(reads) = registry.get_mut(&self.key) {
                reads.remove(&self.id);
                if reads.is_empty() {
                    registry.remove(&self.key);
                }
            }
        });
        // Also cancel an unfinished fetch if its Rust future was dropped.
        self.controller.abort();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn out_of_order_response_and_disposal_cannot_commit() {
        let scope = RequestScope::default();
        let slow = scope.begin();
        let fast = scope.begin();
        assert!(!slow.is_current());
        assert!(fast.is_current());
        scope.dispose();
        assert!(!fast.is_current());
    }
}
