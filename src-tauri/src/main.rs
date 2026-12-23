#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Chrome starts this copy only to pass messages to the app that is already running.
    if ahiram_lib::browser::started_by_chrome() {
        return ahiram_lib::browser::run_host();
    }
    if ahiram_lib::assistant::started_by_assistant() {
        return ahiram_lib::assistant::run();
    }
    ahiram_lib::run();
}
