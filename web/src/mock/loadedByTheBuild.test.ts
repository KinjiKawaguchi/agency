import { existsSync, readFileSync } from 'node:fs'
import { dirname, join, relative, resolve } from 'node:path'

// The build's configuration loads the mock node (`vite/mock-node-plugin.ts`), and it does not know `@/`: with one such place in a file that the mock runs, no build and no dev server
// starts, while the types and every other test pass. A type is left out before anything runs, so its place may be written either way.
const SRC = resolve(import.meta.dirname, '..')
const PLUGIN = resolve(SRC, '../vite/mock-node-plugin.ts')

const IMPORT = /^\s*(?:import|export)\s+(?!type\b)(?:([^'";]*?)\s+from\s+)?['"]((?:\.{1,2}|@)\/[^'"]+)['"]/gm

/** Whether an import names types alone. */
const isTypesAlone = (names: string): boolean => /^\{.*\}$/s.test(names) && names.slice(1, -1).split(',').every((name) => name.trim() === '' || name.trim().startsWith('type '))

/** The places a source runs something from. */
const runsFrom = (source: string): string[] => [...source.matchAll(IMPORT)].filter(([, names]) => !isTypesAlone((names ?? '').trim())).map(([, , place]) => place as string)

const fileAt = (path: string): string | undefined => [path, `${path}.ts`, `${path}.tsx`, join(path, 'index.ts')].find((name) => /\.tsx?$/.test(name) && existsSync(name))

/** Every file the plugin runs, with the places in it that it cannot follow. */
function loaded(entry: string): Map<string, string[]> {
  const seen = new Map<string, string[]>()
  const waiting = [entry]
  for (let file = waiting.pop(); file !== undefined; file = waiting.pop()) {
    if (seen.has(file)) continue
    const from = file
    const places = runsFrom(readFileSync(from, 'utf8'))
    seen.set(from, places.filter((place) => place.startsWith('@/')))
    waiting.push(...places.filter((place) => place.startsWith('.')).flatMap((place) => fileAt(resolve(dirname(from), place)) ?? []))
  }
  return seen
}

describe('what the build’s configuration loads with the mock node', () => {
  const files = loaded(PLUGIN)

  it('names every file it runs by a relative place', () => {
    const short = [...files].flatMap(([file, places]) => places.map((place) => `${relative(SRC, file)} runs ${place}`))
    expect(short).toEqual([])
  })

  it('reaches the files that the mock shares with the client (a walk that finds nothing would pass)', () => {
    const names = [...files.keys()].map((file) => relative(SRC, file))
    expect(names).toEqual(expect.arrayContaining(['mock/node.ts', 'features/approve-root-change/model/heldApproval.ts', 'features/approve-root-change/model/leastCustody.ts', 'shared/signed-text/canonical.ts']))
  })

  it.each([
    ["import { toHex } from '@/shared/public-key'", ['@/shared/public-key']],
    ["import { canonicalJson, type Json } from '@/shared/signed-text'", ['@/shared/signed-text']],
    ["export { toHex } from '@/shared/public-key'", ['@/shared/public-key']],
    ["import type { HeldTerms } from '@/api/heldTerms'", []],
    ["import { type HeldTerms, type Other } from '@/api/heldTerms'", []],
  ])('reads from %s what is run', (source, places) => {
    expect(runsFrom(source)).toEqual(places)
  })
})
