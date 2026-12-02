import { existsSync, readFileSync, statSync } from 'node:fs'
import { dirname, join, normalize, relative } from 'node:path'

// What the script every page loads holds is what `main.tsx` imports, and what those import, as far as a plain `import` goes (a `import()` is a
// screen that loads when it is asked for, and an `import type` is gone when the code is built). A file of a screen's folder that gets into that
// script by an import of the frame, or of another screen, weighs on every page: one feature's hook that imports another's pulled 1.9 kB
// into it once. The folders of the screens that load on demand may put into the first load only the files below, which are small, need nothing
// of their screen, and are read by the frame (the menu's entries, a face, a period); a new one is a decision, said here.
const SCREEN_FOLDERS = ['overview', 'people', 'org', 'orgchart', 'costs', 'evaluation', 'outcomes', 'members', 'history', 'live', 'metrics', 'tickets']
const ALLOWED = [
  'evaluation/periods.ts',
  'history/useHistoryAccess.ts',
  'members/useMembersAccess.ts',
  'outcomes/useOutcomesAccess.ts',
  'people/Face.tsx',
  'people/identity.ts',
  'people/state.ts',
  'people/viewer.ts',
  'tickets/useTicketsAccess.ts',
]

const SRC = join(process.cwd(), 'src')

function resolve(from: string, spec: string): string | undefined {
  const base = normalize(join(dirname(from), spec))
  return ['.ts', '.tsx', '/index.ts', '/index.tsx', ''].map((end) => base + end).find((one) => existsSync(one) && statSync(one).isFile())
}

/** The static imports of a source file (not type imports, not `import()`), as the files they name. */
function importsOf(file: string): string[] {
  const text = readFileSync(file, 'utf8')
  const specs = [...text.matchAll(/(?:^|\n)\s*(?:import|export)\s+(?!type\b)[^'"\n]*?\sfrom\s+'(\.[^']*)'/g), ...text.matchAll(/(?:^|\n)\s*import\s+'(\.[^']*)'/g)].map((found) => found[1] ?? '')
  return specs.flatMap((spec) => resolve(file, spec) ?? [])
}

function firstLoad(entry: string): Set<string> {
  const seen = new Set<string>()
  const pending = [entry]
  for (let file = pending.pop(); file !== undefined; file = pending.pop()) {
    if (seen.has(file)) continue
    seen.add(file)
    if (/\.tsx?$/.test(file)) pending.push(...importsOf(file))
  }
  return seen
}

describe('what the script every page loads holds', () => {
  const loaded = [...firstLoad(join(SRC, 'main.tsx'))].map((file) => relative(SRC, file))

  it('holds, of the folders of the screens that load on demand, only the files that the frame reads', () => {
    const held = loaded.filter((file) => SCREEN_FOLDERS.includes(file.split('/')[0] ?? '') && /\.tsx?$/.test(file)).sort()
    expect(held).toEqual(ALLOWED)
  })

  it('does not hold a screen’s page, which is loaded when its screen is asked for', () => {
    expect(loaded.filter((file) => /Page\.tsx$/.test(file) && SCREEN_FOLDERS.includes(file.split('/')[0] ?? ''))).toEqual([])
  })

  it('leaves the unit budget calls and rendering in the lazy tab', () => {
    expect(loaded.filter(file => file.startsWith('units/tabs/budget/'))).toEqual([])
  })

  it('does not hold the readers of the answers of a screen that loads on demand, nor the claim page: each is fetched with what asks for it', () => {
    const lazy = [
      'api/activityAnswers.ts',
      'api/budgetAnswers.ts',
      'api/conversationAnswers.ts',
      'api/evaluationAnswers.ts',
      'api/historyAnswers.ts',
      'api/membersAnswers.ts',
      'api/metricsAnswers.ts',
      'api/orgChartAnswers.ts',
      'api/outcomesAnswers.ts',
      'api/ticketsAnswers.ts',
      'claim/ClaimPage.tsx',
      'claim/useClaim.ts',
    ]
    expect(loaded.filter((file) => lazy.includes(file))).toEqual([])
  })

  it('does hold the frame, so that the walk reaches it (a walk that finds nothing would pass)', () => {
    expect(loaded).toEqual(expect.arrayContaining(['app/router.tsx', 'i18n/index.tsx', 'people/Face.tsx']))
  })
})
