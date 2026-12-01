use alloc::collections::VecDeque;
use alloc::vec;
use alloc::vec::Vec;

/// Tracks resource allocation and checks whether requests leave a safe state.
pub struct DeadlockTracker {
    enabled: bool,
    available: Vec<usize>,
    allocation: Vec<Vec<usize>>,
    need: Vec<Vec<usize>>,
    wait_queues: Vec<VecDeque<usize>>,
}

impl DeadlockTracker {
    /// Create an empty, disabled resource tracker.
    pub fn new() -> Self {
        Self {
            enabled: false,
            available: Vec::new(),
            allocation: Vec::new(),
            need: Vec::new(),
            wait_queues: Vec::new(),
        }
    }

    /// Register a resource and its currently available instance count.
    pub fn add_resource(&mut self, resource: usize, available: usize) {
        while self.available.len() <= resource {
            self.available.push(0);
            self.wait_queues.push(VecDeque::new());
            for row in self.allocation.iter_mut() {
                row.push(0);
            }
            for row in self.need.iter_mut() {
                row.push(0);
            }
        }
        self.available[resource] = available;
    }

    fn ensure_task(&mut self, tid: usize) {
        while self.allocation.len() <= tid {
            self.allocation.push(vec![0; self.available.len()]);
            self.need.push(vec![0; self.available.len()]);
        }
    }

    fn is_safe(&self) -> bool {
        let mut work = self.available.clone();
        let mut finish = vec![false; self.allocation.len()];
        loop {
            let mut found = false;
            for tid in 0..self.allocation.len() {
                if !finish[tid]
                    && self.need[tid]
                        .iter()
                        .zip(work.iter())
                        .all(|(need, available)| need <= available)
                {
                    for (work, allocated) in work.iter_mut().zip(self.allocation[tid].iter()) {
                        *work += allocated;
                    }
                    finish[tid] = true;
                    found = true;
                }
            }
            if !found {
                return finish.iter().all(|done| *done);
            }
        }
    }

    /// Enable or disable checking, rejecting enablement for an unsafe state.
    pub fn enable(&mut self, enabled: bool) -> bool {
        if enabled && !self.is_safe() {
            return false;
        }
        self.enabled = enabled;
        true
    }

    /// Record a request, returning false if it would make the state unsafe.
    pub fn request(&mut self, tid: usize, resource: usize) -> bool {
        self.ensure_task(tid);
        if self.available[resource] > 0 {
            self.available[resource] -= 1;
            self.allocation[tid][resource] += 1;
            if self.enabled && !self.is_safe() {
                self.available[resource] += 1;
                self.allocation[tid][resource] -= 1;
                return false;
            }
            return true;
        }
        self.need[tid][resource] += 1;
        self.wait_queues[resource].push_back(tid);
        if self.enabled && !self.is_safe() {
            self.need[tid][resource] -= 1;
            let position = self.wait_queues[resource]
                .iter()
                .position(|waiting_tid| *waiting_tid == tid)
                .unwrap();
            self.wait_queues[resource].remove(position);
            false
        } else {
            true
        }
    }

    /// Record that a queued or immediate request has acquired its resource.
    pub fn acquired(&mut self, tid: usize, resource: usize) {
        if self.need[tid][resource] == 0 {
            return;
        }
        self.need[tid][resource] -= 1;
        let position = self.wait_queues[resource]
            .iter()
            .position(|waiting_tid| *waiting_tid == tid);
        if let Some(position) = position {
            self.wait_queues[resource].remove(position);
            self.available[resource] -= 1;
            self.allocation[tid][resource] += 1;
        }
    }

    /// Release a resource, using semaphore-style accounting when shared is true.
    pub fn release(&mut self, tid: usize, resource: usize, shared: bool) {
        if shared {
            self.ensure_task(tid);
            if self.allocation[tid][resource] > 0 {
                self.allocation[tid][resource] -= 1;
            }
        } else if self.allocation[tid][resource] > 0 {
            self.allocation[tid][resource] -= 1;
        } else {
            return;
        }
        if let Some(waiting_tid) = self.wait_queues[resource].pop_front() {
            self.need[waiting_tid][resource] -= 1;
            self.allocation[waiting_tid][resource] += 1;
        } else {
            self.available[resource] += 1;
        }
    }
}
