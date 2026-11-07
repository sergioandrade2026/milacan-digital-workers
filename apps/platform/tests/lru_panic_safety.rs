use std::{
    borrow::Borrow,
    hash::{Hash, Hasher},
    num::NonZeroUsize,
    panic::{catch_unwind, AssertUnwindSafe},
    sync::atomic::{AtomicBool, Ordering},
};
static PANIC: AtomicBool = AtomicBool::new(false);
#[derive(Eq, PartialEq)]
struct Key(u32);
impl Hash for Key {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.0.hash(h)
    }
}
impl Borrow<u32> for Key {
    fn borrow(&self) -> &u32 {
        &self.0
    }
}
impl Drop for Key {
    fn drop(&mut self) {
        if self.0 == 1 && PANIC.swap(false, Ordering::SeqCst) {
            panic!("key destructor")
        }
    }
}
#[test]
fn cache_remains_valid_after_a_key_destructor_panics_in_pop() {
    let mut cache = lru::LruCache::new(NonZeroUsize::new(2).unwrap());
    cache.put(Key(1), 10);
    cache.put(Key(2), 20);
    PANIC.store(true, Ordering::SeqCst);
    assert!(catch_unwind(AssertUnwindSafe(|| cache.pop(&1u32))).is_err());
    assert_eq!(cache.len(), 1);
    assert_eq!(cache.get(&2u32), Some(&20));
    cache.put(Key(3), 30);
    cache.put(Key(4), 40);
    assert_eq!(cache.len(), 2);
    assert_eq!(cache.pop_lru().unwrap().1, 30);
}
