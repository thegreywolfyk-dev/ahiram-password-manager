//! Behavioural checks that the opening window stays inside a small laptop screen.

use strongbox_lib::config::{fitted_min_window_size, fitted_window_size, DEFAULT_WINDOW_HEIGHT};

#[test]
fn opening_window_fits_a_small_laptop_work_area() {
    let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    let window = &conf["app"]["windows"][0];
    let configured_height = window["height"].as_f64().expect("window height");
    let configured_width = window["width"].as_f64().expect("window width");
    assert!(
        configured_height <= DEFAULT_WINDOW_HEIGHT,
        "configured height {configured_height} must stay within a 720px laptop screen"
    );

    let (width, height) = fitted_window_size(configured_width, configured_height, 1280.0, 680.0);
    assert!(width <= 1280.0, "fitted width {width} must stay inside the work area");
    assert!(height <= 680.0, "fitted height {height} must stay inside a 680px work area");

    let (width, height) = fitted_window_size(1400.0, 900.0, 1366.0, 728.0);
    assert!(width <= 1100.0);
    assert!(height <= 720.0);
    assert!(height <= 728.0);

    let (_min_width, min_height) = fitted_min_window_size(1024.0, 560.0);
    assert!(min_height <= 560.0, "minimum height must shrink to a short work area");
}
