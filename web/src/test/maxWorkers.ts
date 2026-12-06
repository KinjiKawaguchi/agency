/** How many workers the tests run in: `VITEST_MAX_WORKERS` when it is one whole number above zero, else the cores shown, up to eight (why eight: vitest.config.ts). */
export function maxWorkersOf(requested: string | undefined, cores: number): number {
  const asked = Number(requested)
  if (Number.isInteger(asked) && asked > 0) return asked
  return Math.min(8, cores)
}
