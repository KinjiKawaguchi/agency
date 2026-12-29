import type { OnDemand } from '@/shared/lib/loading'

/**
 * Keeps back the files of a part that comes on demand, as if nothing had loaded them yet: every load fails (`refused`) or waits (`late`) until `come` is called. Restored with the other
 * spies, by `vi.restoreAllMocks()`.
 */
export function holdFiles<Part>(source: OnDemand<Part>, how: 'refused' | 'late'): { come: () => void } {
  const { now, load } = source
  let isHere = false
  let arrive = (): void => undefined
  const arrived = new Promise<void>((resolve) => {
    arrive = resolve
  })
  vi.spyOn(source, 'now').mockImplementation(() => (isHere ? now() : undefined))
  vi.spyOn(source, 'load').mockImplementation(async () => {
    if (!isHere && how === 'refused') throw new TypeError('Failed to fetch dynamically imported module')
    await (isHere ? undefined : arrived)
    return load()
  })
  return {
    come: () => {
      isHere = true
      arrive()
    },
  }
}
