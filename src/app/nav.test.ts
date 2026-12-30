import test from "node:test";
import assert from "node:assert/strict";
import { ALL, EXTRA, GROUPS, activeGroupId, activeItem, readPrefs, revealActive, stageLabel, toggleClosed, visibleGroups } from "./nav";
import { match } from "./commandMatch";

const items = GROUPS.flatMap((g) => g.items);

test("navigation matches the 2.0 brief exactly, in order", () => {
  assert.deepEqual(GROUPS.map((g) => g.items.map((i) => i.label)), [
    ["Overview", "Games Library", "Discover"],
    ["Save Studio", "Graphics Studio", "Mod Centre", "Game File Studio", "Performance Centre", "Hardware Centre", "Repair Centre", "Backup Centre"],
    ["Downloads", "Updates", "Settings", "Help and Support"],
  ]);
});
test("ids, labels and routes are unique, including the 0.4 tools kept outside the sidebar", () => {
  for (const k of ["id", "label", "to"] as const) assert.equal(new Set(ALL.map((i) => i[k])).size, ALL.length, k);
  assert.deepEqual(EXTRA.map((i) => i.to), ["/runtime", "/live"]);
});
test("every unfinished module names its phase and every finished one makes no such claim", () => {
  for (const i of ALL) {
    if (i.stage === "ready") { assert.equal(i.phase, undefined, i.id); assert.equal(stageLabel(i), null); }
    else { assert.ok(i.phase! >= 2 && i.phase! <= 9, i.id); assert.ok(stageLabel(i)!.includes(`Phase ${i.phase}`)); }
  }
});
test("each page highlights its own entry, including sub-pages", () => {
  for (const [p, id] of [["/overview", "overview"], ["/mods/my-mods", "mods"], ["/mods", "mods"], ["/studio", "files"], ["/settings", "settings"], ["/live", "live"]]) assert.equal(activeItem(p)?.id, id);
  assert.equal(activeItem("/nowhere"), undefined);
  assert.equal(activeGroupId("/repair"), "tools");
  assert.equal(activeGroupId("/runtime"), null);
});
test("groups toggle, and the group of the active page re-opens", () => {
  assert.deepEqual(toggleClosed(["tools"], "app"), ["tools", "app"]);
  assert.deepEqual(toggleClosed(["tools"], "tools"), []);
  assert.deepEqual(revealActive(["tools", "app"], "/repair"), ["app"]);
  const same = ["app"];
  assert.equal(revealActive(same, "/repair"), same);
});
test("stored preferences are read defensively, including group names from 0.4", () => {
  const d = readPrefs({});
  assert.deepEqual([d.layout, d.width, d.spacing, d.icons, d.planned, d.collapsed, d.closed.length], ["grouped", 256, "normal", true, true, false, 0]);
  const b = readPrefs({ sidebar_layout: "huge", sidebar_width: "9999", sidebar_spacing: "?", sidebar_groups: "modding, ingame,tools", sidebar_collapsed: "true" });
  assert.deepEqual([b.layout, b.width, b.spacing, b.closed, b.collapsed], ["grouped", 256, "normal", ["tools"], true]);
});
test("planned modules can be hidden without hiding anything that works", () => {
  const left = visibleGroups({ planned: false }).flatMap((g) => g.items);
  assert.ok(left.every((i) => i.stage !== "planned"));
  assert.equal(left.length, items.filter((i) => i.stage !== "planned").length);
  assert.equal(visibleGroups({ planned: true }), GROUPS);
});
test("the command palette ranks names over keywords and needs every word", () => {
  const c = ALL.map((i) => ({ ...i, hint: "Page" }));
  assert.equal(match(c, "graph")[0].id, "graphics");
  assert.equal(match(c, "centre rep")[0].id, "repair");
  assert.equal(match(c, "fps")[0].id, "performance");
  assert.equal(match(c, "ha")[0].id, "hardware");
  assert.deepEqual(match(c, "zzz"), []);
  assert.equal(match(c, "", 3).length, 3);
});
