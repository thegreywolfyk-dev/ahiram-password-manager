//! Finding 19: launching Strongbox while it is already running must restore,
//! show, and focus the existing window.
//! Made-up window state only.

use std::sync::atomic::{AtomicBool, Ordering};

use strongbox_lib::commands::{focus_existing_instance, FocusableWindow};

struct FakeWindow {
    minimized: AtomicBool,
    hidden: AtomicBool,
    focused: AtomicBool,
}

impl FocusableWindow for FakeWindow {
    fn unminimize_window(&self) {
        self.minimized.store(false, Ordering::SeqCst);
    }
    fn show_window(&self) {
        self.hidden.store(false, Ordering::SeqCst);
    }
    fn focus_window(&self) {
        self.focused.store(true, Ordering::SeqCst);
    }
}

#[test]
fn finding_19_second_instance_restores_shows_and_focuses_existing_window() {
    let window = FakeWindow {
        minimized: AtomicBool::new(true),
        hidden: AtomicBool::new(true),
        focused: AtomicBool::new(false),
    };

    focus_existing_instance(Some(&window));

    assert!(!window.minimized.load(Ordering::SeqCst), "existing window must be restored");
    assert!(!window.hidden.load(Ordering::SeqCst), "existing window must be shown");
    assert!(window.focused.load(Ordering::SeqCst), "existing window must be focused");
}
