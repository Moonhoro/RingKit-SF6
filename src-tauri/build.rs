fn main() {
    println!("cargo:rerun-if-changed=../dist");
    for var in [
        "RINGKIT_NEXUS_SLUG",
        "RINGKIT_REPOSITORY",
        "RINGKIT_UPDATE_PUBLIC_KEY",
    ] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    tauri_build::build()
}
