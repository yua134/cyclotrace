use core::{ops::RangeBounds, sync::atomic::Ordering};

use bytemuck::NoUninit;

use crate::{AtomicBool, buffer::Buffer, counter::{Countable, U64Counter, U32Counter}, sink::Sink};

/// A static buffer that can be used in a static context.
pub struct StaticBuffer<T, const N: usize, C = U64Counter> {
    buf: Buffer<T, C, N>,
    writer: AtomicBool,
}

macro_rules! implement_static_buffer {
    ($counter:ty: $val:ty) => {
        impl<T: NoUninit, const N: usize> StaticBuffer<T, N, $counter> {
            /// Creates a new statical buffer.
            ///
            /// N must be greater than 2, because the writer must not write to the slot that the reader is reading.
            ///
            /// N must be a power of 2 for better performance.
            ///
            /// T must be [`bytemuck::NoUninit`], because the reader can read the value while the writer is writing and the value mustn't be uninitialized.
            ///
            /// `size_of::<T>()` * N must be a multiple of the size of [`crate::ATOMIC_SIZE`].
            ///
            /// # Panics
            /// This function panics if any of the above conditions are not met.
            #[allow(clippy::new_without_default)]
            #[inline]
            #[cfg(not(feature = "loom"))]
            pub const fn new() -> Self {
                Self {
                    buf: Buffer::new(<$counter>::new()),
                    writer: AtomicBool::new(false),
                }
            }

            #[allow(clippy::new_without_default)]
            #[cfg(feature = "loom")]
            pub fn new() -> Self {
                Self {
                    buf: Buffer::new(<$counter>::new()),
                    writer: AtomicBool::new(false),
                }
            }

            #[inline]
            /// Checks if the buffer is empty.
            pub fn is_empty(&self) -> bool {
                self.buf.is_empty()
            }

            #[inline]
            /// Gets a writer for the buffer. This function returns `None` if there is already a writer.
            pub fn get_writer(&self) -> Option<Writer<'_, T, N, $counter>> {
                // Buffer::write() requires a synchronization with the previous write, so a happens-before relationship is necessary to synchronize the writer's drop or the write.
                let writer = self.writer.swap(true, Ordering::Acquire);
                if writer {
                    None
                } else {
                    let tail = self.buf.tail();
                    Some(Writer {
                        buf: self,
                        tail,
                        _marker: core::marker::PhantomData,
                    })
                }
            }

            #[must_use]
            #[inline]
            /// Gets the value at the n-th position from the latest value. n must be less than N - 1.
            ///
            /// Returns None if there is already a writer.
            ///
            /// This function is not recommended for use in hot paths, as it performs a atomic swap for every write. We recommend using [Self::get_writer](Self::get_writer) instead.
            pub fn write(&self, value: T) -> Option<()> {
                // Buffer::write() requires a synchronization with the previous write, so a happens-before relationship is necessary to synchronize the writer's drop or the write.
                let writer = self.writer.swap(true, Ordering::Acquire);
                if writer {
                    None
                } else {
                    // SAFETY: only one thread can call this function, so no concurrent write is possible.
                    unsafe {
                        let tail = self.buf.tail();
                        let _ = self.buf.write(value, tail);
                    }
                    self.writer.store(false, Ordering::Release);
                    Some(())
                }
            }

            #[inline]
            /// Gets the value at the n-th position from the latest value. n must be less than N - 1.
            ///
            /// Returns None if the buffer is empty, now overwritten or if n is out of bounds
            ///
            /// This function is wait-free, so it will never block the thread.
            pub fn try_read(&self, n: usize) -> Option<T> {
                self.buf.try_read(n)
            }

            #[deprecated(
                since = "0.2.0",
                note = "This function will be removed in the next version. Use `try_read` instead."
            )]
            #[inline]
            /// This function is deprecated. Use [`Self::try_read`](Self::try_read) instead.
            pub fn get(&self, n: usize) -> Option<T> {
                self.buf.try_read(n)
            }

            #[inline]
            /// Gets the latest value. Returns None if the buffer is empty or now overwritten.
            ///
            /// This function is wait-free, so it will never block the thread.
            ///
            /// This is a convenience method for [`Self::try_read(0)`](Self::try_read).
            pub fn try_read_latest(&self) -> Option<T> {
                self.try_read(0)
            }

            #[deprecated(
                since = "0.2.0",
                note = "This function will be removed in the next version. Use `try_read_latest` instead."
            )]
            #[inline]
            /// This function is deprecated. Use [`Self::try_read_latest`](Self::try_read_latest) instead.
            pub fn get_latest(&self) -> Option<T> {
                self.try_read_latest()
            }

            #[inline]
            #[must_use]
            /// Gets the values in the specified range. The range is specified by the n-th position from the latest value, and the range must be less than N - 1.
            ///
            /// Returns false if the buffer is empty, now overwritten or if the range is invalid.
            ///
            /// This function is wait-free, so it will never block the thread.
            ///
            /// Provides an atomic snapshot of the specified range. Unlike calling [`Self::try_read`](Self::try_read) multiple times, this ensures all returned values are consistent with the same buffer state, preventing temporal inconsistency (tearing) across different slots.
            ///
            /// Attempting to read a range equivalent to the entire buffer size may increase the frequency of returning None. This is because the reader is more likely to be preempted by the writer while reading, which increases the chance of the buffer being overwritten during the read operation.
            ///
            /// # Panics
            /// This function panics if the Sink implementation panics, for example, if the buffer is a slice or array and the range is out of bounds. See implementations of [Sink](crate::Sink) for more details.
            pub fn try_read_range<R, S>(&self, range: R, buf: &mut S) -> bool
            where
                S: Sink<Item = T> + ?Sized,
                R: RangeBounds<usize>,
            {
                self.buf.try_read_range(range, buf)
            }

            #[deprecated(
                since = "0.2.0",
                note = "This function will be removed in the next version. Use `try_read_range` instead."
            )]
            #[inline]
            #[must_use]
            /// This function is deprecated. Use [`Self::try_read_range`](Self::try_read_range) instead.
            pub fn get_range<R, S>(&self, range: R, buf: &mut S) -> Option<()>
            where
                S: Sink<Item = T> + ?Sized,
                R: RangeBounds<usize>,
            {
                self.buf.try_read_range(range, buf).then_some(())
            }

            #[inline]
            /// Gets the value at the n-th position from the latest value. n must be less than N - 1.
            ///
            /// Returns None if n is out of bounds.
            ///
            /// This function is lock-free, but it may loop if the value is overwritten while reading or if the buffer is empty.
            pub fn read(&self, n: usize) -> Option<T> {
                self.buf.read(n)
            }

            #[inline]
            /// Gets the latest value.
            ///
            /// This is a convenience method for [`Self::read(0)`](Self::read).
            pub fn read_latest(&self) -> T {
                // SAFETY: 0 is always less than N - 1, so this function won't return None.
                self.read(0).unwrap()
            }

            #[must_use]
            #[inline]
            /// Gets the values in the specified range. The range is specified by the n-th position from the latest value, and the range must be less than N - 1.
            ///
            /// Returns false if the range is invalid.
            ///
            /// This function is lock-free, but it may loop if the value is overwritten while reading or if the buffer is empty.
            ///
            /// Provides an atomic snapshot of the specified range. Unlike calling [`Self::read`](Self::read) multiple times, this ensures all returned values are consistent with the same buffer state, preventing temporal inconsistency (tearing) across different slots.
            ///
            /// Attempting to read a range equivalent to the entire buffer size may increase the frequency of returning None. This is because the reader is more likely to be preempted by the writer while reading, which increases the chance of the buffer being overwritten during the read operation.
            ///
            /// # Panics
            /// This function panics if the Sink implementation panics, for example, if the buffer is a slice or array and the range is out of bounds. See implementations of [Sink](crate::Sink) for more details.
            pub fn read_range<R, S>(&self, range: R, buf: &mut S) -> bool
            where
                S: Sink<Item = T> + ?Sized,
                R: RangeBounds<usize>,
            {
                self.buf.read_range(range, buf)
            }
        }
    };
}

