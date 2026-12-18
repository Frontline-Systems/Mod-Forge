//! `cargo run -p mf-live --example export_svg -- <out-dir>`: writes one SVG per layout for design review.
use mf_live::{model::*, nav, svg, view};
fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    for (l, sec, page) in [(Layout::A, "vehicles", nav::Page::Section), (Layout::A, "vehicles", nav::Page::Root), (Layout::B, "vehicles", nav::Page::Section), (Layout::C, "vehicles", nav::Page::Root), (Layout::C, "vehicles", nav::Page::Section)] {
        let p = Prefs { layout: l, ..Prefs::default() };
        let mut n = nav::initial(l, sec, &p);
        n.page = page;
        let f = view::build(&p, &n, None);
        let name = format!("{dir}/layout-{}-{}.svg", l.name(), if page == nav::Page::Root { "root" } else { "section" });
        std::fs::write(&name, svg::to_svg(&f)).unwrap();
        println!("{name} {}x{}", f.w, f.h);
    }
}
