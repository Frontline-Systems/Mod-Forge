use super::*;
use serde_json::{json, Value};

fn base() -> Value { serde_json::from_str(BUILT_IN[0]).unwrap() }
fn parse(v: &Value) -> Result<Integration, String> { Integration::parse(&v.to_string()) }

#[test]
fn built_in_integrations_are_valid_and_in_priority_order() {
    let ids: Vec<String> = built_in().unwrap().into_iter().map(|i| i.id).collect();
    assert_eq!(ids, ["gta5-legacy", "gta5-enhanced", "rdr2"]);
}

#[test]
fn nothing_is_claimed_as_supported_without_a_verified_build() {
    for i in built_in().unwrap() {
        assert!(i.verified_builds.is_empty() && i.features.values().all(|f| f.level != Level::Supported), "{}", i.id);
        assert_eq!(i.level("saves.edit"), Level::Unavailable, "encrypted saves must stay uneditable");
        assert!(!i.multiplayer_excluded.is_empty());
    }
}

/// The contract and the detection code that runs today must recognise the same folders.
#[test]
fn detection_rules_agree_with_the_running_adapters() {
    let all = built_in().unwrap();
    for i in &all {
        let t = tempfile::tempdir().unwrap();
        for f in &i.detection.required_files { std::fs::write(t.path().join(f), b"").unwrap(); }
        for other in &all {
            let hit = mf_games::adapter_for(&other.id).unwrap().validate(t.path()).valid;
            assert_eq!(hit, other.id == i.id, "{} folder checked as {}", i.id, other.id);
        }
        for f in &i.detection.forbidden_files { std::fs::write(t.path().join(f), b"").unwrap(); }
        if !i.detection.forbidden_files.is_empty() { assert!(!mf_games::adapter_for(&i.id).unwrap().validate(t.path()).valid); }
    }
}

#[test]
fn save_locations_and_mod_support_agree_with_the_running_modules() {
    for i in built_in().unwrap() {
        let def = mf_saves::pc::GAMES.iter().find(|g| g.game_id == i.id).unwrap();
        assert_eq!(i.save_locations[0].path, def.profiles.join("/"));
        let may_write = mf_studio::capabilities::support(&i.id, mf_studio::capabilities::MOD_INSTALL) == mf_studio::capabilities::Support::Experimental;
        assert_eq!(i.level("mods") == Level::Experimental, may_write, "{}", i.id);
    }
}

#[test]
fn unsafe_paths_are_refused() {
    for p in ["../x", "a/../b", "/etc", "C:/x", "a\\b", "", "a//b", "mods./x", "a/*"] {
        let mut v = base();
        v["mods"]["writeRoots"] = json!([p]);
        assert!(parse(&v).is_err(), "{p}");
    }
}

#[test]
fn gaps_and_false_claims_are_refused() {
    let mut v = base(); v["features"].as_object_mut().unwrap().remove("mods"); assert!(parse(&v).unwrap_err().contains("'mods'"));
    let mut v = base(); v["features"]["mods"]["level"] = json!("supported"); assert!(parse(&v).unwrap_err().contains("verified game build"));
    let mut v = base(); v["verifiedBuilds"] = json!(["1.0.3351"]); v["features"]["mods"]["level"] = json!("supported"); assert!(parse(&v).is_ok());
    let mut v = base(); v["features"]["teleport"] = json!({"level":"experimental","note":"x"}); assert!(parse(&v).is_err());
    let mut v = base(); v["surprise"] = json!(1); assert!(parse(&v).is_err());
    let mut v = base(); v["schema"] = json!(2); assert!(parse(&v).is_err());
    let mut v = base(); v["id"] = json!("Bad Id"); assert!(parse(&v).is_err());
    let mut v = base(); v.as_object_mut().unwrap().remove("mods"); assert!(parse(&v).is_err());
    let mut v = base(); v["saveLocations"] = json!([]); assert!(parse(&v).is_err());
}