implement_static_buffer!(U64Counter: u64);
implement_static_buffer!(U32Counter: u32);

/// A writer for the buffer. This struct is not thread-safe, so it must be used by only one thread.
pub struct Writer<'a, T: 'a, const N: usize, C: Countable = U64Counter> {
    buf: &'a StaticBuffer<T, N, C>,
    tail: C::Val,
    _marker: core::marker::PhantomData<core::cell::UnsafeCell<()>>,
}

macro_rules! implement_writer {
    ($counter:ty: $val:ty) => {
        impl<'a, T: NoUninit + 'a, const N: usize> Writer<'a, T, N, $counter> {
            #[inline]
            /// Writes a value to the buffer. This function must be called only one thread.
            ///
            /// If the buffer is full, the oldest value will be overwritten.
            ///
            /// This function is wait-free, so it will never block the thread.
            pub fn write(&mut self, value: T) {
                // SAFETY: only one thread can call this function, so no concurrent write is possible.
                unsafe {
                    self.tail = self.buf.buf.write(value, self.tail);
                }
            }

            #[inline]
            /// Gets the value at the n-th position from the latest value. n must be less than N.
            ///
            /// Returns None if the buffer is empty or if n is out of bounds.
            ///
            /// This function is wait-free, so it will never block the thread.
            ///
            /// This function's limitations are more relaxed than [`StaticBuffer::read`](StaticBuffer::read)'s are, because it doesn't need to worry about the value being overwritten while reading. It enables that the range is more wide and the read is more fast.
            pub fn read(&self, n: usize) -> Option<T> {
                self.buf.buf.read_by_writer(n, self.tail)
            }

            #[inline]
            /// Gets the latest value. Returns None if the buffer is empty.
            /// This is a convenience method for [`Self::read(0)`](Self::read).
            pub fn read_latest(&self) -> Option<T> {
                self.read(0)
            }

            #[inline]
            #[must_use]
            /// Gets the values in the specified range. The range is specified by the n-th position from the latest value, and the range must be less than N.
            ///
            /// Returns false if the buffer is empty or if the range is invalid.
            ///
            /// This function is wait-free, so it will never block the thread.
            ///
            /// This function's limitations are more relaxed than [`BufReader::read`](BufReader::read)'s are, because it doesn't need to worry about the value being overwritten while reading. It enables that the range is more wide and the read is more fast.
            ///
            pub fn read_range<S, R>(&self, range: R, buf: &mut S) -> bool
            where
                S: Sink<Item = T> + ?Sized,
                R: RangeBounds<usize>,
            {
                self.buf.buf.read_range_by_writer(self.tail, range, buf)
            }

            #[inline]
            /// Returns true if the buffer is empty.
            pub fn is_empty(&self) -> bool {
                self.buf.buf.is_empty()
            }
        }
    };
}

implement_writer!(U64Counter: u64);
implement_writer!(U32Counter: u32);

impl<'a, T: 'a, C: Countable, const N: usize> Drop for Writer<'a, T, N, C> {
    #[inline]
    fn drop(&mut self) {
        self.buf.writer.store(false, Ordering::Release);
    }
}
unsafe impl<'a, T: 'a + NoUninit + Send, const N: usize, C: Countable + Send> Send for Writer<'a, T, N, C> {}
