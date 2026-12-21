fn main() {
    println!("cargo:rerun-if-env-changed=LIBSQLITE3_FLAGS");
    tauri_build::build()
}
