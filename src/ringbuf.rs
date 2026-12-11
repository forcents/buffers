#![allow(clippy::inline_always)]

use core::fmt;
use core::mem::{self, MaybeUninit};
use core::ptr;

/// A fixed-capacity, stack-allocated circular buffer (ring buffer).
///
/// Compatible with `no_std` environments.
///
/// # Examples
///
/// ```
/// use buffers::RingBuf;
///
/// let mut buf = RingBuf::<i32, 3>::new();
/// assert!(buf.is_empty());
///
/// buf.push(10).unwrap();
/// buf.push(20).unwrap();
/// assert_eq!(buf.len(), 2);
///
/// assert_eq!(buf.pop(), Some(10));
/// assert_eq!(buf.pop(), Some(20));
/// assert_eq!(buf.pop(), None);
/// ```
pub struct RingBuf<T, const N: usize> {
    data: [MaybeUninit<T>; N],
    head: usize,
    len: usize,
}

impl<T, const N: usize> RingBuf<T, N> {
    /// Creates a new, empty `RingBuf` with capacity `N`.
    ///
    /// # Examples
    ///
    /// ```
    /// use buffers::RingBuf;
    ///
    /// let buf: RingBuf<u8, 4> = RingBuf::new();
    /// assert_eq!(buf.capacity(), 4);
    /// assert!(buf.is_empty());
    /// ```
    #[must_use]
    pub const fn new() -> Self {
        Self {
            data: [const { MaybeUninit::uninit() }; N],
            head: 0,
            len: 0,
        }
    }

    /// Returns the number of elements currently in the buffer.
    ///
    /// # Examples
    ///
    /// ```
    /// use buffers::RingBuf;
    ///
    /// let mut buf = RingBuf::<i32, 4>::new();
    /// assert_eq!(buf.len(), 0);
    ///
    /// buf.push(10).unwrap();
    /// assert_eq!(buf.len(), 1);
    /// ```
    #[inline(always)]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` if the buffer contains no elements.
    ///
    /// # Examples
    ///
    /// ```
    /// use buffers::RingBuf;
    ///
    /// let mut buf = RingBuf::<i32, 2>::new();
    /// assert!(buf.is_empty());
    ///
    /// buf.push(1).unwrap();
    /// assert!(!buf.is_empty());
    /// ```
    #[inline(always)]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns `true` if the buffer has reached its maximum capacity `N`.
    ///
    /// # Examples
    ///
    /// ```
    /// use buffers::RingBuf;
    ///
    /// let mut buf = RingBuf::<i32, 2>::new();
    /// buf.push(1).unwrap();
    /// assert!(!buf.is_full());
    ///
    /// buf.push(2).unwrap();
    /// assert!(buf.is_full());
    /// ```
    #[inline(always)]
    pub const fn is_full(&self) -> bool {
        self.len >= N
    }

    /// Returns the total capacity of the buffer.
    ///
    /// # Examples
    ///
    /// ```
    /// use buffers::RingBuf;
    ///
    /// let buf = RingBuf::<i32, 8>::new();
    /// assert_eq!(buf.capacity(), 8);
    /// ```
    #[inline(always)]
    pub const fn capacity(&self) -> usize {
        N
    }

    /// Appends an element to the back of the buffer.
    ///
    /// # Errors
    ///
    /// Returns `Err(item)` if the buffer is already full (`self.len() == N`).
    ///
    /// # Examples
    ///
    /// ```
    /// use buffers::RingBuf;
    ///
    /// let mut buf = RingBuf::<&str, 2>::new();
    /// assert!(buf.push("first").is_ok());
    /// assert!(buf.push("second").is_ok());
    /// assert_eq!(buf.push("third"), Err("third"));
    /// ```
    #[inline(always)]
    pub fn push(&mut self, item: T) -> Result<(), T> {
        if self.is_full() {
            return Err(item);
        }
        let write_index = (self.head + self.len) % N;
        self.data[write_index].write(item);
        self.len += 1;
        Ok(())
    }

    /// Removes and returns the oldest element from the front of the buffer.
    ///
    /// Returns `None` if the buffer is empty.
    ///
    /// # Examples
    ///
    /// ```
    /// use buffers::RingBuf;
    ///
    /// let mut buf = RingBuf::<i32, 2>::new();
    /// buf.push(1).unwrap();
    /// buf.push(2).unwrap();
    ///
    /// assert_eq!(buf.pop(), Some(1));
    /// assert_eq!(buf.pop(), Some(2));
    /// assert_eq!(buf.pop(), None);
    /// ```
    #[inline(always)]
    pub fn pop(&mut self) -> Option<T> {
        if self.is_empty() {
            return None;
        }
        // SAFETY: `self.len > 0`, so the element at `self.head` is guaranteed to be initialized.
        let item = unsafe { self.data[self.head].assume_init_read() };
        self.head = (self.head + 1) % N;
        self.len -= 1;
        Some(item)
    }

