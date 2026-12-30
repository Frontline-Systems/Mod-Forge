//! Small platform commands for the 2.0 shell.
use mf_core::Error;
use mf_integration::Integration;

/// The game integration contracts shipped with this build.
#[tauri::command]
pub fn integrations_list() -> Result<Vec<Integration>, Error> {
    mf_integration::built_in().map_err(Error::Other)
}

/// Open one of ModForge's own web pages in the default browser. The interface sends a name, never an address.
#[tauri::command]
pub fn open_link(kind: String) -> Result<(), Error> {
    let url = match kind.as_str() {
        "repository" => "https://github.com/Frontline-Systems/Mod-Forge",
        "issues" => "https://github.com/Frontline-Systems/Mod-Forge/issues/new",
        "releases" => "https://github.com/Frontline-Systems/Mod-Forge/releases",
        _ => return Err(Error::Invalid("Unknown link".into())),
    };
    let (program, args): (&str, Vec<&str>) = if cfg!(windows) { ("rundll32", vec!["url.dll,FileProtocolHandler", url]) } else { ("xdg-open", vec![url]) };
    std::process::Command::new(program).args(args).spawn().map(|_| ()).map_err(|e| Error::Io { context: "Could not open your browser".into(), source: e })
}
