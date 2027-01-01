//! Every test file in one program, so there is one thing to link instead of 26.
//! Tests that use the clipboard or change an environment variable have "clipboard" or "override"
//! in their name. They share something with the whole program, so they run one at a time.

mod browser_link;
mod attack_paths;
mod finding_13;
mod finding_14;
mod finding_15;
mod finding_16;
mod finding_17;
mod finding_18;
mod finding_19;
mod finding_20;
mod finding_21;
mod finding_22;
mod finding_d;
mod finding_e;
mod finding_f;
mod finding_g;
mod finding_recheck2_csv;
mod finding_recheck2_restore;
mod finding_recheck3_migrate;
mod hello;
mod recheck4_guards;
mod recheck4_lock;
mod recheck4_rekey;
mod review_findings;
mod security;
mod smaller_things;
mod windows_live;
mod stick;
mod window_fit;
