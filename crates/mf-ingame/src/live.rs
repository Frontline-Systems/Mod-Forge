//! ModForge Live, in-game: a click-through overlay window drawn over the game window, no hooks and no access to game memory.
//!
//! How it shows: a separate layered, topmost, never-activated window is placed over the game's window; its pixels come from a software canvas with per-pixel alpha (only the menu's own shapes are visible). It works with the game
//! in *borderless windowed* mode; Windows does not draw other windows over true exclusive fullscreen, so there the menu cannot appear.
//! Input: keyboard and controller are polled (`GetAsyncKeyState`, XInput) only while the game or the menu is the foreground window.
//! Default input mode "poll" never takes focus, so the game keeps rendering. Mode "focus" (opt-in) takes keyboard focus while open so the game does not also receive the keys, which can pause or blank a borderless game.
//! Every menu entry that would act on the game is disabled; only menu preferences change.
//! UNTESTED in a real game until Joe runs it (docs/LIVE_INGAME.md, tests L1–L9).
use mf_live::input::{self, Tracker};
use mf_live::menu::Menu;
use mf_live::model::Prefs;
use mf_live::{raster, sync, view};
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn live_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("ModForge").join("live")
}
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }
fn secs() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

// ------------------------------------------------------------------ XInput (loaded at run time; no import dependency)
#[repr(C)] #[derive(Default, Clone, Copy)] struct XGamepad { buttons: u16, lt: u8, rt: u8, lx: i16, ly: i16, rx: i16, ry: i16 }
#[repr(C)] #[derive(Default, Clone, Copy)] struct XState { packet: u32, pad: XGamepad }
type XGetState = unsafe extern "system" fn(u32, *mut XState) -> u32;

struct Pads { f: Option<XGetState>, connected: [bool; 4], next_scan: Instant }
impl Pads {
    fn new() -> Pads {
        let f = ["xinput1_4.dll", "xinput1_3.dll", "xinput9_1_0.dll"].iter().find_map(|n| {
            let h = unsafe { LoadLibraryW(wide(n).as_ptr()) };
            if h.is_null() { return None; }
            unsafe { GetProcAddress(h, b"XInputGetState\0".as_ptr()) }.map(|p| unsafe { std::mem::transmute::<_, XGetState>(p) })
        });
        Pads { f, connected: [true; 4], next_scan: Instant::now() }
    }
    /// Button bits (input.rs layout) from every connected controller. Disconnected slots are re-checked every 2 s, because asking for them is slow.
    fn read(&mut self) -> (u32, bool) {
        let Some(f) = self.f else { return (0, false) };
        let rescan = Instant::now() >= self.next_scan;
        if rescan { self.next_scan = Instant::now() + Duration::from_secs(2); }
        let (mut bits, mut any) = (0u32, false);
        for i in 0..4 {
            if !self.connected[i] && !rescan { continue; }
            let mut st = XState::default();
            if unsafe { f(i as u32, &mut st) } != 0 { self.connected[i] = false; continue; }
            self.connected[i] = true; any = true;
            let g = st.pad;
            bits |= g.buttons as u32;
            if g.lt > 30 { bits |= input::LT_BIT; }
            if g.rt > 30 { bits |= input::RT_BIT; }
            if g.ly > 16000 { bits |= 0x1; } if g.ly < -16000 { bits |= 0x2; } if g.lx < -16000 { bits |= 0x4; } if g.lx > 16000 { bits |= 0x8; }
        }
        (bits, any)
    }
}

