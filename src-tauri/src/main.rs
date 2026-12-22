#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Chrome starts this copy only to pass messages to the app that is already running.
    if strongbox_lib::browser::started_by_chrome() {
        return strongbox_lib::browser::run_host();
    }
    strongbox_lib::run();
}
