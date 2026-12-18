//! Minimal event system: topics and subscribers. Handlers run synchronously and may not panic the host.
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};

pub type Handler = Box<dyn FnMut(&str) + Send>;

#[derive(Default)]
pub struct EventBus { subs: HashMap<String, Vec<(String, Handler)>> }

impl EventBus {
    pub fn subscribe(&mut self, topic: &str, owner: &str, h: Handler) { self.subs.entry(topic.into()).or_default().push((owner.into(), h)); }
    pub fn unsubscribe_owner(&mut self, owner: &str) { for v in self.subs.values_mut() { v.retain(|(o, _)| o != owner); } }
    /// Returns owners whose handler panicked, so the host can mark them faulted.
    pub fn publish(&mut self, topic: &str, payload: &str) -> Vec<String> {
        let mut faulted = vec![];
        if let Some(v) = self.subs.get_mut(topic) {
            for (owner, h) in v.iter_mut() {
                if catch_unwind(AssertUnwindSafe(|| h(payload))).is_err() { faulted.push(owner.clone()); }
            }
        }
        faulted
    }
}
