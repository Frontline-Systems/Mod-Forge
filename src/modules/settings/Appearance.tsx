import { useEffect, useState } from "react";
import { useApp } from "../../app/AppContext";
import { Icon, type IconName } from "../../components/Icon";
import { Button, Segmented, Switch } from "../../components/ui";
import { THEMES, customTheme, themeById, validHex, type ThemeDef } from "../../lib/themes";

type Tab = "themes" | "custom" | "interface" | "effects" | "access";
const TABS: { id: Tab; label: string; icon: IconName }[] = [
  { id: "themes", label: "Themes", icon: "palette" },
  { id: "custom", label: "Custom Theme", icon: "sliders" },
  { id: "interface", label: "Interface", icon: "grid" },
  { id: "effects", label: "Visual Effects", icon: "layers" },
  { id: "access", label: "Accessibility", icon: "info" },
];
const SEASONAL = ["Halloween", "Christmas", "New Year"];

/** A small mock of the app drawn in a theme's own colours. */
function Mock({ t, big }: { t: Pick<ThemeDef, "bg" | "surface" | "accent" | "hot">; big?: boolean }) {
  return (
    <div className={`ap-mock ${big ? "big" : ""}`} style={{ background: t.bg }} aria-hidden="true">
      <div className="ap-mock-side" style={{ background: t.surface }}><i style={{ background: t.accent }} /><i /><i /><i /></div>
      <div className="ap-mock-main">
        <div className="ap-mock-hero" style={{ background: `linear-gradient(110deg, ${t.accent}, ${t.hot} 55%, ${t.bg})` }} />
        <div className="ap-mock-row">{[0, 1, 2, 3].map((k) => <b key={k} style={{ background: t.surface, borderColor: k === 0 ? t.accent : "transparent" }} />)}</div>
        <div className="ap-mock-row"><b style={{ background: t.surface }} /><b style={{ background: t.surface }} /></div>
      </div>
    </div>
  );
}

