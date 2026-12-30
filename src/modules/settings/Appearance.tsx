import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useApp } from "../../app/AppContext";
import { Icon, type IconName } from "../../components/Icon";
import { Button, Segmented, Switch } from "../../components/ui";
import { pickImage } from "../../lib/api";
import { useArtwork } from "../../lib/artwork";
import { Banner } from "../overview/Banner";
import { Scene } from "../overview/Scenes";
import {
  ACCENTS, NAME_RE, SEASONAL, STANDARD, activeSeason, contrast, newId, parseThemeJson, resolveTheme, themeToJson, writeCustomList,
  type CustomTheme, type ThemeDef, type Tokens,
} from "../../lib/themes";

type Tab = "themes" | "custom" | "banner" | "sidebar" | "interface" | "effects" | "access";
const TABS: { id: Tab; label: string; icon: IconName }[] = [
  { id: "themes", label: "Themes", icon: "palette" }, { id: "custom", label: "Custom Colours", icon: "sliders" }, { id: "banner", label: "Overview Banner", icon: "gamepad" },
  { id: "sidebar", label: "Sidebar", icon: "studio" }, { id: "interface", label: "Interface", icon: "grid" }, { id: "effects", label: "Visual Effects", icon: "layers" }, { id: "access", label: "Accessibility", icon: "info" },
];

export const SIDEBAR_DEFAULTS: [string, string][] = [["sidebar_layout", "grouped"], ["sidebar_width", "256"], ["sidebar_spacing", "normal"], ["sidebar_icons", "true"], ["sidebar_headings", "true"], ["sidebar_soon", "true"], ["sidebar_anim", "true"], ["sidebar_groups", ""], ["sidebar_collapsed", "false"]];

/** Defaults for "Restore" (must match the backend defaults). */
const THEME_DEFAULTS: [string, string][] = [["theme", "forge"], ["bg_style", "charcoal"], ["accent", ""], ["seasonal_auto", "false"], ["seasonal_dismissed", ""]];
const ALL_DEFAULTS: [string, string][] = [...THEME_DEFAULTS, ["density", "comfortable"], ["accent_glow", "false"], ["gradient_fx", "false"], ["page_transitions", "true"], ["animate_headers", "false"],
  ["seasonal_fx", "true"], ["sidebar_collapsed", "false"], ["sidebar_labels", "false"], ...SIDEBAR_DEFAULTS, ["ui_scale", "100"], ["card_radius", "10"], ["reduce_motion", "false"],
  ["banner_mode", "spotlight"], ["banner_image", ""], ["banner_pos_x", "50"], ["banner_pos_y", "50"], ["banner_brightness", "100"], ["banner_overlay", "25"], ["banner_height", "190"]];


/** A miniature of the ModForge window drawn from a theme's own tokens. */
export function Mock({ t, big, season }: { t: Tokens; big?: boolean; season?: ThemeDef["season"] }) {
  const line = (w: string, o = 0.5) => <i style={{ width: w, background: t.text, opacity: o }} />;
  return (
    <div className={`ap-mock ${big ? "big" : ""}`} style={{ background: t.bg, borderColor: t.border }} aria-hidden="true">
      <div className="ap-mock-side" style={{ background: t.sidebar, borderColor: t.border }}>
        <b style={{ background: t.primary }} />{line("80%")}{line("60%")}{line("72%")}{line("55%")}
      </div>
      <div className="ap-mock-main">
        <div className="ap-mock-hero" style={{ background: `linear-gradient(110deg, ${t.primary}, ${t.secondary} 60%, ${t.bg})` }}>{season && <Scene kind={season} />}</div>
        <div className="ap-mock-row">{[0, 1, 2, 3].map((k) => <span key={k} style={{ background: t.surface, borderColor: k === 0 ? t.primary : t.border }}><i style={{ background: t.text, opacity: 0.55 }} /><em style={{ background: k === 0 ? t.primary : t.secondary }} /></span>)}</div>
        <div className="ap-mock-row two"><span style={{ background: t.surface, borderColor: t.border }}>{line("70%", .45)}{line("50%", .3)}</span><span style={{ background: t.surface, borderColor: t.border }}><em style={{ background: t.primary, width: "60%" }} />{line("45%", .3)}</span></div>
      </div>
    </div>
  );
}