    /// Returns a reference to the oldest element without removing it.
    ///
    /// # Examples
    ///
    /// ```
    /// use buffers::RingBuf;
    ///
    /// let mut buf = RingBuf::<i32, 2>::new();
    /// assert_eq!(buf.front(), None);
    ///
    /// buf.push(42).unwrap();
    /// assert_eq!(buf.front(), Some(&42));
    /// assert_eq!(buf.len(), 1);
    /// ```
    #[inline]
    pub fn front(&self) -> Option<&T> {
        if self.is_empty() {
            return None;
        }
        // SAFETY: `self.len > 0`, so `self.head` points to an initialized element.
        Some(unsafe { self.data[self.head].assume_init_ref() })
    }

    /// Clears the buffer, dropping all contained values.
    ///
    /// # Examples
    ///
    /// ```
    /// use buffers::RingBuf;
    ///
    /// let mut buf = RingBuf::<i32, 3>::new();
    /// buf.push(1).unwrap();
    /// buf.push(2).unwrap();
    ///
    /// buf.clear();
    /// assert!(buf.is_empty());
    /// assert_eq!(buf.pop(), None);
    /// ```
    #[inline]
    pub fn clear(&mut self) {
        while self.pop().is_some() {}
    }
}

impl<T, const N: usize> Default for RingBuf<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone, const N: usize> Clone for RingBuf<T, N> {
    fn clone(&self) -> Self {
        let mut new_buf = Self::new();
        for i in 0..self.len {
            let index = (self.head + i) % N;
            // SAFETY: Elements in range `0..self.len` from `head` are initialized.
            let item = unsafe { self.data[index].assume_init_ref() };
            let _ = new_buf.push(item.clone());
        }
        new_buf
    }
}

impl<T: fmt::Debug, const N: usize> fmt::Debug for RingBuf<T, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut list = f.debug_list();
        for i in 0..self.len {
            let index = (self.head + i) % N;
            // SAFETY: Elements in range `0..self.len` from `head` are initialized.
            let item = unsafe { self.data[index].assume_init_ref() };
            list.entry(item);
        }
        list.finish()
    }
}

impl<T, const N: usize> Drop for RingBuf<T, N> {
    fn drop(&mut self) {
        if mem::needs_drop::<T>() {
            for i in 0..self.len {
                let index = (self.head + i) % N;
                // SAFETY: All `self.len` elements starting from `self.head` are initialized.
                unsafe {
                    ptr::drop_in_place(self.data[index].as_mut_ptr());
                }
            }
        }
    }
}

#[cfg(test)]
mod ringbuf_tests {
    use super::*;

    #[test]
    fn smoke_and_wrapping() {
        let mut buf: RingBuf<i32, 3> = RingBuf::default();
        assert!(buf.is_empty());
        assert_eq!(buf.pop(), None);

        buf.push(1).unwrap();
        buf.push(2).unwrap();
        buf.push(3).unwrap();
        assert!(buf.is_full());
        assert_eq!(buf.push(4), Err(4));

        assert_eq!(buf.pop(), Some(1));
        buf.push(4).unwrap();
        assert!(buf.is_full());

        assert_eq!(buf.pop(), Some(2));
        assert_eq!(buf.pop(), Some(3));
        assert_eq!(buf.pop(), Some(4));
        assert!(buf.is_empty());
    }

    #[test]
    fn drop_counter() {
        use core::sync::atomic::{AtomicUsize, Ordering};

        static DROPS: AtomicUsize = AtomicUsize::new(0);

        #[derive(Debug)]
        struct Item;
        impl Drop for Item {
            fn drop(&mut self) {
                DROPS.fetch_add(1, Ordering::Relaxed);
            }
        }

        {
            let mut buf: RingBuf<Item, 4> = RingBuf::new();
            buf.push(Item).unwrap();
            buf.push(Item).unwrap();
            let _val = buf.pop().unwrap();
        }
        
        assert_eq!(DROPS.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn zst() {
        let mut buf: RingBuf<(), 2> = RingBuf::new();
        buf.push(()).unwrap();
        buf.push(()).unwrap();
        assert!(buf.is_full());
        assert_eq!(buf.pop(), Some(()));
        assert_eq!(buf.pop(), Some(()));
        assert!(buf.is_empty());
    }
}