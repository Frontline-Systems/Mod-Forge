//! Which plugins the loader would load, and in what order. Pure: takes directory listings, returns a plan.
//! v1 loads only ModForge's own runtime (docs/LOADER_SCOPE.md §0); other `.asi` files are reported, never loaded.
use crate::safe::Mode;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision { Load, Skip(String) }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry { pub dir: String, pub file: String, pub decision: Decision }

/// Search order: game root, `scripts`, `plugins`. Non-recursive.
pub const FOLDERS: [&str; 3] = ["", "scripts", "plugins"];

/// `listing` is (folder, file name) for every `.asi` file found. Result order: ModForge runtime first, then the rest
/// by folder order and case-insensitive name.
pub fn plan(listing: &[(String, String)], mode: Mode, battleye_present: bool) -> Vec<Entry> {
    let mut v: Vec<(usize, String, String)> = listing
        .iter()
        .filter(|(_, f)| f.to_ascii_lowercase().ends_with(".asi"))
        .map(|(d, f)| (FOLDERS.iter().position(|x| x.eq_ignore_ascii_case(d)).unwrap_or(FOLDERS.len()), d.clone(), f.clone()))
        .collect();
    v.sort_by(|a, b| {
        let ra = !a.2.eq_ignore_ascii_case(crate::RUNTIME_ASI);
        let rb = !b.2.eq_ignore_ascii_case(crate::RUNTIME_ASI);
        ra.cmp(&rb).then(a.0.cmp(&b.0)).then(a.2.to_lowercase().cmp(&b.2.to_lowercase()))
    });
    let mut seen_runtime = false;
    v.into_iter().map(|(_, dir, file)| {
        let is_rt = file.eq_ignore_ascii_case(crate::RUNTIME_ASI);
        let decision = if battleye_present { Decision::Skip("BattlEye is present; the loader loads nothing".into()) }
        else if mode == Mode::PassThrough { Decision::Skip("pass-through mode".into()) }
        else if !is_rt { Decision::Skip("third-party plugins are not supported by this loader version".into()) }
        else if seen_runtime { Decision::Skip("duplicate runtime copy".into()) }
        else { seen_runtime = true; Decision::Load };
        Entry { dir, file, decision }
    }).collect()
}

/// Names of loaded modules (base names) that mean BattlEye is running. Detection only: used to stand down.
pub fn battleye_in(modules: &[String]) -> bool {
    modules.iter().any(|m| { let l = m.to_ascii_lowercase(); l.contains("battleye") || l == "beclient.dll" || l == "beclient_x64.dll" })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn l(v: &[(&str, &str)]) -> Vec<(String, String)> { v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() }
    #[test]
    fn runtime_first_and_only_runtime_loads() {
        let p = plan(&l(&[("scripts", "zeta.asi"), ("", "ModForge_Runtime.ASI"), ("plugins", "a.asi"), ("", "readme.txt")]), Mode::Normal, false);
        assert_eq!(p[0].file, "ModForge_Runtime.ASI");
        assert_eq!(p[0].decision, Decision::Load);
        assert_eq!(p.len(), 3);
        assert!(p[1..].iter().all(|e| matches!(e.decision, Decision::Skip(_))));
    }
    #[test]
    fn order_is_folder_then_case_insensitive_name() {
        let p = plan(&l(&[("plugins", "b.asi"), ("", "C.asi"), ("", "a.asi"), ("scripts", "A.asi")]), Mode::Normal, false);
        let names: Vec<_> = p.iter().map(|e| format!("{}/{}", e.dir, e.file)).collect();
        assert_eq!(names, ["/a.asi", "/C.asi", "scripts/A.asi", "plugins/b.asi"]);
    }
    #[test]
    fn passthrough_and_battleye_load_nothing() {
        let x = l(&[("", "modforge_runtime.asi")]);
        assert!(plan(&x, Mode::PassThrough, false).iter().all(|e| matches!(e.decision, Decision::Skip(_))));
        assert!(plan(&x, Mode::Normal, true).iter().all(|e| matches!(e.decision, Decision::Skip(_))));
        assert_eq!(plan(&x, Mode::ModForgeOnly, false)[0].decision, Decision::Load);
    }
    #[test]
    fn duplicate_runtime_loads_once() {
        let p = plan(&l(&[("", "modforge_runtime.asi"), ("scripts", "modforge_runtime.asi")]), Mode::Normal, false);
        assert_eq!(p.iter().filter(|e| e.decision == Decision::Load).count(), 1);
    }
    #[test]
    fn battleye_detection_by_name() {
        assert!(battleye_in(&["GTA5.exe".into(), "BEClient_x64.dll".into()]));
        assert!(!battleye_in(&["GTA5.exe".into(), "dinput8.dll".into()]));
    }
}
