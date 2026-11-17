# Remove chrono from the stable Dioxus server

Base: crates.io `dioxus-server` 0.7.10, checksum
`ad8d8cfcc78453d8f1eba4350126161844a0b10b4dc898bac7649b8615f92c48`.
Upstream: https://github.com/DioxusLabs/dioxus/tree/v0.7.10/packages/server

RUSTSEC-2026-0543 marks every chrono release as unmaintained. Stable Dioxus
0.7.10 still requires it; the available 0.8 releases are pre-release versions.
This local patch removes the dependency instead of suppressing the advisory or
changing the rest of the framework/CLI.

Only Cargo.toml and the four `src/isrg` time/cache modules differ from the
published crate. They use `std::time::SystemTime` and `Duration` for timestamps,
age, expiry and hexadecimal Unix-second file names. The application does not
consume chrono-specific APIs. `RenderFreshness::timestamp()` now returns
`SystemTime`; all in-repository consumers are built and tested against it.

Elapsed age is nonnegative, expired memory entries are evicted, and future
memory timestamps are rejected after a clock rollback. File timestamp decoding
uses checked arithmetic so out-of-range names cannot panic. Existing hexadecimal
Unix-second cache files remain readable. No business data or database schema is
changed by this patch.

`apps/platform/tests/dioxus_cache_time.rs` verifies expiration, legacy file
compatibility, invalid/future timestamp handling and response headers. The
complete source/manifest/license hashes are frozen in `source.sha256.json` and
checked by the repository security policy. MIT/Apache-2.0 licenses are preserved.
No RustSec advisory is ignored. Remove the patch when a stable upstream server
supports maintained time handling, after rerunning these tests.
