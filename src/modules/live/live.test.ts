import test from "node:test";
import assert from "node:assert/strict";
import {
  ACTIONS, DEFAULT_BINDS, DEFAULT_PREFS, MENU_THEMES, findConflicts, itemsOf, onColor, parsePrefs, rootSections, sanitise, sectionById, serialisePrefs,
} from "./model";
import { fit, initialState, step } from "./nav";

const P = { emergencyInstalled: true };

test("defaults: layout B, nothing invalid", () => {
  assert.equal(DEFAULT_PREFS.layout, "B");
  assert.deepEqual(sanitise(DEFAULT_PREFS), DEFAULT_PREFS);
});

test("sanitise clamps and rejects bad values", () => {
  const p = sanitise({ layout: "Z", theme: "nope", transparency: 5, size: 999, fontScale: "x", accent: "red", navSpeed: 99, openMode: "?" });
  assert.equal(p.layout, "B"); assert.equal(p.theme, "red"); assert.equal(p.transparency, 40); assert.equal(p.size, 130);
  assert.equal(p.accent, null); assert.equal(p.navSpeed, 5); assert.equal(p.openMode, "toggle");
});

test("sanitise tolerates junk input", () => {
  for (const j of [null, undefined, 5, "x", [], { binds: 3 }]) assert.deepEqual(sanitise(j).layout, "B");
  assert.equal(parsePrefs("{not json").layout, "B");
});

test("prefs round-trip", () => {
  const p = sanitise({ ...DEFAULT_PREFS, layout: "C", theme: "emerald", size: 90 });
  assert.deepEqual(parsePrefs(serialisePrefs(p)), p);
  assert.ok(serialisePrefs(p).length < 8000);
});

test("conflicts are found per device only", () => {
  assert.deepEqual(findConflicts(DEFAULT_BINDS), []);
  const b = { ...DEFAULT_BINDS, back: { ...DEFAULT_BINDS.back, keyboard: DEFAULT_BINDS.select.keyboard } };
  const c = findConflicts(b);
  assert.equal(c.length, 1); assert.equal(c[0].device, "keyboard"); assert.ok(c[0].actions.includes("back") && c[0].actions.includes("select"));
  assert.equal(ACTIONS.length, Object.keys(DEFAULT_BINDS).length);
});

test("text colour stays readable on every theme accent", () => {
  for (const t of MENU_THEMES) {
    const on = onColor(t.accent);
    assert.ok(on === "#ffffff" || on === "#111111");
  }
  assert.equal(onColor("#ffffff"), "#111111"); assert.equal(onColor("#000000"), "#ffffff");
});

test("vehicle studio matches the design", () => {
  assert.deepEqual(itemsOf(sectionById("vehicles"), "B").map((i) => i.label), ["Spawn vehicle", "Customise vehicle", "Repair vehicle", "Saved vehicles", "Garage manager"]);
});

test("layout C has no teleport tile but it is reachable; emergency is optional", () => {
  assert.ok(!rootSections("C", P).some((s) => s.id === "teleport"));
  assert.ok(rootSections("A", P).some((s) => s.id === "teleport"));
  assert.ok(rootSections("B", P).some((s) => s.id === "emergency"));
  assert.ok(!rootSections("B", { emergencyInstalled: false }).some((s) => s.id === "emergency"));
  assert.ok(!rootSections("A", { emergencyInstalled: false }).some((s) => s.id === "emergency"));
});

test("A: root list wraps, Enter opens, Back returns", () => {
  let s = initialState("A", "player", P);
  assert.equal(s.page, "root");
  const n = rootSections("A", P).length;
  s = step(s, "up", "A", P).state; assert.equal(s.rootCursor, n - 1);
  s = step(s, "down", "A", P).state; assert.equal(s.rootCursor, 0);
  s = step(s, "select", "A", P).state; assert.equal(s.page, "section");
  s = step(s, "back", "A", P).state; assert.equal(s.page, "root");
});

test("B: sidebar changes section, right moves into items, selecting an item reports it", () => {
  let s = initialState("B", "vehicles", P);
  assert.equal(s.section, "vehicles"); assert.equal(s.zone, "items");
  s = step(s, "left", "B", P).state; assert.equal(s.zone, "nav");
  s = step(s, "down", "B", P).state; assert.equal(s.section, "world");
  s = step(s, "up", "B", P).state; s = step(s, "right", "B", P).state; assert.equal(s.zone, "items");
  const r = step(s, "select", "B", P); assert.equal(r.activated?.item.label, "Spawn vehicle");
  s = step(r.state, "left", "B", P).state; assert.equal(s.zone, "nav");
});

