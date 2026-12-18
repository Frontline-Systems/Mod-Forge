// Minimal typings for the Node test runner, so UI tests compile without installing @types/node.
declare module "node:test" { const test: (name: string, fn: () => void | Promise<void>) => void; export default test; }
declare module "node:assert/strict" {
  const assert: {
    (v: unknown, m?: string): void; equal(a: unknown, b: unknown, m?: string): void; notEqual(a: unknown, b: unknown, m?: string): void;
    deepEqual(a: unknown, b: unknown, m?: string): void; ok(v: unknown, m?: string): void;
  };
  export default assert;
}
declare module "node:fs" { export function readFileSync(p: string, enc: string): string; export function writeFileSync(p: string, d: string): void; }
declare const process: { env: Record<string, string | undefined>; cwd(): string };
