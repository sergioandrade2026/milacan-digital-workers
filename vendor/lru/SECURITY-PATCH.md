# RUSTSEC-2026-0253 backport

Base: crates.io `lru` 0.16.4, checksum `7f66e8d5d03f609abc3a39e6f08e4164ebf1447a732906d39eb9b99b7919ef39`.
Only `LruCache::pop` is replaced by its upstream 0.18.2 implementation:
https://raw.githubusercontent.com/jeromefroe/lru-rs/0.18.2/src/lib.rs

The node is detached **before** freeing it or dropping the key, so unwinding a
panicking key destructor cannot leave a dangling pointer in the list. This is
necessary while Dioxus 0.7.10 requires lru ^0.16.0. The version is intentionally
not relabelled as an unaffected release. No RustSec advisory is ignored.

`apps/platform/tests/lru_panic_safety.rs` catches the key destructor's panic and reuses/evicts the cache.
Remove this patch when the framework accepts an upstream fixed release.
MIT license is preserved in LICENSE. No new public APIs are introduced.
