import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { artwork, type ArtKind, type ArtMap } from "./api";

/** The one place the interface gets game artwork from. Pages never fetch images themselves. */
const Ctx = createContext<{ art: ArtMap; reload: () => void }>({ art: {}, reload: () => {} });

export function ArtworkProvider({ children }: { children: ReactNode }) {
  const [art, setArt] = useState<ArtMap>({});
  const timer = useRef<number | undefined>(undefined);
  const reload = useCallback(() => {
    window.clearTimeout(timer.current);
    // Several images can land in quick succession; load once for the burst.
    timer.current = window.setTimeout(() => { artwork.all().then(setArt).catch(() => {}); }, 150);
  }, []);
  useEffect(() => {
    reload();
    let un: (() => void) | undefined;
    artwork.onUpdated(reload).then((f) => { un = f; }).catch(() => {});
    return () => { un?.(); window.clearTimeout(timer.current); };
  }, [reload]);
  return <Ctx.Provider value={{ art, reload }}>{children}</Ctx.Provider>;
}

export const useArtwork = () => useContext(Ctx);

/** First available image from `prefer`, in order. */
export function pick(art: ArtMap, gameId: string, prefer: ArtKind[]): string | undefined {
  for (const k of prefer) { const v = art[gameId]?.[k]; if (v) return v; }
  return undefined;
}
