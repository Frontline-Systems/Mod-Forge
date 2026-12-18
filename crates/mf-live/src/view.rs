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
    Rect { x: i32, y: i32, w: i32, h: i32, radius: i32, fill: Rgb },
    /// Text vertically centred in the box (x, y, w, h); `size` is the font height in logical pixels.
    Text { x: i32, y: i32, w: i32, h: i32, size: i32, bold: bool, color: Rgb, align: Align, text: String },
}
#[derive(Clone, Debug, PartialEq)]
pub struct Frame { pub w: i32, pub h: i32, pub bg: Rgb, pub cmds: Vec<Cmd> }

pub fn key_label(code: &str) -> String {
    if code.is_empty() { return "Unbound".into(); }
    if let Some(k) = code.strip_prefix("Key") { return k.into(); }
    if let Some(d) = code.strip_prefix("Digit") { return d.into(); }
    match code { "ArrowUp" => "↑", "ArrowDown" => "↓", "ArrowLeft" => "←", "ArrowRight" => "→", "Escape" => "Esc", "Backquote" => "`", c => c }.into()
}

struct B<'a> { cmds: Vec<Cmd>, fs: f32, text: Rgb, dim: Rgb, row: Rgb, sel: Rgb, on_sel: Rgb, accent: Rgb, bg: Rgb, _p: &'a Prefs }
impl B<'_> {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, fill: Rgb) { self.cmds.push(Cmd::Rect { x, y, w, h, radius: r, fill }); }
    fn text(&mut self, x: i32, y: i32, w: i32, h: i32, size: i32, bold: bool, color: Rgb, align: Align, t: &str) {
        self.cmds.push(Cmd::Text { x, y, w, h, size: (size as f32 * self.fs).round() as i32, bold, color, align, text: t.into() });
    }
    fn head(&mut self, w: i32, company: bool) {
        self.rect(14, 12, 32, 32, 8, self.accent);
        self.text(14, 12, 32, 32, 18, true, self.accent.on(), Align::Center, "M");
        self.text(56, 12, 220, 32, 16, true, self.text, Align::Left, "MODFORGE LIVE");
        if company { self.text(w - 220, 12, 206, 32, 12, false, self.dim, Align::Right, "Frontline Systems"); }
    }
    fn badge(&mut self, x: i32, y: i32, size: i32, letter: &str, on: bool) {
        let (bg, fg) = if on { (self.on_sel.mix(self.sel, 0.78), self.on_sel) } else { (self.bg.mix(self.text, 0.12), self.text) };
        self.rect(x, y, size, size, 6, bg);
        self.text(x, y, size, size, size * 6 / 10, true, fg, Align::Center, letter);
    }
    fn item_row(&mut self, x: i32, y: i32, w: i32, h: i32, label: &str, value: Option<&str>, selected: bool, letter: &str) {
        let (fill, fg) = if selected { (self.sel, self.on_sel) } else { (self.row, self.text) };
        self.rect(x, y, w, h, 8, fill);
        self.badge(x + 8, y + (h - 26) / 2, 26, letter, selected);
        match value {
            Some(v) => { self.text(x + 46, y, w - 46 - 150, h, 15, false, fg, Align::Left, label); self.text(x + w - 150, y, 138, h, 14, true, if selected { fg } else { self.accent }, Align::Right, v); }
            None => { self.text(x + 46, y, w - 46 - 36, h, 15, false, fg, Align::Left, label); self.text(x + w - 36, y, 24, h, 16, true, if selected { fg } else { self.dim }, Align::Center, "›"); }
        }
    }
}

fn letter(t: &str) -> String { t.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default() }

