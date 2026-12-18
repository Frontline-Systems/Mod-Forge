import test from "node:test";
import assert from "node:assert/strict";
import { buildManifest, compareSets, matchManifest, opCategory, parseManifest } from "./logic";

test("manifest round trip and validation", () => {
  const m = buildManifest("British Police", "note", "gta5-legacy", [{ modId: "a", name: "Siren", version: "1.0" }]);
  const r = parseManifest(JSON.stringify(m));
  assert.ok(r.ok);
  if (r.ok) { assert.equal(r.m.name, "British Police"); assert.equal(r.m.mods[0].id, "a"); }
  for (const bad of ["", "{", "[]", "null", JSON.stringify({ ...m, format: "x" }), JSON.stringify({ ...m, name: "" }), JSON.stringify({ ...m, mods: [{ id: 1 }] }), JSON.stringify({ ...m, version: 2 })]) assert.equal(parseManifest(bad).ok, false);
});

test("manifest matching reports absent mods and never invents them", () => {
  const m = buildManifest("P", "", "g", [{ modId: "a", name: "A", version: null }, { modId: "b", name: "B", version: null }]);
  const r = matchManifest(m, [{ id: "a" }]);
  assert.deepEqual(r.present.map((x) => x.id), ["a"]); assert.deepEqual(r.absent.map((x) => x.id), ["b"]);
});

test("profile comparison", () => {
  const c = compareSets(["a", "b"], ["b", "c"]);
  assert.deepEqual(c.onlyA, ["a"]); assert.deepEqual(c.onlyB, ["c"]); assert.deepEqual(c.both, ["b"]);
});

test("operation categories", () => {
  assert.equal(opCategory("mod_install"), "install"); assert.equal(opCategory("mods_folder_prepare"), "workspace");
  assert.equal(opCategory("mod_uninstall"), "uninstall"); assert.equal(opCategory("mod_repair"), "repair"); assert.equal(opCategory("file_backup"), null);
});
