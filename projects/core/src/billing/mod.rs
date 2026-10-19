pub fn demo_enabled() -> bool {
    std::env::var("NUMAMATSU_DEMO_BILLING").as_deref() == Ok("1")
}
