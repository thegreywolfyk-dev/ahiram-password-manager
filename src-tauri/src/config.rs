/// Compile-time flag for the persistent test-version banner.
/// Leave this enabled until an independent Phase 5 security review passes.
pub const TEST_VERSION_BANNER: bool = true;

pub const TEST_VERSION_BANNER_TEXT: &str = "Test version: don't store real passwords";

pub const DEFAULT_WINDOW_WIDTH: f64 = 1100.0;
pub const DEFAULT_WINDOW_HEIGHT: f64 = 720.0;
pub const MIN_WINDOW_WIDTH: f64 = 900.0;
pub const MIN_WINDOW_HEIGHT: f64 = 600.0;

/// Keep the opening window inside a standard laptop work area.
pub fn fitted_window_size(width: f64, height: f64, work_width: f64, work_height: f64) -> (f64, f64) {
    let max_width = work_width.max(1.0);
    let max_height = work_height.max(1.0);
    (
        width.min(DEFAULT_WINDOW_WIDTH).min(max_width).max(1.0),
        height.min(DEFAULT_WINDOW_HEIGHT).min(max_height).max(1.0),
    )
}

pub fn fitted_min_window_size(work_width: f64, work_height: f64) -> (f64, f64) {
    (
        MIN_WINDOW_WIDTH.min(work_width.max(1.0)).max(1.0),
        MIN_WINDOW_HEIGHT.min(work_height.max(1.0)).max(1.0),
    )
}