pub fn build(p: &Prefs, nav: &Nav, notice: Option<&str>) -> Frame {
    let bg = Rgb::parse(&p.bg_hex());
    let accent = Rgb::parse(&p.accent_hex());
    let hc = p.high_contrast;
    let text = if hc { Rgb(255, 255, 255) } else { Rgb(0xee, 0xee, 0xee) };
    let mut b = B { cmds: vec![], fs: p.font_scale as f32 / 100.0, text, dim: bg.mix(text, if hc { 0.85 } else { 0.55 }), row: bg.mix(Rgb(255, 255, 255), if hc { 0.16 } else { 0.06 }), sel: accent, on_sel: accent.on(), accent, bg, _p: p };
    let roots = root_sections(p.layout, p);
    let sec = section_by_id(&nav.section);
    let items = items_of(sec, p.layout);
    let binds = &p.binds;
    let kb = |a: &str| key_label(&binds[a].keyboard);
    let item_val = |i: &Item| i.pref.as_deref().map(|w| pref_value(p, w));

    let (w, mut h);
    match p.layout {
        Layout::A => {
            w = 360;
            b.head(w, false);
            let mut y = 60;
            let root = nav.page == Page::Root;
            if !root { b.text(14, y, w - 28, 30, 14, true, b.dim, Align::Left, &format!("‹  {}", sec.title)); y += 34; }
            if root {
                for (i, s) in roots.iter().enumerate() { b.item_row(12, y, w - 24, 40, &s.label, None, nav.root_cursor == i, &letter(&s.tile)); y += 44; }
            } else {
                for (i, it) in items.iter().enumerate() { let v = item_val(it); b.item_row(12, y, w - 24, 40, &it.label, v.as_deref(), nav.item_cursor == i, &letter(&it.label)); y += 44; }
            }
            y += 6;
            b.text(14, y, w - 28, 28, 12, false, b.dim, Align::Left, &format!("{} {} Navigate   {} Select   {} Back", kb("up"), kb("down"), kb("select"), kb("back")));
            h = y + 36;
        }
        Layout::B => {
            w = 760;
            b.head(w, true);
            let rail_x = 12;
            let mut y = 62;
            for (i, s) in roots.iter().enumerate() {
                let on = nav.root_cursor == i;
                let focus = on && nav.zone == Zone::Nav;
                b.rect(rail_x, y, 56, 50, 10, if on { accent } else { b.row });
                if focus { b.rect(rail_x - 3, y - 3, 62, 56, 12, accent.mix(Rgb(255, 255, 255), 0.55)); b.rect(rail_x, y, 56, 50, 10, accent); }
                b.text(rail_x, y, 56, 50, 20, true, if on { accent.on() } else { text }, Align::Center, &letter(&s.tile));
                y += 58;
            }
            let rail_end = y + 8;
            let cx = 84;
            let cw = w - cx - 14;
            b.text(cx, 58, cw, 44, 22, true, text, Align::Left, &sec.title);
            let mut ry = 108;
            for (i, it) in items.iter().enumerate() { let v = item_val(it); b.item_row(cx, ry, cw, 42, &it.label, v.as_deref(), nav.item_cursor == i && nav.zone == Zone::Items, &letter(&it.label)); ry += 46; }
            h = rail_end.max(ry + 8);
        }
        Layout::C => {
            w = 640;
            b.head(w, true);
            let mut y = 62;
            if nav.page == Page::Root {
                let tw = (w - 36) / 2;
                for (i, s) in roots.iter().enumerate() {
                    let (x, ty) = (12 + (i as i32 % 2) * (tw + 12), y + (i as i32 / 2) * 100);
                    let sel = nav.root_cursor == i;
                    b.rect(x, ty, tw, 88, 12, if sel { accent } else { b.row });
                    b.badge(x + 16, ty + 28, 32, &letter(&s.tile), sel);
                    b.text(x + 60, ty, tw - 70, 88, 20, true, if sel { accent.on() } else { text }, Align::Left, &s.tile);
                }
                y += ((roots.len() as i32 + 1) / 2) * 100;
            } else {
                b.text(14, y, w - 28, 30, 14, true, b.dim, Align::Left, &format!("‹  {}", sec.title)); y += 34;
                for (i, it) in items.iter().enumerate() { let v = item_val(it); b.item_row(12, y, w - 24, 50, &it.label, v.as_deref(), nav.item_cursor == i, &letter(&it.label)); y += 56; }
            }
            let c = |a: &str| binds[a].controller.clone();
            b.text(14, y + 4, w - 28, 28, 13, false, b.dim, Align::Left, &format!("({})  Select      ({})  Back", c("select"), c("back")));
            h = y + 40;
        }
    }
    if let Some(n) = notice {
        b.rect(12, h, w - 24, 38, 8, bg.mix(accent, 0.35));
        b.text(24, h, w - 48, 38, 13, false, text, Align::Left, n);
        h += 48;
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
        assert!(c.iter().any(|x| x == "Teleport") == false && c.iter().any(|x| x == "Settings"));
    }
    #[test]
    fn exactly_one_row_is_selected_in_each_layout() {
        for (l, sec, ps) in [(Layout::A, "world", true), (Layout::B, "world", false), (Layout::C, "world", true), (Layout::A, "world", false), (Layout::C, "world", false)] {
            let f = frame(l, sec, ps);
            let acc = Rgb::parse(&Prefs::default().accent_hex());
            let n = f.cmds.iter().filter(|c| matches!(c, Cmd::Rect { fill, h, w, .. } if *fill == acc && *h >= 40 && *w >= 200)).count();
            assert_eq!(n, 1, "{l:?} {sec} section={ps}");
        }
    }
    #[test]
    fn everything_fits_inside_the_frame() {
        for l in [Layout::A, Layout::B, Layout::C] { for s in &data().sections { for ps in [false, true] {
            let f = frame(l, &s.id, ps);
            for c in &f.cmds { match c { Cmd::Rect { x, y, w, h, .. } | Cmd::Text { x, y, w, h, .. } => assert!(*x >= 0 && *y >= 0 && x + w <= f.w + 4 && y + h <= f.h, "{l:?} {} {c:?} in {}x{}", s.id, f.w, f.h) } }
        } } }
    }
    #[test]
    fn notice_extends_the_frame() {
        let p = Prefs::default(); let n = nav::initial(p.layout, "vehicles", &p);
        assert!(build(&p, &n, Some("x")).h > build(&p, &n, None).h);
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
