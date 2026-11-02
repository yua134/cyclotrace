use core::ops::Add;

use crate::Ordering;

pub trait Countable {
    type Value: Add<Output = Self::Value> + Copy;

    fn new() -> Self;
    fn load(&self, ordering: Ordering) -> Self::Value;
    fn store(&self, val: Self::Value, ordering: Ordering);
    fn init(&self);
    fn is_empty(&self) -> bool;
    fn into_usize(val: Self::Value) -> usize;
    fn from_usize(val: usize) -> Self::Value;
}

#[cfg(any(feature = "portable-atomic", target_has_atomic = "64"))]
pub struct U64Counter {
    counter: crate::AtomicU64,
}

impl Countable for U64Counter {
    type Value = u64;

    fn new() -> Self {
        Self { counter: crate::AtomicU64::new(0) }
    }

    fn load(&self, ordering: Ordering) -> Self::Value {
        self.counter.load(ordering)
    }

    fn store(&self, val: Self::Value, ordering: Ordering) {
        self.counter.store(val, ordering);
    }

    fn init(&self) {}

    fn is_empty(&self) -> bool {
        self.counter.load(Ordering::Acquire) == 0
    }

    fn into_usize(val: Self::Value) -> usize {
        val as usize
    }

    fn from_usize(val: usize) -> Self::Value {
        val as Self::Value
    }
}

pub struct U32Counter {
    counter: crate::AtomicU32,
    is_empty: crate::AtomicBool,
}

impl Countable for U32Counter {
    type Value = u32;

    fn new() -> Self {
        Self { counter: crate::AtomicU32::new(0), is_empty: crate::AtomicBool::new(true) }
    }

    fn load(&self, ordering: Ordering) -> Self::Value {
        self.counter.load(ordering)
    }

    fn store(&self, val: Self::Value, ordering: Ordering) {
        self.counter.store(val, ordering);
    }

    fn init(&self) {
        self.is_empty.store(true, Ordering::Relaxed);
    }

    fn is_empty(&self) -> bool {
        self.is_empty.load(Ordering::Relaxed)
    }

    fn into_usize(val: Self::Value) -> usize {
        val as usize
    }

    fn from_usize(val: usize) -> Self::Value {
        val as Self::Value
    }
}