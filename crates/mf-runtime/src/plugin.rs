//! Script/plugin lifecycle: manifest validation, enable/disable, fault counting, safe mode, reload.
use mf_core::{Error, Result};
use serde::{Deserialize, Serialize};

pub const SDK_API_VERSION: u32 = 1;
pub const MAX_FAULTS: u32 = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: u32,
    #[serde(default)]
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State { Installed, Enabled, Faulted, Disabled }

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plugin { pub manifest: Manifest, pub state: State, pub faults: u32, pub loads: u32 }

pub fn validate(m: &Manifest) -> Result<()> {
    let ok_id = !m.id.is_empty() && m.id.len() <= 64 && m.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.');
    if !ok_id { return Err(Error::Invalid("Plugin id must be lowercase letters, digits, '-' or '.'.".into())); }
    if m.api_version != SDK_API_VERSION { return Err(Error::Invalid(format!("Plugin targets API v{}, runtime provides v{SDK_API_VERSION}.", m.api_version))); }
    const KNOWN: &[&str] = &["read.cash", "write.cash", "events", "menu"];
    if let Some(p) = m.permissions.iter().find(|p| !KNOWN.contains(&p.as_str())) { return Err(Error::Invalid(format!("Unknown permission '{p}'."))); }
    Ok(())
}

#[derive(Default)]
pub struct PluginHost { plugins: Vec<Plugin>, pub safe_mode: bool }

impl PluginHost {
    pub fn install(&mut self, m: Manifest) -> Result<()> {
        validate(&m)?;
        if self.plugins.iter().any(|p| p.manifest.id == m.id) { return Err(Error::Invalid("A plugin with that id is already installed.".into())); }
        self.plugins.push(Plugin { manifest: m, state: State::Installed, faults: 0, loads: 0 });
        Ok(())
    }
    pub fn list(&self) -> &[Plugin] { &self.plugins }
    fn get(&mut self, id: &str) -> Result<&mut Plugin> { self.plugins.iter_mut().find(|p| p.manifest.id == id).ok_or_else(|| Error::NotFound(format!("No plugin '{id}'."))) }
    pub fn enable(&mut self, id: &str) -> Result<()> {
        if self.safe_mode { return Err(Error::Blocked("Safe mode is on; plugins cannot be enabled.".into())); }
        let p = self.get(id)?;
        if p.state == State::Faulted { return Err(Error::Blocked("This plugin failed repeatedly. Reload it to try again.".into())); }
        p.state = State::Enabled; p.loads += 1; Ok(())
    }
    pub fn disable(&mut self, id: &str) -> Result<()> { self.get(id)?.state = State::Disabled; Ok(()) }
    /// Live reload: reset faults and load again, unless safe mode is on.
    pub fn reload(&mut self, id: &str) -> Result<()> {
        if self.safe_mode { return Err(Error::Blocked("Safe mode is on; plugins cannot be reloaded.".into())); }
        let p = self.get(id)?; p.faults = 0; p.state = State::Enabled; p.loads += 1; Ok(())
    }
    /// Record a failure. After MAX_FAULTS in a row the plugin is isolated and the rest keep running.
    pub fn report_fault(&mut self, id: &str) -> Result<State> {
        let p = self.get(id)?; p.faults += 1;
        if p.faults >= MAX_FAULTS { p.state = State::Faulted; }
        Ok(p.state)
    }
    pub fn set_safe_mode(&mut self, on: bool) {
        self.safe_mode = on;
        if on { for p in &mut self.plugins { if p.state == State::Enabled { p.state = State::Disabled; } } }
    }
    pub fn has_permission(&self, id: &str, perm: &str) -> bool {
        self.plugins.iter().any(|p| p.manifest.id == id && p.state == State::Enabled && p.manifest.permissions.iter().any(|x| x == perm))
    }
}
