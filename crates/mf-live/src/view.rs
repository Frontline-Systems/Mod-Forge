//! Layouts A (Compact), B (Control panel, default) and C (Controller) → a list of draw commands at 100% scale.
//! Pure, so every layout can be tested and exported as SVG without Windows. The runtime executes the commands with GDI.
//! Section icons are letter badges for now: the Desktop's vector icons are not drawn in-game yet.
use crate::model::*;
use crate::nav::{Nav, Page, Zone};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rgb(pub u8, pub u8, pub u8);
impl Rgb {
    pub fn parse(h: &str) -> Rgb { let v = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0); Rgb(v(1), v(3), v(5)) }
    pub fn mix(self, o: Rgb, t: f32) -> Rgb { let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u8; Rgb(m(self.0, o.0), m(self.1, o.1), m(self.2, o.2)) }
    pub fn hex(self) -> String { format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2) }
    /// Same rule as `onColor` in model.ts: dark text on light colours.
    pub fn on(self) -> Rgb {
        let f = |c: u8| { let c = c as f32 / 255.0; if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } };
        if 0.2126 * f(self.0) + 0.7152 * f(self.1) + 0.0722 * f(self.2) > 0.4 { Rgb(0x11, 0x11, 0x11) } else { Rgb(255, 255, 255) }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align { Left, Center, Right }
#[derive(Clone, PartialEq, Debug)]
pub enum Cmd {
    /// `alpha` 0..=255: how opaque the shape is. The panel and rows follow the transparency setting; selected rows are always 255.
    Rect { x: i32, y: i32, w: i32, h: i32, radius: i32, fill: Rgb, alpha: u8 },
    /// Text vertically centred in the box (x, y, w, h); `size` is the font height in logical pixels. Always fully opaque.
    Text { x: i32, y: i32, w: i32, h: i32, size: i32, bold: bool, color: Rgb, align: Align, text: String },
    /// A stroked icon from data/icons.json, drawn in a `size` square.
    Icon { name: String, x: i32, y: i32, size: i32, color: Rgb },
    /// The ModForge mark, `w` wide (height is 0.75 w).
    Logo { x: i32, y: i32, w: i32, color: Rgb },
}
#[derive(Clone, Debug, PartialEq)]
pub struct Frame { pub w: i32, pub h: i32, pub bg: Rgb, pub cmds: Vec<Cmd> }

pub fn key_label(code: &str) -> String {
    if code.is_empty() { return "Unbound".into(); }
    if let Some(k) = code.strip_prefix("Key") { return k.into(); }
    if let Some(d) = code.strip_prefix("Digit") { return d.into(); }
    match code { "ArrowUp" => "↑", "ArrowDown" => "↓", "ArrowLeft" => "←", "ArrowRight" => "→", "Escape" => "Esc", "Backquote" => "`", c => c }.into()
}

struct B { cmds: Vec<Cmd>, fs: f32, text: Rgb, dim: Rgb, row: Rgb, accent: Rgb, on_sel: Rgb, row_a: u8 }
impl B {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, fill: Rgb, alpha: u8) { self.cmds.push(Cmd::Rect { x, y, w, h, radius: r, fill, alpha }); }
    fn text(&mut self, x: i32, y: i32, w: i32, h: i32, size: i32, bold: bool, color: Rgb, align: Align, t: &str) {
        self.cmds.push(Cmd::Text { x, y, w, h, size: (size as f32 * self.fs).round() as i32, bold, color, align, text: t.into() });
    }
    fn icon(&mut self, name: &str, x: i32, y: i32, size: i32, color: Rgb) { self.cmds.push(Cmd::Icon { name: name.into(), x, y, size, color }); }
    fn head(&mut self, w: i32, right: &str) {
        self.cmds.push(Cmd::Logo { x: 12, y: 11, w: 30, color: self.accent });
        self.text(50, 6, 200, 28, 13, true, self.text, Align::Left, "MODFORGE LIVE");
        if !right.is_empty() { self.text(w - 90, 6, 78, 28, 11, false, self.dim, Align::Right, right); }
        self.rect(10, 37, w - 20, 2, 1, self.accent, 255);
    }
    fn item_row(&mut self, x: i32, y: i32, w: i32, h: i32, label: &str, icon: &str, value: Option<&str>, selected: bool) {
        let (fill, fg, a) = if selected { (self.accent, self.on_sel, 255) } else { (self.row, self.text, self.row_a) };
        self.rect(x, y, w, h, 6, fill, a);
        self.icon(icon, x + 9, y + (h - 18) / 2, 18, fg);
        match value {
            Some(v) => { self.text(x + 36, y, w - 36 - 130, h, 14, false, fg, Align::Left, label); self.text(x + w - 130, y, 120, h, 12, true, if selected { fg } else { self.accent }, Align::Right, v); }
            None => { self.text(x + 36, y, w - 36 - 30, h, 14, false, fg, Align::Left, label); self.icon("chevron", x + w - 24, y + (h - 14) / 2, 14, if selected { fg } else { self.dim }); }
        }
    }
}

