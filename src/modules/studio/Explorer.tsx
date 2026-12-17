import { useCallback, useEffect, useMemo, useState } from "react";
import { pickFolder, studio, type FileInfo, type FsEntry, type Listing, type StudioContext } from "../../lib/api";
import { bytes, unixDate, unixTime } from "../../lib/format";
import { useApp } from "../../app/AppContext";
import { Icon } from "../../components/Icon";
import { Button, Empty, ErrorBanner, Panel, Pill } from "../../components/ui";
import { msg } from "./shared";

const FILTERS: { id: string; label: string; exts: string[] }[] = [
  { id: "all", label: "All files", exts: [] },
  { id: "rpf", label: "RPF archives", exts: ["rpf"] },
  { id: "exe", label: "Executables", exts: ["exe"] },
  { id: "lib", label: "Libraries (dll, asi)", exts: ["dll", "asi"] },
  { id: "cfg", label: "Config and data", exts: ["meta", "xml", "ini", "cfg", "dat", "json", "lua"] },
  { id: "asset", label: "Game assets", exts: ["ytd", "ydr", "ydd", "yft", "ymap", "ytyp", "ybn", "ycd"] },
];

export function Explorer({ ctx }: { ctx: StudioContext }) {
  const id = ctx.installation.id;
  const { notify } = useApp();
  const [rel, setRel] = useState("");
  const [listing, setListing] = useState<Listing | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState("all");
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<{ entries: FsEntry[]; truncated: boolean; q: string } | null>(null);
  const [searching, setSearching] = useState(false);
  const [sel, setSel] = useState<FsEntry | null>(null);
  const [info, setInfo] = useState<FileInfo | null>(null);
  const [hash, setHash] = useState<{ blake3: string; size: number } | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async (r: string) => {
    try { setListing(await studio.listDir(id, r)); setError(null); } catch (e) { setError(msg(e)); }
  }, [id]);
  useEffect(() => { void load(rel); }, [rel, load]);

  useEffect(() => {
    setInfo(null); setHash(null);
    if (!sel || sel.isDir || sel.isLink) return;
    studio.fileInfo(id, sel.rel).then(setInfo).catch((e) => notify("error", msg(e)));
  }, [sel, id, notify]);

  const exts = FILTERS.find((f) => f.id === filter)!.exts;
  const base = results ? results.entries : listing?.entries ?? [];
  const shown = useMemo(() => (results || exts.length === 0 ? base : base.filter((e) => e.isDir || exts.includes(e.ext))), [base, exts, results]);

  async function search() {
    if (!query.trim() && exts.length === 0) return notify("error", "Type something to search for, or choose a file type.");
    setSearching(true);
    try {
      const r = await studio.search(id, query, exts);
      setResults({ entries: r.entries, truncated: r.truncated, q: query.trim() || FILTERS.find((f) => f.id === filter)!.label });
    } catch (e) { notify("error", msg(e)); } finally { setSearching(false); }
  }
  const clearSearch = () => { setResults(null); setQuery(""); };
  const go = (r: string) => { clearSearch(); setSel(null); setRel(r); };

  async function doHash() {
    if (!sel) return;
    setBusy(true);
    try { setHash(await studio.fileHash(id, sel.rel)); } catch (e) { notify("error", msg(e)); } finally { setBusy(false); }
  }
  async function doExport() {
    if (!sel) return;
    try {
      const dir = await pickFolder();
      if (!dir) return;
      setBusy(true);
      const r = await studio.exportFile(id, sel.rel, dir);
      notify("ok", `Copied to ${r.dest}. The original was not changed.`);
    } catch (e) { notify("error", msg(e)); } finally { setBusy(false); }
  }

  const segs = rel ? rel.split("/") : [];
  const bigFile = sel && sel.size > 1024 ** 3;

  return (
    <div className="split">
      <Panel>
        <div className="crumbs" aria-label="Location">
          <button onClick={() => go("")}>{ctx.game.name}</button>
          {segs.map((s, i) => (
            <span key={i} className="row" style={{ gap: 2 }}><span className="sep">/</span><button onClick={() => go(segs.slice(0, i + 1).join("/"))}>{s}</button></span>
          ))}
        </div>
        <form className="toolbar" onSubmit={(e) => { e.preventDefault(); void search(); }}>
          <input className="input grow" aria-label="Search file names" placeholder="Search file names in the whole game folder" value={query} onChange={(e) => setQuery(e.target.value)} />
          <select className="select" aria-label="File type" value={filter} onChange={(e) => { setFilter(e.target.value); setResults(null); }}>
            {FILTERS.map((f) => <option key={f.id} value={f.id}>{f.label}</option>)}
          </select>
          <Button type="submit" disabled={searching}><Icon name="search" size={15} />{searching ? "Searching…" : "Search"}</Button>
        </form>
        {error && <ErrorBanner message={error} />}
        {results && (
          <div className="row-between" style={{ marginBottom: 10 }}>
            <span className="muted">{results.entries.length} result{results.entries.length === 1 ? "" : "s"} for “{results.q}”{results.truncated ? ". Showing the first matches only." : ""}</span>
            <Button small variant="quiet" onClick={clearSearch}>Back to folder</Button>
          </div>
        )}
        {listing?.truncated && !results && <div className="banner warn" style={{ marginBottom: 10 }}>This folder is very large. Only the first {listing.entries.length} items are shown. Use search to find a file.</div>}
        <div className="scroll">
          {shown.length === 0 ? (
            <Empty title={results ? "No matches" : "Nothing to show"}>{results ? "Try a different name or file type." : exts.length ? "No files of that type in this folder." : "This folder is empty."}</Empty>
          ) : (
            <table className="fx">
              <thead><tr><th>Name</th><th>Type</th><th className="r">Size</th><th>Modified</th></tr></thead>
              <tbody>
                {!results && listing?.parent !== null && listing?.parent !== undefined && (
                  <tr className="row-btn" onClick={() => go(listing.parent!)}><td colSpan={4}><span className="fname"><Icon name="up" size={16} /><span className="muted">Up one level</span></span></td></tr>
                )}
                {shown.map((e) => (
                  <tr key={e.rel} className={`row-btn ${sel?.rel === e.rel ? "sel" : ""}`} onClick={() => (e.isDir && !e.isLink ? go(e.rel) : setSel(e))}>
                    <td className="n"><span className="fname"><Icon name={e.isDir ? "folder" : "file"} size={16} /><span className="nm">{results ? e.rel : e.name}</span>{e.managed && <Pill tone="warn">{e.managed}</Pill>}</span></td>
                    <td className="muted">{e.kind}</td>
                    <td className="r muted">{e.isDir ? "" : bytes(e.size)}</td>
                    <td className="muted">{unixDate(e.modified)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      </Panel>

      <Panel title="Selected file">
        {!sel ? (
          <Empty title="Nothing selected">Choose a file to see its details. Browsing never changes anything.</Empty>
        ) : (
          <div className="stack" style={{ gap: 14 }}>
            <dl className="kv">
              <dt>Name</dt><dd style={{ fontWeight: 600 }}>{sel.name}</dd>
              <dt>Location</dt><dd className="mono-sm">{sel.path}</dd>
              <dt>Type</dt><dd>{sel.kind}</dd>
              <dt>Size</dt><dd>{bytes(sel.size)}</dd>
              <dt>Modified</dt><dd>{unixTime(sel.modified)}</dd>
              <dt>Managed</dt><dd>{sel.managed ? <Pill tone="warn">{sel.managed}</Pill> : <span className="muted">Not managed by ModForge</span>}</dd>
            </dl>
            {info?.rpf && (
              <div>
                <div className="row" style={{ marginBottom: 6 }}><strong>RPF archive header</strong><Pill tone="warn">Experimental</Pill></div>
                <dl className="kv">
                  <dt>Format</dt><dd>{info.rpf.version}</dd>
                  <dt>Entries</dt><dd>{info.rpf.entryCount.toLocaleString()}</dd>
                  <dt>Encryption</dt><dd>{info.rpf.encryption}</dd>
                  <dt>Header</dt><dd>{info.rpf.headerConsistent ? "Consistent with the file size" : <span style={{ color: "var(--warn)" }}>Does not match the file size</span>}</dd>
                </dl>
                <div className="faint small" style={{ marginTop: 6 }}>{info.rpf.note} Byte order: {info.rpf.byteOrder}.</div>
              </div>
            )}
            {sel.ext === "rpf" && info && !info.rpf && <div className="banner warn">This file has an .rpf name but does not start with an RPF header, or it is too small to read.</div>}
            {hash && <div><div className="faint small">BLAKE3 checksum</div><div className="mono-sm">{hash.blake3}</div></div>}
            <div className="row" style={{ flexWrap: "wrap" }}>
              <Button small disabled={busy} onClick={doHash}>{busy ? "Working…" : "Calculate checksum"}</Button>
              <Button small disabled={busy} onClick={doExport}>Export a copy</Button>
            </div>
            {bigFile && <div className="faint small">This file is over 1 GB. A checksum or export can take a few minutes.</div>}
            <div className="faint small">Export copies the file to a folder you choose outside the game folder. It never overwrites a file.</div>
          </div>
        )}
      </Panel>
    </div>
  );
}