// ------------------------------------------------------------------ renderer
// Everything the menu draws is composited in software (mf_live::raster) into a premultiplied per-pixel-alpha canvas and handed to
// UpdateLayeredWindow with AC_SRC_ALPHA. Pixels outside the menu's own shapes have alpha 0, so the game shows through (no black box,
// no window region needed). GDI is used only to rasterise text into grey coverage masks (white text on black, read back as alpha).
struct Renderer { fonts: HashMap<(i32, bool), HGDIOBJ> }
impl Renderer {
    fn new() -> Renderer { Renderer { fonts: HashMap::new() } }
    fn font(&mut self, h: i32, bold: bool) -> HGDIOBJ {
        *self.fonts.entry((h, bold)).or_insert_with(|| unsafe {
            CreateFontW(-h, 0, 0, 0, if bold { 700 } else { 400 }, 0, 0, 0, DEFAULT_CHARSET as u32, OUT_DEFAULT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32, ANTIALIASED_QUALITY as u32, (DEFAULT_PITCH | FF_DONTCARE) as u32, wide("Segoe UI").as_ptr()) as HGDIOBJ
        })
    }
    /// Render the frame to a canvas (premultiplied RGBA) at `scale`.
    fn canvas(&mut self, f: &view::Frame, scale: f32) -> raster::Canvas {
        let mut tp = GdiText { r: self };
        raster::render(f, scale, &mut tp)
    }
    /// Copy a canvas into a new 32-bit top-down DIB (BGRA, premultiplied). Returns (memory DC, bitmap, old bitmap) for the caller to present and free.
    unsafe fn dib(&mut self, c: &raster::Canvas) -> Option<(HDC, HBITMAP, HGDIOBJ)> {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: c.w, biHeight: -c.h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB as u32, ..std::mem::zeroed() };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(screen, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        ReleaseDC(std::ptr::null_mut(), screen);
        if bmp.is_null() || bits.is_null() || dc.is_null() { if !bmp.is_null() { DeleteObject(bmp as HGDIOBJ); } if !dc.is_null() { DeleteDC(dc); } return None; }
        let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (c.w * c.h * 4) as usize);
        for (d, s) in dst.chunks_exact_mut(4).zip(c.px.chunks_exact(4)) { d[0] = s[2]; d[1] = s[1]; d[2] = s[0]; d[3] = s[3]; }
        let old = SelectObject(dc, bmp as HGDIOBJ);
        Some((dc, bmp, old))
    }
}

struct GdiText<'a> { r: &'a mut Renderer }
impl raster::TextProvider for GdiText<'_> {
    fn mask(&mut self, text: &str, size_px: i32, bold: bool, w: i32, h: i32, align: view::Align) -> Option<Vec<u8>> {
        unsafe {
            let screen = GetDC(std::ptr::null_mut());
            let dc = CreateCompatibleDC(screen);
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB as u32, ..std::mem::zeroed() };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(screen, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            ReleaseDC(std::ptr::null_mut(), screen);
            if bmp.is_null() || bits.is_null() || dc.is_null() { if !bmp.is_null() { DeleteObject(bmp as HGDIOBJ); } if !dc.is_null() { DeleteDC(dc); } return None; }
            let old = SelectObject(dc, bmp as HGDIOBJ);
            std::ptr::write_bytes(bits as *mut u8, 0, (w * h * 4) as usize);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0x00FF_FFFF);
            let of = SelectObject(dc, self.r.font(size_px, bold));
            let mut r = RECT { left: 0, top: 0, right: w, bottom: h };
            let flags = DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS | match align { view::Align::Left => DT_LEFT, view::Align::Center => DT_CENTER, view::Align::Right => DT_RIGHT };
            let t = wide(text);
            DrawTextW(dc, t.as_ptr(), (t.len() - 1) as i32, &mut r, flags);
            GdiFlush();
            let src = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
            let out: Vec<u8> = src.chunks_exact(4).map(|p| p[1]).collect();
            SelectObject(dc, of); SelectObject(dc, old); DeleteObject(bmp as HGDIOBJ); DeleteDC(dc);
            Some(out)
        }
    }
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { DefWindowProcW(h, m, w, l) }

