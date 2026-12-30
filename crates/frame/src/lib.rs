//! Frame types and fixed-size buffer management.
//!
//! Design rule: allocate at startup (and on resolution change) only.
//! Steady-state operation reuses buffers from a fixed pool and passes
//! frames through a capacity-1 "latest frame" slot so latency never
//! accumulates in a queue.

use std::sync::{Condvar, Mutex};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct RgbaFrame {
    pub width: u32,
    pub height: u32,
    /// RGBA8 pixels, row-major, `width * height * 4` bytes.
    pub pixels: Vec<u8>,
    pub captured_at: Instant,
    pub sequence: u64,
}

impl RgbaFrame {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; (width as usize) * (height as usize) * 4],
            captured_at: Instant::now(),
            sequence: 0,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
        self.pixels
            .resize((width as usize) * (height as usize) * 4, 0);
    }
}

/// Fixed-count pool of reusable frame buffers.
pub struct BufferPool {
    buffers: Mutex<Vec<RgbaFrame>>,
    capacity: usize,
}

impl BufferPool {
    pub fn new(capacity: usize, width: u32, height: u32) -> Self {
        let buffers = (0..capacity).map(|_| RgbaFrame::new(width, height)).collect();
        Self {
            buffers: Mutex::new(buffers),
            capacity,
        }
    }

    /// Take a buffer from the pool. Returns `None` when the pool is
    /// exhausted; callers should drop the frame instead of allocating.
    pub fn acquire(&self) -> Option<RgbaFrame> {
        self.buffers.lock().expect("pool mutex poisoned").pop()
    }

    pub fn release(&self, frame: RgbaFrame) {
        let mut buffers = self.buffers.lock().expect("pool mutex poisoned");
        if buffers.len() < self.capacity {
            buffers.push(frame);
        }
        // Excess buffers are dropped here, keeping memory bounded.
    }

    pub fn available(&self) -> usize {
        self.buffers.lock().expect("pool mutex poisoned").len()
    }
}

/// Capacity-1 slot holding only the newest frame.
///
/// Producers overwrite any unconsumed frame (counted as dropped) instead
/// of queueing, which keeps end-to-end latency bounded.
pub struct LatestSlot<T> {
    inner: Mutex<SlotInner<T>>,
    ready: Condvar,
}

struct SlotInner<T> {
    value: Option<T>,
    dropped: u64,
    closed: bool,
}

impl<T> LatestSlot<T> {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(SlotInner {
                value: None,
                dropped: 0,
                closed: false,
            }),
            ready: Condvar::new(),
        }
    }

    pub fn put(&self, value: T) {
        let mut inner = self.inner.lock().expect("slot mutex poisoned");
        if inner.value.is_some() {
            inner.dropped += 1;
        }
        inner.value = Some(value);
        self.ready.notify_one();
    }

    /// Block until a frame is available or the slot is closed.
    pub fn take(&self) -> Option<T> {
        let mut inner = self.inner.lock().expect("slot mutex poisoned");
        loop {
            if let Some(value) = inner.value.take() {
                return Some(value);
            }
            if inner.closed {
                return None;
            }
            inner = self.ready.wait(inner).expect("slot mutex poisoned");
        }
    }

    pub fn close(&self) {
        let mut inner = self.inner.lock().expect("slot mutex poisoned");
        inner.closed = true;
        self.ready.notify_all();
    }

    pub fn dropped(&self) -> u64 {
        self.inner.lock().expect("slot mutex poisoned").dropped
    }
}

impl<T> Default for LatestSlot<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_is_bounded() {
        let pool = BufferPool::new(2, 4, 4);
        let a = pool.acquire().expect("first buffer");
        let b = pool.acquire().expect("second buffer");
        assert!(pool.acquire().is_none());
        pool.release(a);
        pool.release(b);
        assert_eq!(pool.available(), 2);
    }

    #[test]
    fn latest_slot_drops_old_frames() {
        let slot = LatestSlot::new();
        slot.put(1);
        slot.put(2);
        assert_eq!(slot.take(), Some(2));
        assert_eq!(slot.dropped(), 1);
    }
}