pub fn build(p: &Prefs, nav: &Nav, notice: Option<&str>) -> Frame {
    let bg = Rgb::parse(&p.bg_hex());
    let accent = Rgb::parse(&p.accent_hex());
    let hc = p.high_contrast;
    let text = if hc { Rgb(255, 255, 255) } else { Rgb(0xee, 0xee, 0xee) };
    let ta = (p.transparency as f32 * 2.55).round() as u8;
    let row_a = (ta as f32 + (255.0 - ta as f32) * 0.35).round() as u8;
    let mut b = B { cmds: vec![], fs: p.font_scale as f32 / 100.0, text, dim: bg.mix(text, if hc { 0.85 } else { 0.58 }), row: bg.mix(Rgb(255, 255, 255), if hc { 0.18 } else { 0.08 }), accent, on_sel: accent.on(), row_a };
    let roots = root_sections(p.layout, p);
    let sec = section_by_id(&nav.section);
    let items = items_of(sec, p.layout);
    let kb = |a: &str| key_label(&p.binds[a].keyboard);
    let item_val = |i: &Item| i.pref.as_deref().map(|w| pref_value(p, w));
    let icon_of = |i: &Item| i.icon.clone().unwrap_or_else(|| "dot".into());
    let counter = |cur: usize, n: usize| if n == 0 { String::new() } else { format!("{}/{}", cur + 1, n) };

    let w;
    let mut h;
    // The first rectangle is the panel itself: translucent, so the game shows through.
    match p.layout {
        Layout::A => {
            w = 300;
            let root = nav.page == Page::Root;
            let n = if root { roots.len() } else { items.len() };
            let rows_h = if root { roots.len() } else { items.len() } as i32 * 34;
            h = 44 + if root { 0 } else { 26 } + rows_h + 40;
            b.rect(0, 0, w, h, 12, bg, ta);
            b.head(w, &counter(if root { nav.root_cursor } else { nav.item_cursor }, n));
            let mut y = 46;
            if !root { b.icon("back", 10, y + 4, 14, b.dim); b.text(28, y, w - 40, 22, 12, true, b.dim, Align::Left, &sec.title); y += 26; }
            if root { for (i, s) in roots.iter().enumerate() { b.item_row(8, y, w - 16, 32, &s.label, &s.icon, None, nav.root_cursor == i); y += 34; } }
            else { for (i, it) in items.iter().enumerate() { let v = item_val(it); b.item_row(8, y, w - 16, 32, &it.label, &icon_of(it), v.as_deref(), nav.item_cursor == i); y += 34; } }
            b.text(12, y + 4, w - 24, 22, 11, false, b.dim, Align::Left, &format!("{}{}  Move    {}  Select    {}  Back", kb("up"), kb("down"), kb("select"), kb("back")));
        }
        Layout::B => {
            w = 440;
            let rail_h = roots.len() as i32 * 38;
            let content_h = 34 + items.len() as i32 * 34;
            h = 46 + rail_h.max(content_h) + 10;
            b.rect(0, 0, w, h, 12, bg, ta);
            b.head(w, &counter(nav.item_cursor, items.len()));
            let mut y = 46;
            for (i, s) in roots.iter().enumerate() {
                let on = nav.root_cursor == i;
                let focus = on && nav.zone == Zone::Nav;
                if focus { b.rect(5, y - 2, 42, 38, 9, accent.mix(Rgb(255, 255, 255), 0.5), 255); }
                b.rect(8, y, 36, 34, 7, if on { accent } else { b.row }, if on { 255 } else { row_a });
                b.icon(&s.icon, 16, y + 7, 20, if on { b.on_sel } else { text });
                y += 38;
            }
            let cx = 54;
            let cw = w - cx - 8;
            b.icon(&sec.icon, cx + 4, 48, 18, accent);
            b.text(cx + 28, 44, cw - 30, 26, 15, true, text, Align::Left, &sec.title);
            let mut ry = 76;
            for (i, it) in items.iter().enumerate() { let v = item_val(it); b.item_row(cx, ry, cw, 32, &it.label, &icon_of(it), v.as_deref(), nav.item_cursor == i && nav.zone == Zone::Items); ry += 34; }
        }
        Layout::C => {
            w = 440;
            let root = nav.page == Page::Root;
            h = if root { 46 + ((roots.len() as i32 + 1) / 2) * 60 + 40 } else { 46 + 26 + items.len() as i32 * 42 + 40 };
            b.rect(0, 0, w, h, 12, bg, ta);
            b.head(w, &counter(if root { nav.root_cursor } else { nav.item_cursor }, if root { roots.len() } else { items.len() }));
            let mut y = 46;
            if root {
                let tw = (w - 24) / 2;
                for (i, s) in roots.iter().enumerate() {
                    let (x, ty) = (8 + (i as i32 % 2) * (tw + 8), y + (i as i32 / 2) * 60);
                    let sel = nav.root_cursor == i;
                    b.rect(x, ty, tw, 52, 9, if sel { accent } else { b.row }, if sel { 255 } else { row_a });
                    b.icon(&s.icon, x + 14, ty + 15, 22, if sel { b.on_sel } else { text });
                    b.text(x + 46, ty, tw - 54, 52, 14, true, if sel { b.on_sel } else { text }, Align::Left, &s.tile);
                }
                y += ((roots.len() as i32 + 1) / 2) * 60;
            } else {
                b.icon("back", 10, y + 4, 14, b.dim); b.text(28, y, w - 40, 22, 12, true, b.dim, Align::Left, &sec.title); y += 26;
                for (i, it) in items.iter().enumerate() { let v = item_val(it); b.item_row(8, y, w - 16, 38, &it.label, &icon_of(it), v.as_deref(), nav.item_cursor == i); y += 42; }
            }
            b.text(12, y + 4, w - 24, 22, 11, false, b.dim, Align::Left, &format!("({})  Select    ({})  Back", p.binds["select"].controller, p.binds["back"].controller));
        }
    }
    if let Some(n) = notice {
        let ny = h - 4;
        b.rect(8, ny, w - 16, 34, 8, bg.mix(accent, 0.35), 245);
        b.text(18, ny, w - 36, 34, 12, false, text, Align::Left, n);
        h = ny + 42;
        // the panel grows to hold the notice
        if let Some(Cmd::Rect { h: ph, .. }) = b.cmds.first_mut() { *ph = h; }
    }
    Frame { w, h, bg, cmds: b.cmds }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav;
    fn frame(l: Layout, sec: &str, page_section: bool) -> Frame {
        let p = Prefs { layout: l, ..Prefs::default() };
        let mut n = nav::initial(l, sec, &p);
        if page_section { n.page = Page::Section; }
        build(&p, &n, None)
    }
    fn texts(f: &Frame) -> Vec<String> { f.cmds.iter().filter_map(|c| if let Cmd::Text { text, .. } = c { Some(text.clone()) } else { None }).collect() }
    #[test]
    fn b_shows_title_items_and_no_invented_data() {
        let t = texts(&frame(Layout::B, "vehicles", false));
        for want in ["MODFORGE LIVE", "Vehicle Studio", "Spawn vehicle", "Garage manager"] { assert!(t.iter().any(|x| x == want), "{want}"); }
        assert!(!t.iter().any(|x| x.contains("Coastline") || x.contains("simulated")), "the Desktop's sample vehicles must not appear in game");
    }
    #[test]
    fn a_root_lists_every_section_and_c_has_no_teleport_tile() {
        let a = texts(&frame(Layout::A, "player", false));
        for s in ["Player & Character", "Teleport", "Emergency Response", "Settings"] { assert!(a.iter().any(|x| x == s), "{s}"); }
        let c = texts(&frame(Layout::C, "player", false));
        assert!(!c.iter().any(|x| x == "Teleport") && c.iter().any(|x| x == "Settings"));
    }
    #[test]
    fn exactly_one_row_is_selected_in_each_layout() {
        let acc = Rgb::parse(&Prefs::default().accent_hex());
        for (l, sec, ps) in [(Layout::A, "world", true), (Layout::B, "world", false), (Layout::C, "world", true), (Layout::A, "world", false), (Layout::C, "world", false)] {
            let f = frame(l, sec, ps);
            let n = f.cmds.iter().filter(|c| matches!(c, Cmd::Rect { fill, h, w, alpha: 255, .. } if *fill == acc && *h >= 32 && *w >= 150)).count();
            assert_eq!(n, 1, "{l:?} {sec} section={ps}");
        }
    }
    #[test]
    fn compact_sizes() {
        for l in [Layout::A, Layout::B, Layout::C] { let f = frame(l, "vehicles", false); assert!(f.w <= 440 && f.h <= 480, "{l:?} {}x{}", f.w, f.h); }
        // the largest content: Emergency Response (9 items) in B and a 9-section root in A
        assert!(frame(Layout::B, "emergency", false).h <= 480 && frame(Layout::A, "player", false).h <= 420);
    }
    #[test]
    fn panel_is_translucent_by_the_transparency_setting_and_selection_is_opaque() {
        let p = Prefs { transparency: 60, ..Prefs::default() };
        let f = build(&p, &nav::initial(p.layout, "vehicles", &p), None);
        let Cmd::Rect { alpha, .. } = f.cmds[0] else { panic!() };
        assert_eq!(alpha, 153);
        assert!(f.cmds.iter().any(|c| matches!(c, Cmd::Rect { alpha: 255, fill, .. } if *fill == Rgb::parse(&p.accent_hex()))));
    }
    #[test]
    fn real_icons_not_letters() {
        for l in [Layout::A, Layout::B, Layout::C] {
            let f = frame(l, "vehicles", false);
            assert!(f.cmds.iter().any(|c| matches!(c, Cmd::Icon { name, .. } if name == "car")), "{l:?}");
            assert!(f.cmds.iter().any(|c| matches!(c, Cmd::Logo { .. })));
            let single_letters = texts(&f).iter().filter(|t| t.chars().count() == 1).count();
            assert_eq!(single_letters, 0, "{l:?}: placeholder letters must be gone");
            for c in &f.cmds { if let Cmd::Icon { name, .. } = c { assert!(crate::icons::paths().contains_key(name), "unknown icon {name}"); } }
        }
    }
    #[test]
    fn everything_fits_inside_the_frame() {
        for l in [Layout::A, Layout::B, Layout::C] { for s in &data().sections { for ps in [false, true] {
            let f = frame(l, &s.id, ps);
            for c in &f.cmds { let (x, y, w, h) = match c { Cmd::Rect { x, y, w, h, .. } | Cmd::Text { x, y, w, h, .. } => (*x, *y, *w, *h), Cmd::Icon { x, y, size, .. } => (*x, *y, *size, *size), Cmd::Logo { x, y, w, .. } => (*x, *y, *w, w * 3 / 4) };
                assert!(x >= 0 && y >= 0 && x + w <= f.w && y + h <= f.h, "{l:?} {} {c:?} in {}x{}", s.id, f.w, f.h); }
        } } }
    }
    #[test]
    fn notice_extends_the_frame_and_panel() {
        let p = Prefs::default(); let n = nav::initial(p.layout, "vehicles", &p);
        let (a, b) = (build(&p, &n, None), build(&p, &n, Some("x")));
        assert!(b.h > a.h);
        assert!(matches!(b.cmds[0], Cmd::Rect { h, .. } if h == b.h));
    }
    #[test]
    fn colours_follow_theme_overrides_and_contrast_rule() {
        let p = Prefs { accent: Some("#ffffff".into()), ..Prefs::default() };
        let f = build(&p, &nav::initial(p.layout, "vehicles", &p), None);
        assert!(f.cmds.iter().any(|c| matches!(c, Cmd::Text { color, text, .. } if text == "Spawn vehicle" && *color == Rgb(0x11, 0x11, 0x11))), "dark text on a light selected row");
        assert_eq!(Rgb::parse("#d92b30").on(), Rgb(255, 255, 255));
    }
    #[test]
    fn key_labels() { assert_eq!((key_label("ArrowUp").as_str(), key_label("KeyQ").as_str(), key_label("").as_str()), ("↑", "Q", "Unbound")); }
}
