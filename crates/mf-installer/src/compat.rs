//! Compatibility checker. Declared package metadata can only add restrictions here.
use mf_core::Result;
use mf_db::Db;
use mf_studio::capabilities::{self, Support, MOD_INSTALL};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompatItem {
    /// "ok", "warn" or "block".
    pub level: &'static str,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compat {
    /// "compatible", "warnings" or "blocked".
    pub verdict: &'static str,
    pub items: Vec<CompatItem>,
}

fn it(level: &'static str, text: impl Into<String>) -> CompatItem {
    CompatItem { level, text: text.into() }
}

pub fn game_label(id: &str) -> &'static str {
    match id {
        "gta5-legacy" => "GTA V Legacy",
        "gta5-enhanced" => "GTA V Enhanced",
        "rdr2" => "Red Dead Redemption 2",
        "fivem" => "FiveM",
        _ => "this game",
    }
}

pub fn check(db: &Db, mod_id: &str, game_id: &str) -> Result<Compat> {
    let rec = db.get_mod(mod_id)?;
    let pkg = db.get_mod_package(mod_id)?;
    let mut items = Vec::new();

    match capabilities::support(game_id, MOD_INSTALL) {
        Support::Experimental => items.push(it("warn", format!("Installing into {} is enabled but experimental: it has only been tested on simulated installs.", game_label(game_id)))),
        _ => {
            let note = capabilities::capabilities(game_id).into_iter().find(|c| c.id == MOD_INSTALL).map(|c| c.note).unwrap_or("Not supported.");
            items.push(it("block", format!("Mod installation is not supported for {}. {}", game_label(game_id), note)));
        }
    }
    if rec.game_id != game_id {
        items.push(it("block", format!("This mod was imported for {}, not {}.", game_label(&rec.game_id), game_label(game_id))));
    }
    match &pkg {
        Some(p) if !p.editions.is_empty() => {
            if p.editions.iter().any(|e| e == game_id) {
                items.push(it("ok", format!("The package says it supports {} (declared by the author, not verified).", game_label(game_id))));
            } else {
                let list: Vec<_> = p.editions.iter().map(|e| game_label(e)).collect();
                items.push(it("block", format!("The package says it is for {} only. It will not be installed into {}.", list.join(", "), game_label(game_id))));
            }
        }
        _ => items.push(it("warn", "The package does not say which game edition it supports, so ModForge cannot check this.")),
    }
    if let Some(p) = &pkg {
        let high = p.warnings.iter().filter(|w| w.starts_with("high:")).count();
        if high > 0 {
            items.push(it("warn", format!("The package contains {high} program or script file(s). ModForge never runs them.")));
        }
    }
    let verdict = if items.iter().any(|i| i.level == "block") { "blocked" } else if items.iter().any(|i| i.level == "warn") { "warnings" } else { "compatible" };
    Ok(Compat { verdict, items })
}
