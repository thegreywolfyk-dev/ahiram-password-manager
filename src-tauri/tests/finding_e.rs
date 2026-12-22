//! E: the lock listener must register for suspend/resume and actually lock when
//! WM_POWERBROADCAST / PBT_APMSUSPEND is delivered to its message-only window.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[test]
fn finding_e_suspend_registration_and_power_message_lock_the_vault() {
    let locks = Arc::new(AtomicUsize::new(0));
    let locks_cb = locks.clone();
    strongbox_lib::session::start_lock_listener(move |_| {
        locks_cb.fetch_add(1, Ordering::SeqCst);
    });

    let start = Instant::now();
    while !strongbox_lib::session::suspend_resume_registered() {
        if start.elapsed() > Duration::from_secs(5) {
            panic!("suspend/resume notification was not registered");
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(strongbox_lib::session::suspend_resume_registered());

    assert!(
        strongbox_lib::session::post_suspend_message_for_tests(),
        "the listener window must accept a posted suspend message"
    );
    let start = Instant::now();
    while locks.load(Ordering::SeqCst) == 0 {
        if start.elapsed() > Duration::from_secs(5) {
            panic!("posted PBT_APMSUSPEND did not lock");
        }
        thread::sleep(Duration::from_millis(20));
    }

    assert!(strongbox_lib::session::post_session_lock_message_for_tests());
    let start = Instant::now();
    while locks.load(Ordering::SeqCst) < 2 {
        if start.elapsed() > Duration::from_secs(5) {
            panic!("posted WTS_SESSION_LOCK did not lock");
        }
        thread::sleep(Duration::from_millis(20));
    }

    strongbox_lib::session::stop_lock_listener();
    let start = Instant::now();
    while strongbox_lib::session::suspend_resume_registered() {
        if start.elapsed() > Duration::from_secs(5) {
            panic!("suspend/resume notification was not unregistered on shutdown");
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(!strongbox_lib::session::suspend_resume_registered());
}