struct GameSearch { pid: u32, ours: HWND, best: HWND, best_area: i64 }
unsafe extern "system" fn enum_cb(h: HWND, lp: LPARAM) -> BOOL {
    let g = &mut *(lp as *mut GameSearch);
    let mut pid = 0u32;
    GetWindowThreadProcessId(h, &mut pid);
    if pid != g.pid || h == g.ours || IsWindowVisible(h) == 0 || !GetWindow(h, GW_OWNER).is_null() { return 1; }
    let mut r = std::mem::zeroed::<RECT>();
    if GetClientRect(h, &mut r) == 0 { return 1; }
    let area = (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
    if area > g.best_area { g.best_area = area; g.best = h; }
    1
}
fn find_game_window(ours: HWND) -> HWND {
    let mut g = GameSearch { pid: unsafe { GetCurrentProcessId() }, ours, best: std::ptr::null_mut(), best_area: 0 };
    unsafe { EnumWindows(Some(enum_cb), &mut g as *mut _ as LPARAM); }
    g.best
}

/// Which overlay renderer and behaviour this build has. Reported to the app (so an old runtime is recognisable) and written to status.json.
pub const OVERLAY_BUILD: &str = "0.4.27: per-pixel-alpha canvas, never-activated window, poll input unless chosen, watchdog with automatic recovery";

#[derive(Default)]
struct Stats { renders: u64, total_us: u64, max_us: u64, overruns: u64, last_error: String }

/// Everything useful for working out why a game went dark, written into status.json and the log.
#[derive(Default)]
struct Health { recovery: Option<serde_json::Value>, display_mode: serde_json::Value, game: serde_json::Value, last_open: serde_json::Value }

fn write_status(open: bool, p: &Prefs, st: &Stats, game: bool, pad: bool, state: &str, h: &Health) {
    let avg = if st.renders > 0 { st.total_us as f64 / st.renders as f64 / 1000.0 } else { 0.0 };
    let j = serde_json::json!({
        "schema": 2, "pid": unsafe { GetCurrentProcessId() }, "runtimeVersion": crate::RUNTIME_VERSION, "overlayBuild": OVERLAY_BUILD,
        "overlay": state, "gameWindow": game, "open": open, "layout": p.layout.name(), "input": if p.input_focus { "focus" } else { "poll" }, "controller": pad,
        "renders": st.renders, "avgRenderMs": (avg * 100.0).round() / 100.0, "maxRenderMs": ((st.max_us as f64 / 1000.0) * 100.0).round() / 100.0, "loopOverruns": st.overruns,
        "error": st.last_error, "updatedAt": secs(),
        "recovery": h.recovery, "displayMode": h.display_mode, "gameWindowInfo": h.game, "lastOpen": h.last_open,
    });
    let _ = std::fs::write(live_dir().join("status.json"), serde_json::to_vec_pretty(&j).unwrap_or_default());
}

fn recovery_path() -> PathBuf { live_dir().join("overlay-disabled.json") }

/// GTA V's settings.xml (display mode). Looked for in the usual Documents locations; only ever read.
fn read_game_display() -> serde_json::Value {
    let mut roots: Vec<PathBuf> = vec![];
    if let Some(u) = std::env::var_os("USERPROFILE").map(PathBuf::from) { roots.push(u.join("Documents")); roots.push(u.join("OneDrive").join("Documents")); }
    for r in roots {
        let f = r.join("Rockstar Games").join("GTA V").join("settings.xml");
        if let Ok(t) = std::fs::read_to_string(&f) {
            return match mf_live::health::display_mode_from_settings(&t) {
                Some((m, raw)) => serde_json::json!({ "mode": m, "raw": raw, "advice": mf_live::health::display_advice(m), "pauseOnFocusLoss": mf_live::health::pause_on_focus_loss(&t), "file": f.display().to_string(), "mapping": "0 fullscreen, 1 windowed, 2 borderless (community documentation, not verified here)" }),
                None => serde_json::json!({ "mode": "unknown", "advice": mf_live::health::display_advice(mf_live::health::DisplayMode::Unknown), "file": f.display().to_string() }),
            };
        }
    }
    serde_json::json!({ "mode": "unknown", "advice": "settings.xml was not found in Documents\\Rockstar Games\\GTA V." })
}

/// Facts about the game window right now (styles, rectangle, monitor), for the log and status.json.
fn describe_game(game: HWND, ours: HWND) -> serde_json::Value {
    unsafe {
        if game.is_null() || IsWindow(game) == 0 { return serde_json::json!({ "found": false }); }
        let mut r: RECT = std::mem::zeroed(); GetWindowRect(game, &mut r);
        let mut c: RECT = std::mem::zeroed(); GetClientRect(game, &mut c);
        let style = GetWindowLongPtrW(game, GWL_STYLE) as u32; let ex = GetWindowLongPtrW(game, GWL_EXSTYLE) as u32;
        let mon = MonitorFromWindow(game, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed(); mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        let has_mon = !mon.is_null() && GetMonitorInfoW(mon, &mut mi) != 0;
        let covers = has_mon && r.left <= mi.rcMonitor.left && r.top <= mi.rcMonitor.top && r.right >= mi.rcMonitor.right && r.bottom >= mi.rcMonitor.bottom;
        let fg = GetForegroundWindow();
        let (ours_ex, ours_vis) = if ours.is_null() { (0, false) } else { (GetWindowLongPtrW(ours, GWL_EXSTYLE) as u32, IsWindowVisible(ours) != 0) };
        serde_json::json!({
            "found": true, "rect": [r.left, r.top, r.right, r.bottom], "client": [c.right - c.left, c.bottom - c.top],
            "style": format!("{style:#010x}"), "exStyle": format!("{ex:#010x}"), "hasCaption": style & WS_CAPTION == WS_CAPTION, "hasPopup": style & WS_POPUP != 0,
            "monitor": if has_mon { serde_json::json!([mi.rcMonitor.left, mi.rcMonitor.top, mi.rcMonitor.right, mi.rcMonitor.bottom]) } else { serde_json::Value::Null },
            "coversMonitor": covers, "minimised": IsIconic(game) != 0, "visible": IsWindowVisible(game) != 0, "hung": IsHungAppWindow(game) != 0,
            "foregroundIsGame": fg == game, "foregroundIsOverlay": fg == ours,
            "overlayExStyle": format!("{ours_ex:#010x}"), "overlayNoActivate": ours_ex & WS_EX_NOACTIVATE != 0, "overlayVisible": ours_vis,
        })
    }
}

/// Look at the game: window state plus a grid of screen pixels outside the menu (are they black?).
fn sample_game(game: HWND, menu_rect: Option<(i32, i32, i32, i32)>) -> mf_live::health::Sample {
    unsafe {
        let mut s = mf_live::health::Sample::default();
        if game.is_null() || IsWindow(game) == 0 { return s; }
        let mut r: RECT = std::mem::zeroed(); GetWindowRect(game, &mut r);
        s.game_rect = (r.left, r.top, r.right, r.bottom);
        s.game_visible = IsWindowVisible(game) != 0; s.game_minimised = IsIconic(game) != 0; s.game_hung = IsHungAppWindow(game) != 0;
        if s.game_minimised || !s.game_visible { return s; }
        let dc = GetDC(std::ptr::null_mut());
        if dc.is_null() { return s; }
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let (mut total, mut black) = (0u32, 0u32);
        for iy in 1..=4 { for ix in 1..=6 {
            let (x, y) = (r.left + w * ix / 7, r.top + h * iy / 5);
            if let Some((mx, my, mw, mh)) = menu_rect { if x >= mx - 4 && x < mx + mw + 4 && y >= my - 4 && y < my + mh + 4 { continue; } }
            let px = GetPixel(dc, x, y);
            if px == 0xFFFF_FFFF { continue; }
            total += 1; if px & 0x00FF_FFFF == 0 { black += 1; }
        } }
        ReleaseDC(std::ptr::null_mut(), dc);
        if total >= 8 { s.black_fraction = Some(black as f32 / total as f32); }
        s
    }
}

/// Start the overlay thread. Called once by the runtime; never blocks, never panics into the game.
pub fn start(log: fn(&str)) {
    let _ = std::thread::Builder::new().name("modforge-live".into()).spawn(move || {
        let r = std::panic::catch_unwind(|| run(log));
        if r.is_err() { log("live: the overlay thread stopped after an internal error; the game is unaffected"); }
    });
}

fn run(log: fn(&str)) {
    let dir = live_dir();
    let _ = std::fs::create_dir_all(&dir);
    let prefs_path = dir.join("prefs.json");
    let read_prefs = || std::fs::read_to_string(&prefs_path).ok();
    let mut file_mtime = std::fs::metadata(&prefs_path).and_then(|m| m.modified()).ok();
    let mut menu = Menu::new(read_prefs().map(|t| sync::read(&t).prefs).unwrap_or_default());
    let (class, title) = (wide("ModForgeLiveOverlay"), wide("ModForge Live"));
    let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
    let wc = WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, style: 0, lpfnWndProc: Some(wndproc), cbClsExtra: 0, cbWndExtra: 0, hInstance: hinst, hIcon: std::ptr::null_mut(), hCursor: std::ptr::null_mut(), hbrBackground: std::ptr::null_mut(), lpszMenuName: std::ptr::null(), lpszClassName: class.as_ptr(), hIconSm: std::ptr::null_mut() };
    if unsafe { RegisterClassExW(&wc) } == 0 { log(&format!("live: could not register the overlay window class ({})", std::io::Error::last_os_error())); return; }
    let hwnd = unsafe { CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE, class.as_ptr(), title.as_ptr(), WS_POPUP, 0, 0, 1, 1, std::ptr::null_mut(), std::ptr::null_mut(), hinst, std::ptr::null()) };
    if hwnd.is_null() { log(&format!("live: could not create the overlay window ({})", std::io::Error::last_os_error())); return; }
    log(&format!("live: overlay window created; open key {}, layout {}, input mode {}", menu.prefs.binds["open"].keyboard, menu.prefs.layout.name(), if menu.prefs.input_focus { "focus" } else { "poll" }));

    let mut pads = Pads::new();
    log(&format!("live: XInput {}", if pads.f.is_some() { "available" } else { "not available (keyboard only)" }));
    let mut tracker = Tracker::new();
    let mut renderer = Renderer::new();
    let mut st = Stats::default();
    let mut game = std::ptr::null_mut::<c_void>() as HWND;
    let (mut visible, mut last_frame, mut last_rect, mut last_status, mut last_prefs_check, mut last_game_search) = (false, None::<view::Frame>, (0, 0, 0, 0, 0u8), Instant::now() - Duration::from_secs(10), Instant::now(), Instant::now() - Duration::from_secs(10));
    let mut last_write = Instant::now();
    let t0 = Instant::now();
    let mut watched = input::watched(&menu.prefs);
    let mut watchdog = mf_live::health::Watchdog::new();
    let mut health = Health { display_mode: read_game_display(), ..Health::default() };
    let mut last_watch = Instant::now();
    let mut last_recovery_check = Instant::now();
    let mut shown_rect: Option<(i32, i32, i32, i32)> = None;
    health.recovery = std::fs::read_to_string(recovery_path()).ok().and_then(|t| serde_json::from_str(&t).ok());
    log(&format!("live: runtime {} overlay build: {OVERLAY_BUILD}", crate::RUNTIME_VERSION));
    log(&format!("live: game display mode: {}", health.display_mode));
    if let Some(r) = &health.recovery { log(&format!("live: the overlay is switched off because of an earlier problem: {r}. Re-enable it in ModForge Desktop (Settings > ModForge Live).")); }
    let mut pad_any = false;
    let mut state_name = "ok";

    loop {
        let tick = Instant::now();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            // messages for our own window
            unsafe { let mut m: MSG = std::mem::zeroed(); while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 { TranslateMessage(&m); DispatchMessageW(&m); } }
            let now_ms = t0.elapsed().as_millis() as u64;

            // preferences written by the Desktop
            if last_prefs_check.elapsed() > Duration::from_millis(700) {
                last_prefs_check = Instant::now();
                let m = std::fs::metadata(&prefs_path).and_then(|m| m.modified()).ok();
                if m != file_mtime {
                    file_mtime = m;
                    if let Some(p) = read_prefs().and_then(|t| sync::game_should_apply(&t)) { menu.set_prefs(p); watched = input::watched(&menu.prefs); log("live: preferences updated from ModForge Desktop"); }
                }
            }
            // the Desktop re-enables the overlay after a recovery by deleting the flag file
            if health.recovery.is_some() && last_recovery_check.elapsed() > Duration::from_secs(1) {
                last_recovery_check = Instant::now();
                if !recovery_path().exists() { health.recovery = None; watchdog.on_close(); st.last_error.clear(); log("live: the overlay was re-enabled from ModForge Desktop"); }
            }
            if !menu.prefs.ingame_enabled || health.recovery.is_some() {
                if visible { unsafe { ShowWindow(hwnd, SW_HIDE); } visible = false; menu.open = false; }
                state_name = if health.recovery.is_some() { "recovered-off" } else { "disabled" };
                if last_status.elapsed() > Duration::from_secs(2) { last_status = Instant::now(); write_status(false, &menu.prefs, &st, !game.is_null(), pad_any, state_name, &health); }
                std::thread::sleep(Duration::from_millis(250)); return;
            }
            state_name = "ok";

            if game.is_null() || unsafe { IsWindow(game) } == 0 { if last_game_search.elapsed() > Duration::from_secs(2) { last_game_search = Instant::now(); game = find_game_window(hwnd); if !game.is_null() { log("live: game window found"); } } }
            let fg = unsafe { GetForegroundWindow() };
            let active = !game.is_null() && (fg == game || fg == hwnd);

            if active {
                let mut down: HashSet<String> = HashSet::new();
                for (name, vk) in &watched.0 { if unsafe { GetAsyncKeyState(*vk as i32) } as u16 & 0x8000 != 0 { down.insert(name.clone()); } }
                let (bits, any) = pads.read(); pad_any = any;
                for n in input::pad_names_down(bits) { down.insert(n.to_string()); }
                let was_open = menu.open;
                for ev in tracker.update(now_ms, &down, &menu.prefs, menu.open) { menu.handle(ev, now_ms); }
                if menu.open != was_open {
                    if menu.open { log(&format!("live: menu opened (layout {}, input {})", menu.prefs.layout.name(), if menu.prefs.input_focus { "focus" } else { "poll" })); health.last_open = serde_json::Value::Null; health.game = describe_game(game, hwnd); log(&format!("live: game window before showing the menu: {}", health.game)); watchdog.on_open(now_ms, sample_game(game, None)); last_watch = Instant::now(); if menu.prefs.input_focus { unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE); SetForegroundWindow(hwnd); } } }
                    else { watchdog.on_close(); log(&format!("live: menu closed ({} renders, avg {:.2} ms, max {:.2} ms)", st.renders, if st.renders > 0 { st.total_us as f64 / st.renders as f64 / 1000.0 } else { 0.0 }, st.max_us as f64 / 1000.0)); if menu.prefs.input_focus && fg == hwnd { unsafe { SetForegroundWindow(game); } } }
                }
            } else { tracker.reset(); if menu.open && !fg.is_null() && fg != hwnd { menu.open = false; log("live: menu closed because the game lost focus"); } }

            let mut trip: Option<mf_live::health::Trip> = None;
            if menu.open && active {
                let mut cr = unsafe { std::mem::zeroed::<RECT>() };
                let mut org = POINT { x: 0, y: 0 };
                unsafe { GetClientRect(game, &mut cr); ClientToScreen(game, &mut org); }
                let (cw, ch) = (cr.right - cr.left, cr.bottom - cr.top);
                if cw < 200 || ch < 150 { return; }
                let notice = menu.notice_now(now_ms).map(String::from);
                let frame = view::build(&menu.prefs, &menu.nav, notice.as_deref());
                let scale = ((ch as f32 / 1080.0).clamp(0.6, 2.0) * menu.prefs.size as f32 / 100.0).min(cw as f32 / frame.w as f32).min(ch as f32 / frame.h as f32);
                let (w, h) = ((frame.w as f32 * scale).round().max(1.0) as i32, (frame.h as f32 * scale).round().max(1.0) as i32);
                let margin = (16.0 * scale) as i32;
                let (dx, dy) = ((menu.prefs.offset_x as f32 * scale) as i32, (menu.prefs.offset_y as f32 * scale) as i32);
                let x = org.x + (match menu.prefs.pos_x.as_str() { "left" => margin, "right" => cw - w - margin, _ => (cw - w) / 2 } + dx).clamp(0, (cw - w).max(0));
                let y = org.y + (match menu.prefs.pos_y.as_str() { "top" => margin, "bottom" => ch - h - margin, _ => (ch - h) / 2 } + dy).clamp(0, (ch - h).max(0));
                let rect_key = (x, y, w, h, menu.prefs.transparency);
                if last_frame.as_ref() != Some(&frame) || last_rect != rect_key || !visible {
                    let t = Instant::now();
                    let canvas = renderer.canvas(&frame, scale);
                    let mut draw_trip: Option<mf_live::health::Trip> = None;
                    unsafe {
                        if let Some((dc, bmp, old)) = renderer.dib(&canvas) {
                            let screen = GetDC(std::ptr::null_mut());
                            let (pt, sz, src) = (POINT { x, y }, SIZE { cx: canvas.w, cy: canvas.h }, POINT { x: 0, y: 0 });
                            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
                            let ok = UpdateLayeredWindow(hwnd, screen, &pt, &sz, dc, &src, 0, &blend, ULW_ALPHA);
                            ReleaseDC(std::ptr::null_mut(), screen);
                            SelectObject(dc, old); DeleteObject(bmp as HGDIOBJ); DeleteDC(dc);
                            if ok == 0 { st.last_error = format!("UpdateLayeredWindow failed: {}", std::io::Error::last_os_error()); }
                            draw_trip = watchdog.on_draw(ok != 0);
                            // never activates: the game keeps focus and keeps rendering
                            SetWindowPos(hwnd, HWND_TOPMOST, x, y, canvas.w, canvas.h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                        } else { st.last_error = "could not create the drawing surface".into(); }
                    }
                    let us = t.elapsed().as_micros() as u64;
                    st.renders += 1; st.total_us += us; st.max_us = st.max_us.max(us);
                    last_frame = Some(frame); last_rect = rect_key; visible = true; shown_rect = Some((x, y, w, h));
                    if !health.last_open.is_object() || health.last_open["afterShowing"].is_null() { health.game = describe_game(game, hwnd); health.last_open = serde_json::json!({ "afterShowing": health.game.clone(), "firstRenderMs": us as f64 / 1000.0 }); log(&format!("live: game window after showing the menu: {}", health.game)); }
                    if let Some(t) = draw_trip { trip = Some(t); }
                }
                // watch the game while the menu is open
                if watchdog.is_watching() && last_watch.elapsed() > Duration::from_millis(250) {
                    last_watch = Instant::now();
                    if let Some(t) = watchdog.observe(now_ms, &sample_game(game, shown_rect)) { trip = Some(t); }
                }
            } else if visible { unsafe { ShowWindow(hwnd, SW_HIDE); } visible = false; last_frame = None; last_rect = (0, 0, 0, 0, 0); }

            // something looks wrong: stop drawing, give the game back, remember why, and stay off until the person re-enables it
            if let Some(t) = trip.take() {
                log(&format!("live: RECOVERY: {} ({})", t.code(), t.explain()));
                unsafe { ShowWindow(hwnd, SW_HIDE); if matches!(t, mf_live::health::Trip::GameMinimised) && !game.is_null() { ShowWindow(game, SW_RESTORE); } }
                menu.open = false; visible = false; last_frame = None; last_rect = (0, 0, 0, 0, 0); watchdog.on_close();
                let rec = serde_json::json!({ "reason": t.code(), "detail": t.explain(), "trip": t, "at": secs(), "runtimeVersion": crate::RUNTIME_VERSION, "overlayBuild": OVERLAY_BUILD, "input": if menu.prefs.input_focus { "focus" } else { "poll" }, "gameWindow": describe_game(game, hwnd), "displayMode": health.display_mode.clone() });
                let _ = std::fs::write(recovery_path(), serde_json::to_vec_pretty(&rec).unwrap_or_default());
                health.recovery = Some(rec);
                write_status(false, &menu.prefs, &st, !game.is_null(), pad_any, "recovered-off", &health);
                return;
            }

            // preferences changed in the game go back to the Desktop's file (at most every 2 s)
            if menu.prefs_dirty && last_write.elapsed() > Duration::from_secs(2) {
                menu.prefs_dirty = false; last_write = Instant::now();
                let _ = std::fs::write(&prefs_path, sync::write(&menu.prefs, sync::Writer::Game, secs()));
                file_mtime = std::fs::metadata(&prefs_path).and_then(|m| m.modified()).ok();
            }
            if last_status.elapsed() > Duration::from_secs(2) { last_status = Instant::now(); write_status(menu.open, &menu.prefs, &st, !game.is_null(), pad_any, state_name, &health); }
        }));
        match r {
            Ok(()) => { watchdog.on_internal_error(true); }
            Err(_) => {
                st.last_error = "internal error in the overlay loop".into();
                if let Some(t) = watchdog.on_internal_error(false) {
                    log(&format!("live: RECOVERY: {} ({}); the game is unaffected", t.code(), t.explain()));
                    unsafe { ShowWindow(hwnd, SW_HIDE); }
                    let rec = serde_json::json!({ "reason": t.code(), "detail": t.explain(), "trip": t, "at": secs(), "runtimeVersion": crate::RUNTIME_VERSION, "overlayBuild": OVERLAY_BUILD });
                    let _ = std::fs::write(recovery_path(), serde_json::to_vec_pretty(&rec).unwrap_or_default());
                    health.recovery = Some(rec);
                    write_status(false, &menu.prefs, &st, !game.is_null(), pad_any, "failed", &health);
                    return;
                }
            }
        }
        let frame_budget = if menu.open { Duration::from_millis(16) } else { Duration::from_millis(33) };
        let used = tick.elapsed();
        if used > frame_budget * 3 && menu.open { st.overruns += 1; }
        if used < frame_budget { std::thread::sleep(frame_budget - used); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mf_live::{model::*, nav};

    /// Real GDI text masks on the Windows runner: every layout renders, corners stay transparent (no black box), shapes and text land where the draw list says, and a frame is cheap.
    #[test]
    fn canvas_renders_all_layouts_with_transparent_surroundings() {
        let mut r = Renderer::new();
        for layout in [Layout::A, Layout::B, Layout::C] {
            let p = Prefs { layout, ..Prefs::default() };
            let n = nav::initial(layout, "vehicles", &p);
            let f = view::build(&p, &n, None);
            let t = Instant::now();
            let c = r.canvas(&f, 1.0);
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            assert_eq!((c.w, c.h), (f.w, f.h));
            assert_eq!(c.alpha_at(0, 0), 0, "{layout:?}: corner must be transparent, not black");
            assert_eq!(c.alpha_at(c.w - 1, c.h - 1), 0, "{layout:?}: corner must be transparent");
            let acc = view::Rgb::parse(&p.accent_hex());
            let sel = f.cmds.iter().find_map(|c| match c { view::Cmd::Rect { x, y, w, h, fill, alpha: 255, .. } if *fill == acc && *w >= 150 && *h >= 32 => Some((*x, *y, *w, *h)), _ => None }).expect("selected row");
            let i = (((sel.1 + 2) * c.w + sel.0 + sel.2 / 2) * 4) as usize;
            assert_eq!(&c.px[i..i + 4], &[acc.0, acc.1, acc.2, 255], "{layout:?}: selected row is opaque accent");
            // text drew something: coverage from the GDI mask changed some pixel along the first text line of that row
            let ty = sel.1 + sel.3 / 2;
            let drew = (sel.0 + 40..sel.0 + 200).any(|x| { let j = ((ty * c.w + x) * 4) as usize; c.px[j..j + 3] != [acc.0, acc.1, acc.2] });
            assert!(drew, "{layout:?}: text pixels");
            assert!(ms < 150.0, "{layout:?} took {ms:.1} ms");
            // the DIB copy is valid and premultiplied
            let (dc, bmp, old) = unsafe { r.dib(&c) }.expect("dib");
            unsafe { SelectObject(dc, old); DeleteObject(bmp as HGDIOBJ); DeleteDC(dc); }
            eprintln!("{layout:?}: rendered {}x{} in {ms:.2} ms", c.w, c.h);
        }
    }

    /// The overlay window can be created and shown on a runner with per-pixel alpha; used to catch API misuse, not to prove it looks right in a game.
    #[test]
    fn overlay_window_creates_and_updates() {
        unsafe {
            let class = wide("ModForgeLiveTest");
            let hinst = GetModuleHandleW(std::ptr::null());
            let wc = WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, style: 0, lpfnWndProc: Some(wndproc), cbClsExtra: 0, cbWndExtra: 0, hInstance: hinst, hIcon: std::ptr::null_mut(), hCursor: std::ptr::null_mut(), hbrBackground: std::ptr::null_mut(), lpszMenuName: std::ptr::null(), lpszClassName: class.as_ptr(), hIconSm: std::ptr::null_mut() };
            assert!(RegisterClassExW(&wc) != 0);
            let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE, class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, 1, 1, std::ptr::null_mut(), std::ptr::null_mut(), hinst, std::ptr::null());
            assert!(!hwnd.is_null(), "CreateWindowExW");
            let p = Prefs::default();
            let f = view::build(&p, &nav::initial(p.layout, "vehicles", &p), None);
            let mut r = Renderer::new();
            let c = r.canvas(&f, 1.0);
            let (dc, bmp, old) = r.dib(&c).unwrap();
            let screen = GetDC(std::ptr::null_mut());
            let (pt, sz, src) = (POINT { x: 10, y: 10 }, SIZE { cx: c.w, cy: c.h }, POINT { x: 0, y: 0 });
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let ok = UpdateLayeredWindow(hwnd, screen, &pt, &sz, dc, &src, 0, &blend, ULW_ALPHA);
            let err = std::io::Error::last_os_error();
            ReleaseDC(std::ptr::null_mut(), screen);
            SelectObject(dc, old); DeleteObject(bmp as HGDIOBJ); DeleteDC(dc);
            DestroyWindow(hwnd);
            assert!(ok != 0, "UpdateLayeredWindow: {err}");
        }
    }
}
