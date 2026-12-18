//! A15: the loader's source must not mention anti-cheat bypass, module-hiding or memory-patching APIs.
//! (BattlEye *detection by module name* lives in plan.rs and is the one allowed use of the word.)
fn sources() -> Vec<(String, String)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    std::fs::read_dir(dir).unwrap().flatten().filter(|e| e.path().extension().map(|x| x == "rs").unwrap_or(false))
        .map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read_to_string(e.path()).unwrap())).collect()
}

#[test]
fn no_memory_patching_hiding_or_hooking_apis() {
    let banned = ["VirtualProtect", "VirtualAlloc", "WriteProcessMemory", "ReadProcessMemory", "CreateRemoteThread", "SetWindowsHookEx", "NtUnmapViewOfSection",
        "NtSetInformationThread", "NtQueryInformationProcess", "IsDebuggerPresent", "LdrUnloadDll", "InMemoryOrderModuleList", "MinHook", "retour", "detour", "SuspendThread", "SetThreadContext"];
    for (f, s) in sources() { for b in banned { assert!(!s.contains(b), "{f} mentions {b}"); } }
}

#[test]
fn battleye_is_only_named_where_it_is_detected_and_reported() {
    for (f, s) in sources() {
        if ["plan.rs", "report.rs", "win.rs", "lib.rs"].contains(&f.as_str()) { continue; }
        assert!(!s.to_ascii_lowercase().contains("battleye"), "{f} mentions BattlEye");
    }
}

#[test]
fn no_dllmain_and_no_other_exports() {
    let w = sources().into_iter().find(|(f, _)| f == "win.rs").unwrap().1;
    assert!(!w.contains("fn DllMain"), "loader lock safety: no DllMain");
    let exported: Vec<_> = w.lines().filter(|l| l.contains("pub unsafe extern \"system\" fn")).collect();
    assert_eq!(exported.len(), 6);
}
