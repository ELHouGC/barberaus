fn main() {
    // sqlx::migrate!() embeds migration files at compile time. Cargo does not
    // reliably rerun the proc macro when a new migration is added unless the
    // package build script tracks the migrations directory.
    println!("cargo:rerun-if-changed=migrations");

    // Track existing SQL files individually as well, so editing a migration
    // also invalidates the embedded migrator.
    if let Ok(entries) = std::fs::read_dir("migrations") {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|extension| extension == "sql") {
                println!("cargo:rerun-if-changed={}", path.display());
            }
        }
    }
}