/** Tiny diagram of a sidebar layout, drawn in the current theme colours. */
function LayoutMini({ kind }: { kind: "grouped" | "expandable" | "compact" }) {
  const rows: [string, boolean][] = kind === "grouped" ? [["h", false], ["i", true], ["i", false], ["h", false], ["i", false], ["i", false]] : kind === "expandable" ? [["i", false], ["i", false], ["g", false], ["s", true], ["s", false], ["g", false]] : [["i", true], ["i", false], ["d", false], ["i", false], ["i", false], ["d", false]];
  return <span className="sbp-mini" aria-hidden="true">{rows.map(([k, on], i) => <i key={i} className={`k-${k} ${on ? "on" : ""}`} />)}</span>;
}

function Slider({ label, value, min, max, step = 1, unit = "", onCommit }: { label: string; value: number; min: number; max: number; step?: number; unit?: string; onCommit: (v: number) => void }) {
  const [v, setV] = useState(value);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => setV(value), [value]);
  return (
    <label className="ap-slider"><span>{label}</span>
      <input type="range" min={min} max={max} step={step} value={v} aria-label={label}
        onChange={(e) => { const n = Number(e.target.value); setV(n); clearTimeout(timer.current); timer.current = setTimeout(() => onCommit(n), 120); }} />
      <b>{v}{unit}</b></label>
  );
}

function Toggle({ icon, label, hint, on, set }: { icon: IconName; label: string; hint: string; on: boolean; set: (v: boolean) => void }) {
  return <div className="ap-tog"><span><Icon name={icon} size={18} /></span><div><strong>{label}</strong><small>{hint}</small></div><Switch label={label} checked={on} onChange={set} /></div>;
}
const Row = ({ label, children }: { label: string; children: ReactNode }) => <div className="ap-qrow"><span>{label}</span>{children}</div>;
const Head = ({ icon, title, sub, small }: { icon: IconName; title: string; sub?: string; small?: boolean }) => <div className={`ap-phead ${small ? "small" : ""}`}><Icon name={icon} size={small ? 24 : 28} /><div><h2>{title}</h2>{sub && <p>{sub}</p>}</div></div>;