test("C: two-column grid, no wrap past the ends", () => {
  let s = initialState("C", "player", P);
  s = step(s, "right", "C", P).state; assert.equal(s.rootCursor, 1);
  s = step(s, "down", "C", P).state; assert.equal(s.rootCursor, 3);
  s = initialState("C", "player", P);
  assert.equal(step(s, "left", "C", P).state.rootCursor, 0);
});

test("C: Teleportation is reached through World and Back returns", () => {
  let s = initialState("C", "world", P);
  s = step(s, "select", "C", P).state; assert.equal(s.page, "section");
  const items = itemsOf(sectionById("world"), "C");
  const i = items.findIndex((x) => x.goto === "teleport");
  assert.ok(i >= 0);
  s = { ...s, itemCursor: i };
  s = step(s, "select", "C", P).state; assert.equal(s.section, "teleport");
});

test("changing layout keeps the place, with no restart", () => {
  let s = initialState("B", "vehicles", P);
  for (const l of ["A", "C", "B"] as const) { s = fit(s, l, P); assert.equal(s.section, "vehicles"); }
  s = fit(initialState("A", "teleport", P), "C", P); assert.equal(s.section, "world");
  s = fit({ ...initialState("B", "emergency", P) }, "B", { emergencyInstalled: false }); assert.notEqual(s.section, "emergency");
});

test("navigation never produces an out-of-range cursor", () => {
  for (const l of ["A", "B", "C"] as const) {
    let s = initialState(l, "player", P);
    const acts = ["up", "down", "left", "right", "select", "back", "tabNext", "tabPrev"] as const;
    for (let i = 0; i < 400; i++) {
      s = step(s, acts[(i * 7 + (i >> 2)) % acts.length], l, P).state;
      assert.ok(s.rootCursor >= 0 && s.rootCursor < rootSections(l, P).length);
      assert.ok(s.itemCursor >= 0 && s.itemCursor < Math.max(1, itemsOf(sectionById(s.section), l).length));
    }
  }
});

// ---- the in-game menu (crates/mf-live) reads data/menu.json; this keeps it identical to the Desktop model ----
import { readFileSync, writeFileSync } from "node:fs";
import { SECTIONS } from "./model";
import { ICON_PATHS } from "./iconPaths";
test("crates/mf-live/data/menu.json matches the Desktop menu model (set UPDATE_LIVE_MENU=1 to regenerate)", () => {
  const data = {
    sections: SECTIONS.map((s) => ({ id: s.id, label: s.label, title: s.title, tile: s.tile, icon: s.icon, optional: !!s.optional, items: s.items.map((i) => ({ id: i.id, label: i.label, ...(i.icon ? { icon: i.icon } : {}), ...(i.goto ? { goto: i.goto } : {}), ...(i.pref ? { pref: i.pref } : {}), ...(i.onlyC ? { onlyC: true } : {}) })) })),
    themes: MENU_THEMES.map((t) => ({ id: t.id, name: t.name, accent: t.accent, hot: t.hot, bg: t.bg })),
    binds: DEFAULT_BINDS,
  };
  const text = JSON.stringify(data, null, 1) + "\n";
  const file = new URL("../../../crates/mf-live/data/menu.json", import.meta.url);
  const path = (process.env.MF_ROOT ?? process.cwd()) + "/crates/mf-live/data/menu.json";
  void file;
  const ipath = (process.env.MF_ROOT ?? process.cwd()) + "/crates/mf-live/data/icons.json";
  const itext = JSON.stringify(ICON_PATHS, null, 1) + "\n";
  if (process.env.UPDATE_LIVE_MENU) { writeFileSync(path, text); writeFileSync(ipath, itext); }
  assert.equal(readFileSync(ipath, "utf8").split("\r\n").join("\n"), itext);
  assert.equal(readFileSync(path, "utf8").split("\r\n").join("\n"), text);
});

test("a saved focus mode from older builds is treated as poll unless the person chose it", () => {
  assert.equal(sanitise({ inputMode: "focus" }).inputMode, "poll");
  assert.equal(sanitise({ inputMode: "focus", focusChosen: false }).inputMode, "poll");
  const chosen = sanitise({ inputMode: "focus", focusChosen: true });
  assert.equal(chosen.inputMode, "focus");
  assert.equal(chosen.focusChosen, true);
  assert.equal(sanitise({ inputMode: "poll", focusChosen: true }).focusChosen, false);
});
