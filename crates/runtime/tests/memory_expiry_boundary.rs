//! R-20261201-M4：生产调用使用完整 UTC 时间戳，有效期当天仍可使用。
use an_runtime::session_materials::memory_expired;

#[test]
fn rt_expiry_01_full_timestamp_keeps_expiry_day_valid() {
    for now in [
        "2026-12-01",
        "2026-12-01T00:00:00.000Z",
        "2026-12-01T12:00:00.000Z",
        "2026-12-01T23:59:59.999Z",
    ] {
        assert!(!memory_expired("2026-12-01", now), "{now}");
    }
    assert!(memory_expired("2026-12-01", "2026-12-02T00:00:00Z"));
    assert!(!memory_expired("2026-12-01", "2026-11-30T23:59:59Z"));
}

#[test]
fn rt_expiry_02_invalid_today_is_safe_and_conservative() {
    for now in ["", "2026", "长期有效", "2026/12/01", "----------"] {
        assert!(!memory_expired("2025-01-01", now), "{now}");
    }
    assert!(!memory_expired("长期有效", "2026-12-01T00:00:00Z"));
    assert!(!memory_expired("长期", "2026-12-01T00:00:00Z"));
}
