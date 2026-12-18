import test from "node:test";
import assert from "node:assert/strict";
import { GROUPS, activeGroupId, activeItem, readPrefs, revealActive, toggleClosed, visibleGroups } from "./nav";

const items = GROUPS.flatMap((g) => g.items);

test("every existing destination is still present, once", () => {
  const routes = items.filter((i) => i.to).map((i) => i.to as string);
  for (const r of ["/overview", "/library", "/downloads", "/mods/overview", "/studio", "/repair", "/backups", "/runtime", "/live", "/saves", "/settings", "/settings?s=advanced", "/settings?s=about"]) assert.ok(routes.includes(r), r);
  assert.equal(new Set(routes).size, routes.length, "no duplicate destinations");
  assert.equal(new Set(items.map((i) => i.id)).size, items.length);
  assert.equal(new Set(items.map((i) => i.label)).size, items.length);
});
test("groups follow the agreed order and names", () => {
  assert.deepEqual(GROUPS.map((g) => g.title), ["Library", "Modding", "In-Game", "Coming Soon", ""]);
  assert.deepEqual(GROUPS[1].items.map((i) => i.label), ["Mods Centre", "Game File Studio", "Repair Centre", "Backups"]);
  assert.deepEqual(GROUPS[3].items.map((i) => i.label), ["FiveM Centre", "Audio Studio", "ModForge Store"]);
});
test("coming-soon items have no route and never match a page", () => {
  for (const i of GROUPS[3].items) { assert.equal(i.to, undefined); assert.equal(i.soon, true); assert.equal(i.match("/anything", ""), false); }
});
test("exactly one item is active for each real page", () => {
  for (const [p, s, id] of [["/mods/my-mods", "", "mods"], ["/studio", "", "studio"], ["/settings", "", "settings"], ["/settings", "?s=advanced", "logs"], ["/settings", "?s=about", "about"], ["/saves", "", "saves"]] as const) {
    assert.equal(items.filter((i) => i.match(p, s)).length, 1, p + s);
    assert.equal(activeItem(p, s)?.id, id);
  }
  assert.equal(activeItem("/profiles", ""), undefined);
});
test("the group of the active page is found and re-opened", () => {
  assert.equal(activeGroupId("/runtime", ""), "ingame");
  assert.deepEqual(revealActive(["modding", "ingame"], "/runtime", ""), ["modding"]);
  assert.deepEqual(revealActive(["modding"], "/runtime", ""), ["modding"]);
  assert.deepEqual(revealActive(["modding"], "/profiles", ""), ["modding"]);
});
test("toggling a group remembers it", () => {
  assert.deepEqual(toggleClosed([], "modding"), ["modding"]);
  assert.deepEqual(toggleClosed(["modding", "soon"], "modding"), ["soon"]);
});
test("defaults for new installs are layout A and everything on", () => {
  const p = readPrefs({});
  assert.deepEqual([p.layout, p.width, p.spacing, p.icons, p.headings, p.soon, p.anim, p.collapsed, p.labels], ["grouped", 236, "normal", true, true, true, true, false, false]);
});
test("stored values are validated, never trusted", () => {
  const p = readPrefs({ sidebar_layout: "evil", sidebar_width: "9000", sidebar_spacing: "x", sidebar_groups: "modding,<script>,ingame,nope", sidebar_icons: "false", sidebar_soon: "false" });
  assert.equal(p.layout, "grouped"); assert.equal(p.width, 236); assert.equal(p.spacing, "normal");
  assert.deepEqual(p.closed, ["modding", "ingame"]); assert.equal(p.icons, false); assert.equal(p.soon, false);
  assert.equal(readPrefs({ sidebar_layout: "compact", sidebar_width: "280" }).width, 280);
});
test("hiding Coming Soon keeps everything else, including the bottom links", () => {
  const g = visibleGroups({ soon: false });
  assert.deepEqual(g.map((x) => x.id), ["library", "modding", "ingame", "bottom"]);
  assert.equal(visibleGroups({ soon: true }).length, 5);
});
