import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
export default defineConfig({
  root: "preview", base: "./", plugins: [
    // The preview may be opened from a sandboxed frame with no real URL, where HashRouter throws. Use an in-memory router.
    { name: "preview-memory-router", enforce: "pre", transform(code: string, id: string) {
      if (id.endsWith("src/app/App.tsx")) return code.replace(/HashRouter/g, "MemoryRouter");
    } },
    react(), tailwindcss()],
  build: { target: "es2022", outDir: "../dist-preview", emptyOutDir: true, assetsInlineLimit: 100000000, cssCodeSplit: false, rollupOptions: { output: { inlineDynamicImports: true } }, modulePreload: false },
});
