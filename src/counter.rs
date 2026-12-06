use crate::Ordering;

pub trait Countable {
    type Val;
    fn new() -> Self;
    fn is_empty(&self) -> bool;
    fn val_zero() -> Self::Val;
}

#[cfg(any(feature = "portable-atomic", target_has_atomic = "64"))]
#[repr(transparent)]
pub struct U64Counter {
    pub(crate) counter: crate::AtomicU64,
}
impl U64Counter {
    #[cfg(not(feature = "loom"))]
    #[inline(always)]
    pub(crate) const fn new() -> Self {
        Self {
            counter: crate::AtomicU64::new(0),
        }
    }
}

impl Countable for U64Counter {
    type Val = u64;

    #[cfg(not(feature = "loom"))]
    #[inline(always)]
    fn new() -> Self {
        Self::new()
    }

    #[cfg(feature = "loom")]
    fn new() -> Self {
        Self {
            counter: crate::AtomicU64::new(0),
        }
    }

    #[inline(always)]
    fn is_empty(&self) -> bool {
        self.counter.load(Ordering::Acquire) == 0
    }

    #[inline(always)]
    fn val_zero() -> Self::Val {
        0
    }
}

pub struct U32Counter {
    pub(crate) counter: crate::AtomicU32,
    is_empty: crate::AtomicBool,
}

impl U32Counter {
    #[cfg(not(feature = "loom"))]
    #[inline(always)]
    pub(crate) const fn new() -> Self {
        Self {
            counter: crate::AtomicU32::new(0),
            is_empty: crate::AtomicBool::new(true),
        }
    }
}

impl Countable for U32Counter {
    type Val = u32;

    #[cfg(not(feature = "loom"))]
    #[inline(always)]
    fn new() -> Self {
        Self::new()
    }

    #[cfg(feature = "loom")]
    fn new() -> Self {
        Self {
            counter: crate::AtomicU32::new(0),
            is_empty: crate::AtomicBool::new(true),
        }
    }

    #[inline(always)]
    fn is_empty(&self) -> bool {
        self.is_empty.load(Ordering::Relaxed)
    }

    #[inline(always)]
    fn val_zero() -> Self::Val {
        0
    }
}