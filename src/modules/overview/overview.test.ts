import test from "node:test";
import assert from "node:assert/strict";
import { latestBackup, todos } from "./logic";

const inst = (id: number, valid: boolean, folderExists = valid) => ({ id, valid, folderExists, path: "D:\\Games\\GTAV", problems: [], installedMods: 0 }) as never;
const game = (...installations: never[]) => ({ id: "g", name: "Game", description: "", installations }) as never;
const bk = (kind: string, createdAt: string, verified = true) => ({ kind, createdAt, verified }) as never;

test("a healthy PC, or an empty one, has nothing to do", () => {
  assert.deepEqual(todos([], [], [], null), []);
  assert.deepEqual(todos([game(inst(1, true))], [{ status: "succeeded" } as never, { status: "rolled_back" } as never], [bk("backup", "2026-01-01")], null), []);
});
test("real problems are listed, most serious first", () => {
  const t = todos([game(inst(1, false), inst(2, false, true))], [{ status: "interrupted" } as never], [bk("backup", "a", false)], "2.0.1");
  assert.deepEqual(t.map((x) => x.id), ["ops", "inst-1", "inst-2", "unverified", "update"]);
  assert.equal(t[1].text, "D:\\Games\\GTAV");
  assert.ok(t[2].text.includes("files are missing"));
});
test("safety copies are not presented as the user's latest backup", () => {
  assert.equal(latestBackup([bk("safety", "2026-05-01")]), null);
  assert.equal(latestBackup([bk("backup", "2026-01-01"), bk("safety", "2026-05-01"), bk("backup", "2026-03-01")])?.createdAt, "2026-03-01");
});
