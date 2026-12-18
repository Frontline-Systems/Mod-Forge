//! ModForge Live, in-game: a click-through overlay window drawn over the game window, no hooks and no access to game memory.
//!
//! How it shows: a separate layered, topmost window is placed over the game's window and painted with GDI. It works with the game
//! in *borderless windowed* mode; Windows does not draw other windows over true exclusive fullscreen, so there the menu cannot appear.
//! Input: keyboard and controller are polled (`GetAsyncKeyState`, XInput) only while the game or the menu is the foreground window.
//! With input mode "focus" the menu takes keyboard focus while open so the game does not also receive the keys.
//! Every menu entry that would act on the game is disabled; only menu preferences change.
//! UNTESTED in a real game until Joe runs it (docs/LIVE_INGAME.md, tests L1–L9).
use mf_live::input::{self, Tracker};
use mf_live::menu::Menu;
use mf_live::model::Prefs;
use mf_live::{sync, view};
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

// ------------------------------------------------------------------ GDI renderer
struct Renderer { fonts: HashMap<(i32, bool), HGDIOBJ> }
impl Renderer {
    fn new() -> Renderer { Renderer { fonts: HashMap::new() } }
    fn font(&mut self, h: i32, bold: bool) -> HGDIOBJ {
        *self.fonts.entry((h, bold)).or_insert_with(|| unsafe {
            CreateFontW(-h, 0, 0, 0, if bold { 700 } else { 400 }, 0, 0, 0, DEFAULT_CHARSET as u32, OUT_DEFAULT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32, ANTIALIASED_QUALITY as u32, (DEFAULT_PITCH | FF_DONTCARE) as u32, wide("Segoe UI").as_ptr()) as HGDIOBJ
        })
    }
    /// Paint the frame into a new 32-bit DIB of (w, h) pixels scaled by `s`. Returns (memory DC, bitmap, old bitmap) for the caller to present and free.
    unsafe fn paint(&mut self, f: &view::Frame, s: f32, w: i32, h: i32) -> Option<(HDC, HBITMAP, HGDIOBJ)> {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB as u32, ..std::mem::zeroed() };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(screen, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        ReleaseDC(std::ptr::null_mut(), screen);
        if bmp.is_null() || dc.is_null() { if !bmp.is_null() { DeleteObject(bmp as HGDIOBJ); } if !dc.is_null() { DeleteDC(dc); } return None; }
        let old = SelectObject(dc, bmp as HGDIOBJ);
        let col = |c: view::Rgb| (c.0 as u32) | ((c.1 as u32) << 8) | ((c.2 as u32) << 16);
        let sc = |v: i32| (v as f32 * s).round() as i32;
        let full = RECT { left: 0, top: 0, right: w, bottom: h };
        let b = CreateSolidBrush(col(f.bg)); FillRect(dc, &full, b); DeleteObject(b as HGDIOBJ);
        SetBkMode(dc, TRANSPARENT as i32);
        let nullpen = GetStockObject(NULL_PEN);
        SelectObject(dc, nullpen);
        for c in &f.cmds {
            match c {
                view::Cmd::Rect { x, y, w: rw, h: rh, radius, fill } => {
                    let br = CreateSolidBrush(col(*fill));
                    let ob = SelectObject(dc, br as HGDIOBJ);
                    RoundRect(dc, sc(*x), sc(*y), sc(*x + *rw) + 1, sc(*y + *rh) + 1, sc(*radius * 2), sc(*radius * 2));
                    SelectObject(dc, ob); DeleteObject(br as HGDIOBJ);
                }
                view::Cmd::Text { x, y, w: tw, h: th, size, bold, color, align, text } => {
                    let font = self.font(((*size as f32) * s).round().max(8.0) as i32, *bold);
                    let of = SelectObject(dc, font);
                    SetTextColor(dc, col(*color));
                    let mut r = RECT { left: sc(*x), top: sc(*y), right: sc(*x + *tw), bottom: sc(*y + *th) };
                    let flags = DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS | match align { view::Align::Left => DT_LEFT, view::Align::Center => DT_CENTER, view::Align::Right => DT_RIGHT };
                    let t = wide(text);
                    DrawTextW(dc, t.as_ptr(), (t.len() - 1) as i32, &mut r, flags);
                    SelectObject(dc, of);
                }
            }
        }
        Some((dc, bmp, old))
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

#[derive(Default)]
struct Stats { renders: u64, total_us: u64, max_us: u64, overruns: u64, last_error: String }

fn write_status(open: bool, p: &Prefs, st: &Stats, game: bool, pad: bool, state: &str) {
    let avg = if st.renders > 0 { st.total_us as f64 / st.renders as f64 / 1000.0 } else { 0.0 };
    let j = format!("{{\"schema\":1,\"pid\":{},\"overlay\":\"{}\",\"gameWindow\":{},\"open\":{},\"layout\":\"{}\",\"input\":\"{}\",\"controller\":{},\"renders\":{},\"avgRenderMs\":{:.2},\"maxRenderMs\":{:.2},\"loopOverruns\":{},\"error\":\"{}\",\"updatedAt\":{}}}\n",
        unsafe { GetCurrentProcessId() }, state, game, open, p.layout.name(), if p.input_focus { "focus" } else { "poll" }, pad, st.renders, avg, st.max_us as f64 / 1000.0, st.overruns, st.last_error.replace('\\', "\\\\").replace('"', "'"), secs());
    let _ = std::fs::write(live_dir().join("status.json"), j);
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
    let hwnd = unsafe { CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT, class.as_ptr(), title.as_ptr(), WS_POPUP, 0, 0, 1, 1, std::ptr::null_mut(), std::ptr::null_mut(), hinst, std::ptr::null()) };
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
    let mut panics = 0u32;
    let t0 = Instant::now();
    let mut watched = input::watched(&menu.prefs);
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
            if !menu.prefs.ingame_enabled {
                if visible { unsafe { ShowWindow(hwnd, SW_HIDE); } visible = false; menu.open = false; }
                state_name = "disabled"; std::thread::sleep(Duration::from_millis(250)); return;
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
                    if menu.open { log(&format!("live: menu opened (layout {})", menu.prefs.layout.name())); if menu.prefs.input_focus { unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE); SetForegroundWindow(hwnd); } } }
                    else { log(&format!("live: menu closed ({} renders, avg {:.2} ms, max {:.2} ms)", st.renders, if st.renders > 0 { st.total_us as f64 / st.renders as f64 / 1000.0 } else { 0.0 }, st.max_us as f64 / 1000.0)); if menu.prefs.input_focus && fg == hwnd { unsafe { SetForegroundWindow(game); } } }
                }
            } else { tracker.reset(); if menu.open && !fg.is_null() && fg != hwnd { menu.open = false; log("live: menu closed because the game lost focus"); } }

            if menu.open && active {
                let mut cr = unsafe { std::mem::zeroed::<RECT>() };
                let mut org = POINT { x: 0, y: 0 };
                unsafe { GetClientRect(game, &mut cr); ClientToScreen(game, &mut org); }
                let (cw, ch) = (cr.right - cr.left, cr.bottom - cr.top);
                if cw < 200 || ch < 150 { return; }
                let notice = menu.notice_now(now_ms).map(String::from);
                let frame = view::build(&menu.prefs, &menu.nav, notice.as_deref());
                let scale = ((ch as f32 / 1080.0).clamp(0.6, 2.0) * menu.prefs.size as f32 / 100.0).min(cw as f32 / frame.w as f32).min(ch as f32 / frame.h as f32);
                let (w, h) = ((frame.w as f32 * scale).round() as i32, (frame.h as f32 * scale).round() as i32);
                let margin = (24.0 * scale) as i32;
                let x = org.x + match menu.prefs.pos_x.as_str() { "left" => margin, "right" => cw - w - margin, _ => (cw - w) / 2 };
                let y = org.y + match menu.prefs.pos_y.as_str() { "top" => margin, "bottom" => ch - h - margin, _ => (ch - h) / 2 };
                let rect_key = (x, y, w, h, menu.prefs.transparency);
                if last_frame.as_ref() != Some(&frame) || last_rect != rect_key || !visible {
                    let t = Instant::now();
                    unsafe {
                        if let Some((dc, bmp, old)) = renderer.paint(&frame, scale, w, h) {
                            if last_rect.2 != w || last_rect.3 != h || !visible {
                                let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, (28.0 * scale) as i32, (28.0 * scale) as i32);
                                SetWindowRgn(hwnd, rgn, 0);
                            }
                            let screen = GetDC(std::ptr::null_mut());
                            let (pt, sz, src) = (POINT { x, y }, SIZE { cx: w, cy: h }, POINT { x: 0, y: 0 });
                            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (menu.prefs.transparency as u32 * 255 / 100) as u8, AlphaFormat: 0 };
                            let ok = UpdateLayeredWindow(hwnd, screen, &pt, &sz, dc, &src, 0, &blend, ULW_ALPHA);
                            ReleaseDC(std::ptr::null_mut(), screen);
                            SelectObject(dc, old); DeleteObject(bmp as HGDIOBJ); DeleteDC(dc);
                            if ok == 0 { st.last_error = format!("UpdateLayeredWindow failed: {}", std::io::Error::last_os_error()); }
                            SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                        } else { st.last_error = "could not create the drawing surface".into(); }
                    }
                    let us = t.elapsed().as_micros() as u64;
                    st.renders += 1; st.total_us += us; st.max_us = st.max_us.max(us);
                    last_frame = Some(frame); last_rect = rect_key; visible = true;
                }
            } else if visible { unsafe { ShowWindow(hwnd, SW_HIDE); } visible = false; last_frame = None; last_rect = (0, 0, 0, 0, 0); }

            // preferences changed in the game go back to the Desktop's file (at most every 2 s)
            if menu.prefs_dirty && last_write.elapsed() > Duration::from_secs(2) {
                menu.prefs_dirty = false; last_write = Instant::now();
                let _ = std::fs::write(&prefs_path, sync::write(&menu.prefs, sync::Writer::Game, secs()));
                file_mtime = std::fs::metadata(&prefs_path).and_then(|m| m.modified()).ok();
            }
            if last_status.elapsed() > Duration::from_secs(2) { last_status = Instant::now(); write_status(menu.open, &menu.prefs, &st, !game.is_null(), pad_any, state_name); }
        }));
        match r { Ok(()) => panics = 0, Err(_) => { panics += 1; st.last_error = "internal error in the overlay loop".into(); if panics >= 5 { log("live: the overlay was switched off after repeated internal errors; the game is unaffected"); unsafe { ShowWindow(hwnd, SW_HIDE); } write_status(false, &menu.prefs, &st, !game.is_null(), pad_any, "failed"); return; } } }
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

    /// Real GDI on the Windows runner: every layout paints, the colours land where the draw list says, and a frame is cheap.
    #[test]
    fn gdi_paints_all_layouts_quickly() {
        let mut r = Renderer::new();
        for layout in [Layout::A, Layout::B, Layout::C] {
            let p = Prefs { layout, ..Prefs::default() };
            let n = nav::initial(layout, "vehicles", &p);
            let f = view::build(&p, &n, None);
            let (w, h) = (f.w, f.h);
            let t = Instant::now();
            let (dc, bmp, old) = unsafe { r.paint(&f, 1.0, w, h) }.expect("paint");
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            let col = |c: view::Rgb| (c.0 as u32) | ((c.1 as u32) << 8) | ((c.2 as u32) << 16);
            unsafe {
                assert_eq!(GetPixel(dc, 1, h - 2), col(f.bg), "{layout:?}: background");
                let acc = view::Rgb::parse(&p.accent_hex());
                let sel = f.cmds.iter().find_map(|c| match c { view::Cmd::Rect { x, y, w, h, fill, .. } if *fill == acc && *w >= 200 && *h >= 40 => Some((*x, *y, *w, *h)), _ => None }).expect("selected row");
                assert_eq!(GetPixel(dc, sel.0 + sel.2 / 2, sel.1 + 2), col(acc), "{layout:?}: selected row colour");
                // text really drew something: some pixel inside the first row differs from the row fill
                let (tx, ty) = (sel.0 + 50, sel.1 + sel.3 / 2);
                let drew = (0..200).any(|dx| GetPixel(dc, tx + dx, ty) != col(acc));
                assert!(drew, "{layout:?}: text pixels");
                SelectObject(dc, old); DeleteObject(bmp as HGDIOBJ); DeleteDC(dc);
            }
            assert!(ms < 100.0, "{layout:?} took {ms:.1} ms");
            eprintln!("{layout:?}: painted {w}x{h} in {ms:.2} ms");
        }
    }

    /// The overlay window can be created and shown on a runner; used to catch API misuse, not to prove it looks right in a game.
    #[test]
    fn overlay_window_creates_and_updates() {
        unsafe {
            let class = wide("ModForgeLiveTest");
            let hinst = GetModuleHandleW(std::ptr::null());
            let wc = WNDCLASSEXW { cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32, style: 0, lpfnWndProc: Some(wndproc), cbClsExtra: 0, cbWndExtra: 0, hInstance: hinst, hIcon: std::ptr::null_mut(), hCursor: std::ptr::null_mut(), hbrBackground: std::ptr::null_mut(), lpszMenuName: std::ptr::null(), lpszClassName: class.as_ptr(), hIconSm: std::ptr::null_mut() };
            assert!(RegisterClassExW(&wc) != 0);
            let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT, class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, 1, 1, std::ptr::null_mut(), std::ptr::null_mut(), hinst, std::ptr::null());
            assert!(!hwnd.is_null(), "CreateWindowExW");
            let p = Prefs::default();
            let f = view::build(&p, &nav::initial(p.layout, "vehicles", &p), None);
            let mut r = Renderer::new();
            let (dc, bmp, old) = r.paint(&f, 1.0, f.w, f.h).unwrap();
            let screen = GetDC(std::ptr::null_mut());
            let (pt, sz, src) = (POINT { x: 10, y: 10 }, SIZE { cx: f.w, cy: f.h }, POINT { x: 0, y: 0 });
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 200, AlphaFormat: 0 };
            let ok = UpdateLayeredWindow(hwnd, screen, &pt, &sz, dc, &src, 0, &blend, ULW_ALPHA);
            let err = std::io::Error::last_os_error();
            ReleaseDC(std::ptr::null_mut(), screen);
            SelectObject(dc, old); DeleteObject(bmp as HGDIOBJ); DeleteDC(dc);
            DestroyWindow(hwnd);
            assert!(ok != 0, "UpdateLayeredWindow: {err}");
        }
    }
}
