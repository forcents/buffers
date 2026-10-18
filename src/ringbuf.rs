use core::mem::MaybeUninit;
use core::ptr;

pub struct RingBuf<T, const N: usize> {
    data: [MaybeUninit<T>; N],
    head: usize,
    len: usize,
}

impl<T, const N: usize> RingBuf<T, N> {
    pub const fn new() -> Self {
        Self {
            data: [const { MaybeUninit::uninit() }; N],
            head: 0,
            len: 0,
        }
    }

    #[inline(always)]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline(always)]
    pub fn is_full(&self) -> bool {
        self.len >= N
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline(always)]
    pub fn capacity(&self) -> usize {
        N
    }

    #[inline(always)]
    pub fn push(&mut self, item: T) -> Result<(), T> {
        if self.is_full() {
            return Err(item);
        }

        let write_index = (self.head + self.len) % N;
        
        unsafe {
            self.data.as_mut_ptr().add(write_index).write(MaybeUninit::new(item));
        }
        
        self.len += 1;
        Ok(())
    }

    #[inline(always)]
    pub fn pop(&mut self) -> Option<T> {
        if self.is_empty() {
            return None;
        }

        let item = unsafe {
            self.data.as_ptr().add(self.head).read().assume_init()
        };

        self.head = (self.head + 1) % N;
        self.len -= 1;
        
        Some(item)
    }
}

impl<T, const N: usize> Drop for RingBuf<T, N> {
    fn drop(&mut self) {
        for i in 0..self.len {
            let index = (self.head + i) % N;
            unsafe {
                ptr::drop_in_place(self.data.as_mut_ptr().add(index) as *mut T);
            }
        }
    }
}

#[cfg(test)]
mod ringbuf_tests {
    use super::*;

    #[test]
    fn smoke_and_wrapping() {
        let mut buf: RingBuf<i32, 3> = RingBuf::new();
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