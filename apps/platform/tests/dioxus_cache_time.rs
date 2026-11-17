#![cfg(feature = "server")]

use dioxus::server::{IncrementalRenderer, RenderFreshness};
use std::{
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

struct CacheDirectory(PathBuf);
impl CacheDirectory {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "milacan-time-cache-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir(&root).unwrap();
        Self(root)
    }
    fn legacy_file(&self, route: &str, timestamp: &str) -> PathBuf {
        let dir = self.0.join(route).join("index");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{timestamp}.html"));
        std::fs::write(&path, b"legacy HTML").unwrap();
        path
    }
}
impl Drop for CacheDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn expired_memory_entries_are_not_served_or_reloaded_from_disk() {
    let dir = CacheDirectory::new();
    let mut renderer = IncrementalRenderer::builder()
        .static_dir(&dir.0)
        .memory_cache_limit(4)
        .invalidate_after(Duration::ZERO)
        .build();
    renderer
        .cache("/item".into(), b"expired HTML".to_vec())
        .unwrap();
    assert!(renderer.get("/item").unwrap().is_none());
    assert!(renderer.get("/item").unwrap().is_none());
}

#[test]
fn legacy_hex_unix_files_keep_positive_age_and_expiration_headers() {
    let dir = CacheDirectory::new();
    let old = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        - 2;
    dir.legacy_file("legacy", &format!("{old:x}"));
    let mut renderer = IncrementalRenderer::builder()
        .static_dir(&dir.0)
        .memory_cache_limit(4)
        .invalidate_after(Duration::from_secs(60))
        .build();
    let hit = renderer.get("/legacy").unwrap().unwrap();
    assert_eq!(hit.response, b"legacy HTML");
    assert!((2..60).contains(&hit.freshness.age()));
    let mut headers = dioxus::server::http::HeaderMap::new();
    hit.freshness.write(&mut headers);
    assert_eq!(headers["age"], hit.freshness.age().to_string());
    assert_eq!(headers["cache-control"], "max-age=60");
}

#[test]
fn expired_future_and_out_of_range_file_timestamps_are_safe_misses() {
    let dir = CacheDirectory::new();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let expired = dir.legacy_file("expired", &format!("{:x}", now - 120));
    let future = dir.legacy_file("future", &format!("{:x}", now + 3600));
    dir.legacy_file("overflow", "ffffffffffffffff");
    let mut renderer = IncrementalRenderer::builder()
        .static_dir(&dir.0)
        .memory_cache_limit(4)
        .invalidate_after(Duration::from_secs(60))
        .build();
    for route in ["/expired", "/future", "/overflow"] {
        assert!(renderer.get(route).unwrap().is_none());
    }
    assert!(!expired.exists());
    assert!(!future.exists());
}

#[test]
fn freshness_uses_standard_time_and_nonexpiring_memory_cache_still_works() {
    let start = SystemTime::now();
    let fresh = RenderFreshness::now(None);
    let timestamp: SystemTime = fresh.timestamp();
    assert!(timestamp >= start && timestamp <= SystemTime::now());
    assert_eq!(fresh.age(), 0);
    assert_eq!(fresh.max_age(), None);
    let dir = CacheDirectory::new();
    let mut renderer = IncrementalRenderer::builder().static_dir(&dir.0).build();
    renderer
        .cache("/item".into(), b"fresh HTML".to_vec())
        .unwrap();
    assert_eq!(
        renderer.get("/item").unwrap().unwrap().response,
        b"fresh HTML"
    );
}