export function Appearance() {
  const { settings: s, setSetting, setSettings, customThemes, preview, setPreview, active, notify } = useApp();
  const { art } = useArtwork();
  const [tab, setTab] = useState<Tab>("themes");
  const accentTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const savedId = useMemo(() => resolveTheme(s.theme, customThemes).id, [s.theme, customThemes]);
  const seasonNow = activeSeason(new Date());
  useEffect(() => () => setPreview(null), [setPreview]);
  const heroes = useMemo(() => Object.values(art).map((a) => a.hero ?? a.banner).filter(Boolean) as string[], [art]);

  // Choosing a theme by hand also stops automatic seasonal switching for the rest of the current season.
  const apply = async (id: string) => {
    setPreview(null);
    await setSettings([["theme", id], ["seasonal_dismissed", seasonNow?.key ?? ""]]);
  };
  const on = (k: string) => s[k] === "true";
  const flag = (k: string) => (v: boolean) => void setSetting(k, String(v));
  const num = (k: string) => (v: number) => void setSetting(k, String(v));

  function ThemeCard({ t }: { t: ThemeDef }) {
    const isOn = savedId === t.id, peek = preview === t.id;
    return (
      <article className={`ap-card ${isOn ? "on" : ""} ${peek ? "peek" : ""}`} aria-label={t.label}>
        <Mock t={t.tokens} season={t.season} />
        {isOn && <span className="ap-tick" title="Selected"><Icon name="check" size={14} /></span>}
        <div className="ap-card-title"><strong>{t.label}</strong>{t.isDefault && <span className="ap-default">DEFAULT</span>}</div>
        <p>{t.blurb}</p>
        <div className="ap-sw">{t.swatches.map((c) => <i key={c} style={{ background: c }} title={c} />)}</div>
        <div className="ap-card-btns">
          <button onClick={() => setPreview(peek ? null : t.id)}><Icon name="search" size={14} />{peek ? "Stop preview" : "Preview"}</button>
          <button className={isOn ? "applied" : ""} disabled={isOn} onClick={() => void apply(t.id)}>{isOn ? <><Icon name="check" size={14} />Applied</> : "Apply"}</button>
        </div>
      </article>
    );
  }

  return (
    <div className="ap">
      <div className="ap-left">
        <div className="ap-tabs" role="tablist" aria-label="Appearance sections">
          {TABS.map((t) => <button key={t.id} role="tab" aria-selected={tab === t.id} className={tab === t.id ? "on" : ""} onClick={() => setTab(t.id)}><Icon name={t.icon} size={17} />{t.label}</button>)}
        </div>

        {tab === "themes" && <>
          <section className="ap-panel"><Head icon="layers" title="Standard Themes" sub="Choose from our official ModForge themes. Each theme changes the look and feel across the entire application." />
            <div className="ap-grid">{STANDARD.map((t) => <ThemeCard key={t.id} t={t} />)}</div></section>
          <section className="ap-panel"><Head icon="sliders" title="Accent colour" sub="Used for buttons, the current page and focus. Applies to every standard theme." />
            <div className="accents" role="radiogroup" aria-label="Accent colour">
              <button role="radio" aria-checked={!s.accent} onClick={() => void setSetting("accent", "")}><i style={{ background: resolveTheme(s.theme, customThemes).tokens.primary }} />From theme</button>
              {ACCENTS.map((a) => <button key={a.hex} role="radio" aria-checked={s.accent === a.hex} onClick={() => void setSetting("accent", a.hex)}><i style={{ background: a.hex }} />{a.label}</button>)}
              <label className="accent-own"><input type="color" aria-label="Your own accent colour" value={s.accent || active.tokens.primary} onChange={(e) => { clearTimeout(accentTimer.current); const v = e.target.value.toUpperCase(); accentTimer.current = setTimeout(() => void setSetting("accent", v), 200); }} />Your own</label>
            </div></section>
          <section className="ap-panel"><Head icon="clock" title="Seasonal Themes" sub="Free all year round. Pick one any time, or let ModForge switch automatically." />
            <div className="ap-grid">{SEASONAL.map((t) => <ThemeCard key={t.id} t={t} />)}</div>
            <div className="ap-rows" style={{ marginTop: 12 }}>
              <Toggle icon="refresh" label="Switch seasonal themes automatically" hint="Off by default. Uses Halloween from 20 Oct to 1 Nov, Christmas from 15 to 26 Dec and New Year from 27 Dec to 3 Jan, then returns to your own theme." on={on("seasonal_auto")} set={flag("seasonal_auto")} />
              <Toggle icon="layers" label="Seasonal visual effects" hint="Fog, snow, lights and sparkle while a seasonal theme is showing. They never block clicks." on={on("seasonal_fx")} set={flag("seasonal_fx")} />
            </div></section>
          {customThemes.length > 0 && <section className="ap-panel"><Head icon="sliders" title="My Themes" sub="Your own custom themes." />
            <div className="ap-grid">{customThemes.map((c) => <ThemeCard key={c.id} t={resolveTheme(`custom:${c.id}`, customThemes)} />)}</div></section>}
          {preview && <div className="ap-previewbar">Previewing {resolveTheme(preview, customThemes).label}. It isn't saved until you press Apply.<Button small onClick={() => void apply(preview)}>Apply</Button><Button small variant="quiet" onClick={() => setPreview(null)}>Cancel</Button></div>}
        </>}

        {tab === "custom" && <CustomThemes />}

        {tab === "banner" && <section className="ap-panel"><Head icon="gamepad" title="Overview Banner" sub="The banner works on its own and does not change with the theme." />
          <div className="ap-banner-prev" style={{ height: Number(s.banner_height) }}><Banner heroes={heroes} /><div className="ap-banner-label">Preview</div></div>
          <div className="ap-modes" role="radiogroup" aria-label="Banner source">
            {([["spotlight", "Selected game", "Follows the game you pick on the Overview."], ["original", "ModForge Original", "Our sunset city skyline."], ["installed", "Installed game artwork", "Artwork of your first installed game."], ["rotating", "Rotating game artwork", "Cycles through your games."], ["seasonal", "Seasonal artwork", "Halloween, Christmas or New Year scenes."], ["custom", "Custom local image", "Your own PNG, JPEG or WebP, up to 4K."], ["off", "Disable banner", "Just the welcome text."]] as const).map(([id, name, hint]) => (
              <button key={id} role="radio" aria-checked={s.banner_mode === id} className={s.banner_mode === id ? "on" : ""} onClick={() => void setSetting("banner_mode", id)}><strong>{name}</strong><small>{hint}</small></button>))}
          </div>
          {s.banner_mode === "custom" && <div className="row" style={{ gap: 10, margin: "10px 0" }}>
            <Button onClick={async () => { try { const p = await pickImage(); if (p) await setSetting("banner_image", p); } catch (e) { notify("error", String(e)); } }}>Choose image…</Button>
            <span className="muted small mono" style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{s.banner_image || "No image chosen."}</span>
            {s.banner_image && <Button small variant="quiet" onClick={() => void setSetting("banner_image", "")}>Remove</Button>}</div>}
          {(s.banner_mode === "installed" || s.banner_mode === "rotating") && heroes.length === 0 && <p className="muted small">No game artwork is available yet, so the original banner is shown.</p>}
          <div className="ap-sliders">
            <Slider label="Horizontal position" value={Number(s.banner_pos_x)} min={0} max={100} unit="%" onCommit={num("banner_pos_x")} />
            <Slider label="Vertical position" value={Number(s.banner_pos_y)} min={0} max={100} unit="%" onCommit={num("banner_pos_y")} />
            <Slider label="Brightness" value={Number(s.banner_brightness)} min={40} max={140} unit="%" onCommit={num("banner_brightness")} />
            <Slider label="Overlay darkness" value={Number(s.banner_overlay)} min={0} max={80} unit="%" onCommit={num("banner_overlay")} />
            <Slider label="Banner height" value={Number(s.banner_height)} min={120} max={360} step={10} unit="px" onCommit={num("banner_height")} />
          </div>
          <p className="faint small">Images are never stretched: they fill the banner and crop. Large images are read once and kept in memory while ModForge is open.</p></section>}

        {tab === "sidebar" && <section className="ap-panel"><Head icon="studio" title="Sidebar" sub="How the main navigation looks and behaves. Changes apply straight away and are remembered." />
          <div className="sbp-layouts" role="radiogroup" aria-label="Sidebar layout">
            {([["grouped", "A", "Grouped", "Labelled categories. The default."], ["expandable", "B", "Expandable", "Collapsible groups that remember how you left them."], ["compact", "C", "Compact", "No headings, subtle dividers."]] as const).map(([id, letter, name, hint]) => (
              <button key={id} role="radio" aria-checked={s.sidebar_layout === id} className={s.sidebar_layout === id ? "on" : ""} onClick={() => void setSetting("sidebar_layout", id)}>
                <LayoutMini kind={id} /><strong>{letter} · {name}</strong><small>{hint}</small></button>))}
          </div>
          <div className="ap-rows" style={{ marginTop: 14 }}>
            <Row label="Navigation spacing"><Segmented label="Navigation spacing" value={s.sidebar_spacing as "tight" | "normal" | "roomy"} onChange={(v) => void setSetting("sidebar_spacing", v)} options={[{ value: "tight", label: "Tight" }, { value: "normal", label: "Normal" }, { value: "roomy", label: "Roomy" }]} /></Row>
            <div className="ap-sliders"><Slider label="Sidebar width" value={Number(s.sidebar_width)} min={200} max={320} step={4} unit="px" onCommit={num("sidebar_width")} /></div>
            <Toggle icon="grid" label="Collapsed (icons only)" hint="A narrow sidebar with icons and tooltips. Settings always shows its full list." on={on("sidebar_collapsed")} set={flag("sidebar_collapsed")} />
            <Toggle icon="layers" label="Show icons" hint="Icons beside each destination. Always shown while the sidebar is collapsed." on={on("sidebar_icons")} set={flag("sidebar_icons")} />
            <Toggle icon="info" label="Show section headings" hint="Category names in the Grouped layout. Expandable groups always keep their headings; Compact has none." on={on("sidebar_headings")} set={flag("sidebar_headings")} />
            <Toggle icon="clock" label="Show planned modules" hint="Modules that are not built yet, marked with the phase they are planned for." on={on("sidebar_soon")} set={flag("sidebar_soon")} />
            <Toggle icon="refresh" label="Sidebar animations" hint="Smooth expand, collapse and resize. Reduce motion in Accessibility turns these off too." on={on("sidebar_anim")} set={flag("sidebar_anim")} />
          </div>
          <div className="row" style={{ marginTop: 12 }}><Button small variant="quiet" onClick={() => void setSettings(SIDEBAR_DEFAULTS).then(() => notify("ok", "Sidebar settings restored to defaults."))}>Restore sidebar defaults</Button></div>
          <p className="faint small">The sidebar uses the colours of the selected theme, including seasonal themes. Your layout choice is kept when you change theme.</p></section>}

        {tab === "interface" && <section className="ap-panel"><Head icon="grid" title="Interface Customisation" sub="Layout and density. These are separate from the theme." />
          <div className="ap-rows">
            <Row label="Background"><Segmented label="Background mode" value={s.bg_style as "charcoal" | "black"} onChange={(v) => void setSetting("bg_style", v)} options={[{ value: "charcoal", label: "Charcoal" }, { value: "black", label: "True black" }]} /></Row>
            <Row label="Display density"><Segmented label="Density" value={s.density as "comfortable" | "compact"} onChange={(v) => void setSetting("density", v)} options={[{ value: "comfortable", label: "Comfortable" }, { value: "compact", label: "Compact" }]} /></Row>
            <div className="ap-sliders"><Slider label="Interface scale" value={Number(s.ui_scale)} min={90} max={125} step={5} unit="%" onCommit={num("ui_scale")} />
              <Slider label="Card corner radius" value={Number(s.card_radius)} min={4} max={20} unit="px" onCommit={num("card_radius")} /></div>
          </div></section>}

        {tab === "effects" && <section className="ap-panel"><Head icon="layers" title="Visual Effects" sub="Decoration only. None of it changes how ModForge works." />
          <div className="ap-rows">
            <Toggle icon="layers" label="Accent glow effects" hint="Soft glow around active items, buttons and cards." on={on("accent_glow")} set={flag("accent_glow")} />
            <Toggle icon="palette" label="Gradient effects" hint="Colour gradients in banners, panels and the sidebar." on={on("gradient_fx")} set={flag("gradient_fx")} />
            <Toggle icon="refresh" label="Page transition animations" hint="A short fade when you move between pages." on={on("page_transitions")} set={flag("page_transitions")} />
            <Toggle icon="up" label="Animated page heading underline" hint="The line animation under page titles." on={on("animate_headers")} set={flag("animate_headers")} />
            <Toggle icon="clock" label="Seasonal visual effects" hint="Fog, snow, lights and sparkle with seasonal themes." on={on("seasonal_fx")} set={flag("seasonal_fx")} />
          </div></section>}

        {tab === "access" && <section className="ap-panel"><Head icon="info" title="Accessibility" sub="Options for comfort and readability." />
          <div className="ap-rows">
            <Toggle icon="x" label="Reduce motion" hint="Turns off all decorative animation, including seasonal effects, page transitions and rotating banners." on={on("reduce_motion")} set={flag("reduce_motion")} />
            <Row label="Display density"><Segmented label="Density" value={s.density as "comfortable" | "compact"} onChange={(v) => void setSetting("density", v)} options={[{ value: "comfortable", label: "Comfortable" }, { value: "compact", label: "Compact" }]} /></Row>
            <div className="ap-sliders"><Slider label="Interface scale" value={Number(s.ui_scale)} min={90} max={125} step={5} unit="%" onCommit={num("ui_scale")} /></div>
          </div>
          <p className="faint small">Keyboard focus is always shown with a visible outline in the theme's accent colour. Custom themes warn you when text would be hard to read.</p></section>}
      </div>

      <aside className="ap-right">
        <section className="ap-live"><div className="ap-live-banner" style={{ height: 96 }}><Banner heroes={heroes} /></div>
          <Mock t={active.tokens} big season={active.season} />
          <div className="ap-live-text"><strong>LIVE PREVIEW</strong><small>{preview ? `Previewing ${active.label}` : `${active.label} is showing now.`}</small></div></section>
        <section className="ap-panel"><Head small icon="gear" title="Quick Settings" />
          <div className="ap-rows">
            <Row label="Background"><Segmented label="Background mode" value={s.bg_style as "charcoal" | "black"} onChange={(v) => void setSetting("bg_style", v)} options={[{ value: "charcoal", label: "Charcoal" }, { value: "black", label: "Black" }]} /></Row>
            <Row label="Display density"><Segmented label="Density" value={s.density as "comfortable" | "compact"} onChange={(v) => void setSetting("density", v)} options={[{ value: "comfortable", label: "Comfortable" }, { value: "compact", label: "Compact" }]} /></Row>
            {[["accent_glow", "Accent glow effects"], ["gradient_fx", "Gradient effects"], ["page_transitions", "Page transitions"], ["animate_headers", "Animate headers"], ["seasonal_fx", "Seasonal effects"], ["reduce_motion", "Reduce motion"]].map(([k, l]) =>
              <Row key={k} label={l}><Switch label={l} checked={on(k)} onChange={flag(k)} /></Row>)}
          </div></section>
        <div className="ap-restore">
          <button onClick={() => { setPreview(null); void setSettings(THEME_DEFAULTS).then(() => notify("ok", "Theme settings restored to Forge Red.")); }}><Icon name="refresh" size={16} />Restore Theme Defaults</button>
          <button className="hot" onClick={() => { setPreview(null); void setSettings(ALL_DEFAULTS).then(() => notify("ok", "Appearance restored to defaults. Your saved custom themes were kept.")); }}><Icon name="refresh" size={16} />Restore All Appearance</button>
        </div>
      </aside>
    </div>
  );
}

// ---------------- Custom theme creator ----------------
const BLANK: Tokens = { ...STANDARD[0].tokens };
const FIELDS: { k: keyof Tokens; label: string }[] = [
  { k: "primary", label: "Primary accent" }, { k: "secondary", label: "Secondary accent" }, { k: "bg", label: "Application background" }, { k: "surface", label: "Card background" },
  { k: "sidebar", label: "Sidebar background" }, { k: "border", label: "Border" }, { k: "text", label: "Text" },
];

function CustomThemes() {
  const { settings, setSettings, customThemes, notify } = useApp();
  const [draft, setDraft] = useState<{ id: string | null; name: string; tokens: Tokens }>({ id: null, name: "My theme", tokens: BLANK });
  const [confirmDel, setConfirmDel] = useState<string | null>(null);
  const file = useRef<HTMLInputElement>(null);
  const t = draft.tokens;
  const nameOk = NAME_RE.test(draft.name.trim());
  const c1 = contrast(t.text, t.bg), c2 = contrast(t.text, t.surface);
  const lowContrast = Math.min(c1, c2) < 4.5;
  const save = (list: CustomTheme[], extra: [string, string][] = []) => setSettings([["custom_themes", writeCustomList(list)], ...extra]);

  async function saveDraft(asCopy: boolean) {
    if (!nameOk) { notify("error", "Use 1–40 letters, numbers, spaces or - _ . & ' for the name."); return; }
    if (customThemes.length >= 24 && (asCopy || !draft.id)) { notify("error", "You can keep up to 24 custom themes."); return; }
    const name = draft.name.trim();
    const id = !asCopy && draft.id ? draft.id : newId(name);
    const next = !asCopy && draft.id ? customThemes.map((c) => (c.id === id ? { id, name, tokens: t } : c)) : [...customThemes, { id, name, tokens: t }];
    await save(next, [["theme", `custom:${id}`]]);
    setDraft({ id, name, tokens: t });
    notify("ok", `Saved “${name}” and applied it.`);
  }
  const download = (c: CustomTheme) => {
    const blob = new Blob([JSON.stringify(themeToJson(c), null, 2)], { type: "application/json" });
    const a = document.createElement("a"); a.href = URL.createObjectURL(blob); a.download = `${c.name.replace(/[^\p{L}\p{N} _-]/gu, "")}.modforge-theme.json`; a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 2000);
  };
  const copy = async (c: CustomTheme) => { try { await navigator.clipboard.writeText(JSON.stringify(themeToJson(c), null, 2)); notify("ok", "Theme copied to the clipboard."); } catch { notify("error", "Could not copy. Use Export instead."); } };
  async function importFile(f: File | undefined) {
    if (!f) return;
    try {
      if (f.size > 16 * 1024) throw new Error("That file is too large to be a ModForge theme.");
      const r = parseThemeJson(JSON.parse(await f.text()));
      if (!r.ok) throw new Error(r.error);
      if (customThemes.length >= 24) throw new Error("You can keep up to 24 custom themes.");
      const id = newId(r.name);
      await save([...customThemes, { id, name: r.name, tokens: r.tokens }]);
      notify("ok", `Imported “${r.name}”. Nothing was applied yet.`);
    } catch (e) { notify("error", e instanceof SyntaxError ? "That file is not valid JSON." : e instanceof Error ? e.message : String(e)); }
    if (file.current) file.current.value = "";
  }
  async function remove(c: CustomTheme) {
    setConfirmDel(null);
    await save(customThemes.filter((x) => x.id !== c.id), settings.theme === `custom:${c.id}` ? [["theme", "forge"]] : []);
    if (draft.id === c.id) setDraft({ id: null, name: "My theme", tokens: BLANK });
  }

  return (
    <section className="ap-panel"><Head icon="sliders" title="Custom Colours" sub="Build your own theme. Themes are plain colour settings. Imported files can't contain code." />
      <div className="ap-editor">
        <div className="ap-fields">
          <label className="ap-name">Theme name<input className="input" value={draft.name} maxLength={40} onChange={(e) => setDraft({ ...draft, name: e.target.value })} aria-invalid={!nameOk} /></label>
          {FIELDS.map((f) => <label key={f.k} className="ap-color"><span>{f.label}</span><input type="color" aria-label={f.label} value={t[f.k] as string} onChange={(e) => setDraft({ ...draft, tokens: { ...t, [f.k]: e.target.value } })} /><code>{(t[f.k] as string).toUpperCase()}</code></label>)}
          <div className="ap-sliders"><Slider label="Glow intensity" value={t.glow} min={0} max={100} onCommit={(v) => setDraft((d) => ({ ...d, tokens: { ...d.tokens, glow: v } }))} />
            <Slider label="Gradient intensity" value={t.gradient} min={0} max={100} onCommit={(v) => setDraft((d) => ({ ...d, tokens: { ...d.tokens, gradient: v } }))} /></div>
          {lowContrast && <p className="ap-warn">Text is hard to read on these backgrounds (contrast {Math.min(c1, c2).toFixed(1)}:1; aim for 4.5:1 or more).</p>}
        </div>
        <div className="ap-editor-prev"><Mock t={t} big /><div className="ap-swlist">{[t.bg, t.surface, t.primary, t.secondary].map((c) => <i key={c} style={{ background: c }} />)}</div></div>
      </div>
      <div className="row" style={{ gap: 10, margin: "14px 0", flexWrap: "wrap" }}>
        <Button onClick={() => void saveDraft(false)}>{draft.id ? "Save changes" : "Save & apply"}</Button>
        {draft.id && <Button variant="quiet" onClick={() => void saveDraft(true)}>Save as copy</Button>}
        <Button variant="quiet" onClick={() => setDraft({ id: null, name: "My theme", tokens: BLANK })}>New theme</Button>
        <Button variant="quiet" onClick={() => file.current?.click()}>Import…</Button>
        <input ref={file} type="file" accept=".json,application/json" hidden onChange={(e) => void importFile(e.target.files?.[0])} />
      </div>
      <h3 className="ap-sub">Saved custom themes</h3>
      {customThemes.length === 0 ? <p className="muted small">None yet. Save one above, or import a theme file.</p> : (
        <div className="ap-list">{customThemes.map((c) => (
          <div key={c.id} className="ap-list-row">
            <span className="ap-swlist">{[c.tokens.bg, c.tokens.surface, c.tokens.primary, c.tokens.secondary].map((x) => <i key={x} style={{ background: x }} />)}</span>
            <strong>{c.name}{settings.theme === `custom:${c.id}` && <em className="ap-default" style={{ marginLeft: 8 }}>IN USE</em>}</strong>
            <span className="ap-list-btns">
              <Button small onClick={() => void setSettings([["theme", `custom:${c.id}`]])}>Apply</Button>
              <Button small variant="quiet" onClick={() => setDraft({ id: c.id, name: c.name, tokens: c.tokens })}>Edit</Button>
              <Button small variant="quiet" onClick={() => { const name = `${c.name} copy`.slice(0, 40); void save([...customThemes, { id: newId(name), name, tokens: c.tokens }]); }}>Duplicate</Button>
              <Button small variant="quiet" onClick={() => download(c)}>Export</Button>
              <Button small variant="quiet" onClick={() => void copy(c)}>Copy</Button>
              {confirmDel === c.id ? <><Button small variant="danger" onClick={() => void remove(c)}>Delete</Button><Button small variant="quiet" onClick={() => setConfirmDel(null)}>Keep</Button></> : <Button small variant="quiet" onClick={() => setConfirmDel(c.id)}>Delete</Button>}
            </span>
          </div>))}</div>)}
    </section>
  );
}
