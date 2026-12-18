// Menu navigation shared by all three layouts. Pure, so it can be tested. The layouts only draw the state; none has its own logic.
import { itemsOf, rootSections, sectionById, type LayoutId, type MenuItem, type Prefs, type SectionId } from "./model";

export type NavAction = "up" | "down" | "left" | "right" | "select" | "back" | "tabPrev" | "tabNext";
export interface NavState {
  section: SectionId;
  /** Layouts A and C: "root" is the main list or tile grid, "section" is an opened section. Layout B is always "section". */
  page: "root" | "section";
  rootCursor: number;
  itemCursor: number;
  /** Layout B: which column has focus. */
  zone: "nav" | "items";
}
export interface NavResult { state: NavState; activated?: { section: SectionId; item: MenuItem } }

const wrap = (i: number, n: number) => (n <= 0 ? 0 : (i + n) % n);
const clampI = (i: number, n: number) => Math.max(0, Math.min(Math.max(0, n - 1), i));

/** Fit a state to a layout without losing where the user was. Used when the layout changes, with no restart. */
export function fit(state: NavState, layout: LayoutId, prefs: Pick<Prefs, "emergencyInstalled">): NavState {
  const roots = rootSections(layout, prefs);
  let section = state.section;
  let idx = roots.findIndex((s) => s.id === section);
  if (idx < 0) { // e.g. Teleport while moving to layout C, or Emergency that was uninstalled
    section = sectionById(section).id === "teleport" && layout === "C" ? "world" : roots[0].id;
    idx = Math.max(0, roots.findIndex((s) => s.id === section));
  }
  const n = itemsOf(sectionById(section), layout).length;
  return { section, rootCursor: idx, itemCursor: clampI(state.itemCursor, n), zone: state.zone, page: state.page === "section" && state.section === section ? "section" : "root" };
}

export function initialState(layout: LayoutId, section: SectionId, prefs: Pick<Prefs, "emergencyInstalled">): NavState {
  // Layout B opens with the item list focused, like the design (Spawn vehicle selected beside the highlighted section).
  return fit({ section, page: "root", rootCursor: 0, itemCursor: 0, zone: layout === "B" ? "items" : "nav" }, layout, prefs);
}

function open(state: NavState, layout: LayoutId, id: SectionId, prefs: Pick<Prefs, "emergencyInstalled">): NavState {
  const roots = rootSections(layout, prefs);
  const idx = roots.findIndex((s) => s.id === id);
  return { ...state, section: id, page: "section", rootCursor: idx < 0 ? state.rootCursor : idx, itemCursor: 0 };
}

export function step(state: NavState, action: NavAction, layout: LayoutId, prefs: Pick<Prefs, "emergencyInstalled">): NavResult {
  const roots = rootSections(layout, prefs);
  const items = itemsOf(sectionById(state.section), layout);
  const activate = (s: NavState): NavResult => {
    const item = items[s.itemCursor];
    if (!item) return { state: s };
    if (item.goto) return { state: open(s, layout, item.goto, prefs) };
    return { state: s, activated: { section: s.section, item } };
  };

  if (layout === "B") {
    if (action === "tabPrev" || action === "tabNext") {
      const i = wrap(state.rootCursor + (action === "tabNext" ? 1 : -1), roots.length);
      return { state: { ...state, rootCursor: i, section: roots[i].id, itemCursor: 0 } };
    }
    if (state.zone === "nav") {
      if (action === "up" || action === "down") {
        const i = wrap(state.rootCursor + (action === "down" ? 1 : -1), roots.length);
        return { state: { ...state, rootCursor: i, section: roots[i].id, itemCursor: 0 } };
      }
      if (action === "right" || action === "select") return { state: { ...state, zone: "items" } };
      return { state };
    }
    if (action === "up" || action === "down") return { state: { ...state, itemCursor: wrap(state.itemCursor + (action === "down" ? 1 : -1), items.length) } };
    if (action === "left" || action === "back") return { state: { ...state, zone: "nav" } };
    if (action === "select") return activate(state);
    return { state };
  }

  if (state.page === "root") {
    if (layout === "A") {
      if (action === "up" || action === "down") return { state: { ...state, rootCursor: wrap(state.rootCursor + (action === "down" ? 1 : -1), roots.length) } };
    } else { // C: two-column tile grid, no wrap
      const d = action === "up" ? -2 : action === "down" ? 2 : action === "left" ? -1 : action === "right" ? 1 : 0;
      if (d !== 0) {
        const next = state.rootCursor + d;
        if (next >= 0 && next < roots.length && !(action === "left" && state.rootCursor % 2 === 0) && !(action === "right" && state.rootCursor % 2 === 1)) return { state: { ...state, rootCursor: next } };
        return { state };
      }
    }
    if (action === "select") return { state: open(state, layout, roots[state.rootCursor].id, prefs) };
    if (action === "tabPrev" || action === "tabNext") return { state: { ...state, rootCursor: wrap(state.rootCursor + (action === "tabNext" ? 1 : -1), roots.length) } };
    return { state };
  }
  // opened section (A and C)
  if (action === "up" || action === "down") return { state: { ...state, itemCursor: wrap(state.itemCursor + (action === "down" ? 1 : -1), items.length) } };
  if (action === "back" || action === "left") return { state: { ...state, page: "root", itemCursor: 0 } };
  if (action === "select") return activate(state);
  if (action === "tabPrev" || action === "tabNext") {
    const i = wrap(state.rootCursor + (action === "tabNext" ? 1 : -1), roots.length);
    return { state: { ...state, rootCursor: i, section: roots[i].id, itemCursor: 0 } };
  }
  return { state };
}
