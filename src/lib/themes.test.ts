import test from "node:test";
import assert from "node:assert/strict";
import { ACCENTS, BUILTIN, STANDARD, contrast, parseThemeJson, resolveTheme, themeToJson, themeVars, withAccent } from "./themes";

test("text stays readable on every built-in theme (WCAG AA)", () => {
  for (const t of BUILTIN) for (const bg of [t.tokens.bg, t.tokens.surface, t.tokens.sidebar]) assert.ok(contrast(t.tokens.text, bg) >= 7, `${t.id} ${bg}`);
});
test("text on the accent picks the readable side for every theme and accent choice", () => {
  const all = [...BUILTIN.map((t) => t.tokens), ...ACCENTS.map((a) => withAccent(STANDARD[0].tokens, a.hex))];
  for (const t of all) {
    const v = themeVars(t, { blackBg: false, glow: false, gradient: false });
    assert.ok(contrast(v["--on-ember"], v["--ember"]) >= 4.4, `${t.primary}: ${contrast(v["--on-ember"], v["--ember"])}`);
  }
});
test("an accent changes only the accent, and a bad one changes nothing", () => {
  const t = STANDARD[0].tokens, a = withAccent(t, "#2F8CFF");
  assert.equal(a.primary, "#2F8CFF");
  assert.deepEqual([a.bg, a.surface, a.text], [t.bg, t.surface, t.text]);
  for (const bad of ["", undefined, "blue", "#12", "#12345g"]) assert.equal(withAccent(t, bad), t);
});
test("unknown themes fall back to the default and theme files round-trip strictly", () => {
  assert.equal(resolveTheme("deleted", []).id, "forge");
  const j = themeToJson({ name: "Mine", tokens: STANDARD[1].tokens });
  const r = parseThemeJson(j);
  assert.ok(r.ok && r.tokens.primary === STANDARD[1].tokens.primary);
  assert.equal(parseThemeJson({ ...j, css: "x" }).ok, false);
});
