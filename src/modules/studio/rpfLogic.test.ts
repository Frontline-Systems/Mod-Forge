import test from "node:test";
import assert from "node:assert/strict";
import { breadcrumbs, countFiles, listDir, search, supportOf } from "./rpfLogic";
import type { RpfEntry } from "../../lib/api";

const e = (index: number, name: string, kind: RpfEntry["kind"], parent: number | null, children: number[], size = 0, supported = true): RpfEntry =>
  ({ index, name, path: name, kind, parent, children, offset: 0, storedSize: size, size, compressed: false, encrypted: false, supported, reason: null });
const tree: RpfEntry[] = [
  e(0, "", "directory", null, [1, 2, 3]),
  e(1, "zeta.txt", "binary", 0, [], 10),
  e(2, "common", "directory", 0, [4]),
  e(3, "Alpha.dat", "binary", 0, [], 5, false),
  e(4, "deep.meta", "binary", 2, [], 7),
];

test("folders are listed first, then files alphabetically", () => {
  assert.deepEqual(listDir(tree, 0).map((x) => x.name), ["common", "Alpha.dat", "zeta.txt"]);
  assert.deepEqual(listDir(tree, 99), []);
});
test("breadcrumbs run from the root to the folder", () => {
  assert.deepEqual(breadcrumbs(tree, 2).map((c) => c.name), ["Archive root", "common"]);
  assert.deepEqual(breadcrumbs(tree, 0).map((c) => c.name), ["Archive root"]);
});
test("a parent loop in damaged data cannot hang breadcrumbs", () => {
  const loop = [e(0, "", "directory", 1, [1]), e(1, "x", "directory", 0, [0])];
  assert.ok(breadcrumbs(loop, 1).length <= 64);
});
test("support labels say what can be done", () => {
  assert.equal(supportOf(tree[1]).label, "Extractable");
  assert.equal(supportOf(tree[3]).label, "Listed only");
  assert.equal(supportOf(tree[2]).label, "Folder");
});
test("counts include sub-folders and survive cycles", () => {
  assert.deepEqual(countFiles(tree, 0), { files: 3, bytes: 22 });
  assert.deepEqual(countFiles([e(0, "", "directory", null, [0])], 0), { files: 0, bytes: 0 });
});
test("search is case-insensitive and never returns the root", () => {
  assert.deepEqual(search(tree, "DEEP").map((x) => x.name), ["deep.meta"]);
  assert.deepEqual(search(tree, ""), []);
});
