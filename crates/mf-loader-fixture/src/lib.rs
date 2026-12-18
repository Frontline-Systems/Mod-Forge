//! A fake ASI plugin. `InitializeASI` appends one line to the file named by `MF_FIXTURE_OUT` (so tests can count calls
//! and see the order plugins ran in). It does nothing else.
#[no_mangle]
pub extern "system" fn InitializeASI() {
    if let Some(p) = std::env::var_os("MF_FIXTURE_OUT") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            let exe = std::env::current_exe().ok().and_then(|e| e.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
            let _ = writeln!(f, "initialised in {exe}");
        }
    }
}