export function Appearance() {
  const { settings, setSetting } = useApp();
  const [tab, setTab] = useState<Tab>("themes");
  const [preview, setPreview] = useState<string | null>(null);
  const applied = settings.theme === "charcoal" || settings.theme === "black" ? "forge" : settings.theme;
  const customOk = validHex(settings.custom_accent) && validHex(settings.custom_bg);
  const [cAccent, setCAccent] = useState(validHex(settings.custom_accent) ? settings.custom_accent : "#E51E35");
  const [cBg, setCBg] = useState(validHex(settings.custom_bg) ? settings.custom_bg : "#101014");

  // Previewing shows a theme without saving it; leaving the page puts the saved theme back.
  useEffect(() => {
    if (!preview) return;
    const el = document.documentElement;
    el.dataset.theme = preview;
    el.style.removeProperty("--bg");
    return () => { el.dataset.theme = settings.theme; };
  }, [preview, settings.theme]);

  const shown: Pick<ThemeDef, "bg" | "surface" | "accent" | "hot"> =
    preview ? themeById(preview) : applied === "custom" && customOk ? customTheme(settings.custom_accent, settings.custom_bg) : themeById(applied);
  const apply = async (id: string) => { setPreview(null); await setSetting("theme", id); };

  async function restoreTheme() {
    setPreview(null);
    await setSetting("theme", "forge"); await setSetting("bg_style", "charcoal");
    await setSetting("custom_accent", ""); await setSetting("custom_bg", "");
  }
  async function restoreAll() {
    await restoreTheme();
    await setSetting("density", "comfortable"); await setSetting("accent_glow", "true");
    await setSetting("page_transitions", "true"); await setSetting("animate_headers", "true"); await setSetting("reduce_motion", "false");
  }
  async function applyCustom() {
    await setSetting("custom_accent", cAccent); await setSetting("custom_bg", cBg); await setSetting("theme", "custom"); setPreview(null);
  }

  const toggles: { key: string; label: string; icon: IconName; hint: string }[] = [
    { key: "accent_glow", label: "Accent Glow Effects", icon: "layers", hint: "Soft glow around active items, buttons and cards." },
    { key: "page_transitions", label: "Page Transitions", icon: "refresh", hint: "A short fade when you move between pages." },
    { key: "animate_headers", label: "Animate Headers", icon: "up", hint: "The line animation under page titles." },
  ];
  const Toggle = ({ k }: { k: string }) => {
    const d = toggles.find((x) => x.key === k)!;
    return <div className="ap-tog"><span><Icon name={d.icon} size={18} /></span><div><strong>{d.label}</strong><small>{d.hint}</small></div><Switch label={d.label} checked={settings[k] === "true"} onChange={(v) => setSetting(k, String(v))} /></div>;
  };

  return (
    <div className="ap">
      <div className="ap-left">
        <div className="ap-tabs" role="tablist">
          {TABS.map((t) => <button key={t.id} role="tab" aria-selected={tab === t.id} className={tab === t.id ? "on" : ""} onClick={() => setTab(t.id)}><Icon name={t.icon} size={17} />{t.label}</button>)}
        </div>

        {tab === "themes" && (
          <section className="ap-panel">
            <div className="ap-phead"><Icon name="layers" size={28} /><div><h2>Standard Themes</h2><p>Choose from our official ModForge themes. Each theme changes the look and feel across the entire application.</p></div></div>
            <div className="ap-grid">
              {THEMES.map((t) => {
                const on = applied === t.id;
                return (
                  <article key={t.id} className={`ap-card ${on ? "on" : ""} ${preview === t.id ? "peek" : ""}`}>
                    <Mock t={t} />
                    {on && <span className="ap-tick"><Icon name="check" size={14} /></span>}
                    <div className="ap-card-title"><strong>{t.label}</strong>{t.isDefault && <span className="ap-default">DEFAULT</span>}</div>
                    <p>{t.blurb}</p>
                    <div className="ap-sw">{t.swatches.map((c) => <i key={c} style={{ background: c }} title={c} />)}</div>
                    <div className="ap-card-btns">
                      <button onClick={() => setPreview(preview === t.id ? null : t.id)}><Icon name="search" size={14} />{preview === t.id ? "Stop preview" : "Preview"}</button>
                      <button className={on ? "applied" : ""} disabled={on} onClick={() => void apply(t.id)}>{on ? <><Icon name="check" size={14} />Applied</> : "Apply"}</button>
                    </div>
                  </article>
                );
              })}
            </div>
            {preview && <div className="ap-previewbar">Previewing {themeById(preview).label}. It isn't saved until you press Apply.<Button small onClick={() => void apply(preview)}>Apply</Button><Button small variant="quiet" onClick={() => setPreview(null)}>Cancel</Button></div>}
          </section>
        )}

        {tab === "custom" && (
          <section className="ap-panel">
            <div className="ap-phead"><Icon name="sliders" size={28} /><div><h2>Custom Theme</h2><p>Pick your own accent and background colours. The surfaces and highlight are worked out from them.</p></div></div>
            <div className="ap-custom">
              <label>Accent colour<input type="color" value={cAccent} onChange={(e) => setCAccent(e.target.value)} /><span className="mono">{cAccent.toUpperCase()}</span></label>
              <label>Background colour<input type="color" value={cBg} onChange={(e) => setCBg(e.target.value)} /><span className="mono">{cBg.toUpperCase()}</span></label>
              <div className="ap-custom-prev"><Mock t={customTheme(cAccent, cBg)} big /></div>
            </div>
            <div className="row" style={{ gap: 10, marginTop: 14 }}>
              <Button onClick={() => void applyCustom()}>{applied === "custom" ? "Update custom theme" : "Apply custom theme"}</Button>
              <span className="faint small">Choose a fairly dark background so text stays readable.</span>
            </div>
          </section>
        )}

        {tab === "interface" && (
          <section className="ap-panel">
            <div className="ap-phead"><Icon name="grid" size={28} /><div><h2>Interface</h2><p>How dense and how dark the app looks.</p></div></div>
            <div className="ap-rows">
              <div className="ap-qrow"><span>Background Style</span><Segmented label="Background style" value={settings.bg_style as "charcoal" | "black"} onChange={(v) => setSetting("bg_style", v)} options={[{ value: "charcoal", label: "Charcoal" }, { value: "black", label: "Black" }]} /></div>
              <div className="ap-qrow"><span>Display Density</span><Segmented label="Density" value={settings.density as "comfortable" | "compact"} onChange={(v) => setSetting("density", v)} options={[{ value: "comfortable", label: "Comfortable" }, { value: "compact", label: "Compact" }]} /></div>
              <Toggle k="page_transitions" />
            </div>
          </section>
        )}

        {tab === "effects" && (
          <section className="ap-panel">
            <div className="ap-phead"><Icon name="layers" size={28} /><div><h2>Visual Effects</h2><p>Turn decoration on or off. None of these affect how ModForge works.</p></div></div>
            <div className="ap-rows"><Toggle k="accent_glow" /><Toggle k="animate_headers" /><Toggle k="page_transitions" /></div>
          </section>
        )}

        {tab === "access" && (
          <section className="ap-panel">
            <div className="ap-phead"><Icon name="info" size={28} /><div><h2>Accessibility</h2><p>Options for comfort and readability.</p></div></div>
            <div className="ap-rows">
              <div className="ap-tog"><span><Icon name="x" size={18} /></span><div><strong>Reduce Motion</strong><small>Turns off animations and transitions.</small></div><Switch label="Reduce motion" checked={settings.reduce_motion === "true"} onChange={(v) => setSetting("reduce_motion", String(v))} /></div>
              <div className="ap-qrow"><span>Display Density</span><Segmented label="Density" value={settings.density as "comfortable" | "compact"} onChange={(v) => setSetting("density", v)} options={[{ value: "comfortable", label: "Comfortable" }, { value: "compact", label: "Compact" }]} /></div>
              <Toggle k="accent_glow" />
            </div>
          </section>
        )}
      </div>

      <aside className="ap-right">
        <section className="ap-live">
          <Mock t={shown} big />
          <div className="ap-live-text"><strong>LIVE PREVIEW</strong><small>{preview ? `Previewing ${themeById(preview).label}` : "See how your selected theme looks across ModForge."}</small></div>
        </section>
        <section className="ap-panel">
          <div className="ap-phead small"><Icon name="clock" size={24} /><div><h2>Seasonal Themes</h2><p>Seasonal themes with unique visuals and effects.</p></div></div>
          <div className="ap-season">{SEASONAL.map((n) => <div key={n} className="ap-season-card" title="Coming soon"><Icon name="lock" size={18} /><strong>{n}</strong><small>Coming soon</small></div>)}</div>
        </section>
        <section className="ap-panel">
          <div className="ap-phead small"><Icon name="gear" size={24} /><div><h2>Quick Settings</h2></div></div>
          <div className="ap-rows">
            <div className="ap-qrow"><span>Background Style</span><Segmented label="Background style" value={settings.bg_style as "charcoal" | "black"} onChange={(v) => setSetting("bg_style", v)} options={[{ value: "charcoal", label: "Charcoal" }, { value: "black", label: "Black" }]} /></div>
            <div className="ap-qrow"><span>Display Density</span><Segmented label="Density" value={settings.density as "comfortable" | "compact"} onChange={(v) => setSetting("density", v)} options={[{ value: "comfortable", label: "Comfortable" }, { value: "compact", label: "Compact" }]} /></div>
            {["accent_glow", "page_transitions", "animate_headers"].map((k) => <div className="ap-qrow" key={k}><span>{toggles.find((x) => x.key === k)!.label}</span><Switch label={k} checked={settings[k] === "true"} onChange={(v) => setSetting(k, String(v))} /></div>)}
            <div className="ap-qrow"><span>Reduce Motion</span><Switch label="Reduce motion" checked={settings.reduce_motion === "true"} onChange={(v) => setSetting("reduce_motion", String(v))} /></div>
          </div>
        </section>
        <div className="ap-restore">
          <button onClick={() => void restoreTheme()}><Icon name="refresh" size={16} />Restore Theme Defaults</button>
          <button className="hot" onClick={() => void restoreAll()}><Icon name="refresh" size={16} />Restore All Appearance</button>
        </div>
      </aside>
    </div>
  );
}
