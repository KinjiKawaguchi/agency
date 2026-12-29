import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join, relative } from 'node:path'
import { en } from './en'
import { ja } from './ja'

// The words of an area that a page brings with it (see registry.ts) are loaded by the files that read them, so a file that reads one has to import it:
// a file that does not would show the area when another page has loaded it, and fail when it has not.
const SRC = join(process.cwd(), 'src')
const AREAS = join(SRC, 'i18n/areas')

// Nothing lists the areas of the catalog: they are found. An area's words are its own files (`en/<area>.ts` declares it, `ja/<area>.ts` says it, `areas/<area>.ts` registers it), and these are read from the files.
/** The areas a page brings with it, from the names of the files of `areas/`: every file but the frame's own words (`core`) and the one that imports them all (`all`). */
const lazyAreasOf = (files: readonly string[]): string[] => files.filter((name) => name.endsWith('.ts') && !name.endsWith('.test.ts')).map((name) => name.replace(/\.ts$/, '')).filter((name) => name !== 'core' && name !== 'all')
const lazyAreas = (): string[] => lazyAreasOf(readdirSync(AREAS))
/** The areas the frame loads: the ones `areas/core.ts` registers. */
const coreAreas = (): string[] => [...readFileSync(join(AREAS, 'core.ts'), 'utf8').matchAll(/registerWords\('(\w+)'/g)].map((found) => found[1] as string)
/** The areas the files of `en/` declare in the type of the catalog. */
const declaredAreas = (): string[] =>
  readdirSync(join(SRC, 'i18n/en')).flatMap((name) => {
    const block = /interface EnglishWords \{([^}]*)\}/.exec(name.endsWith('.ts') ? readFileSync(join(SRC, 'i18n/en', name), 'utf8') : '')
    return block === null ? [] : [...(block[1] as string).matchAll(/(\w+):/g)].map((found) => found[1] as string)
  })
const SKIPPED = ['i18n', 'test', 'mock']

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name)
    if (statSync(path).isDirectory()) return SKIPPED.includes(relative(SRC, path)) ? [] : sources(path)
    return /\.tsx?$/.test(name) && !/\.test\.tsx?$/.test(name) ? [path] : []
  })
}

/** An import names a file by the way to it, or from `src/` as `@/…`. */
const TO_WORDS = String.raw`(?:[./]+|@)/i18n/`
const importsArea = (text: string, area: string): boolean => new RegExp(`import '${TO_WORDS}areas/${area}'`).test(text)
const takesWhole = (text: string): boolean => new RegExp(String.raw`import\s+\{[^}]*\b(en|ja)\b[^}]*\}\s+from\s+'${TO_WORDS}(en|ja)'`).test(text)
const reads = (text: string, area: string): boolean => new RegExp(`\\b(?:t|text|words|messages)\\.${area}\\b`).test(text)

describe('the words that load with the code that reads them', () => {
  it('keeps Android destination labels out of the browser’s notification catalog', () => {
    for (const words of [en, ja]) {
      expect(words.notices).not.toHaveProperty('destinations')
      expect(words.settingsNotices.destinations).toBeTruthy()
    }
  })

  it('are imported by every file that reads them', () => {
    const missing = sources(SRC).flatMap((file) => {
      const text = readFileSync(file, 'utf8')
      return lazyAreas().filter((area) => reads(text, area) && !importsArea(text, area)).map((area) => `${relative(SRC, file)} reads ${area}`)
    })
    expect(missing).toEqual([])
  })

  it('leave no area of the catalog without a place: the frame loads it, or a file that reads it does, and the files that declare an area are the files that register it', () => {
    expect(declaredAreas().sort()).toEqual(Object.keys(en).sort())
    expect(Object.keys(en).sort()).toEqual([...coreAreas(), ...lazyAreas()].sort())
    expect(new Set(declaredAreas()).size).toBe(declaredAreas().length)
  })

  it('are found, not listed: the shared files name no area, so that a new area edits none of them', () => {
    const imports = (file: string): string[] => [...readFileSync(join(SRC, file), 'utf8').matchAll(/^(?:import|export)\b[^\n]*?\bfrom\s+'([^']+)'|^import\s+'([^']+)'/gm)].map((found) => (found[1] ?? found[2]) as string)
    expect(imports('i18n/en/index.ts').sort()).toEqual(['../areas/all', '../registry', '../words', './around', './around'].sort())
    expect(imports('i18n/ja/index.ts').sort()).toEqual(['../areas/all', '../en', '../registry'].sort())
    expect(imports('i18n/registry.ts').sort()).toEqual(['./en', './locale'].sort())
    expect(readFileSync(join(SRC, 'i18n/areas/all.ts'), 'utf8')).not.toMatch(/^import\s/m)
    expect(readFileSync(join(SRC, 'i18n/registry.ts'), 'utf8')).not.toMatch(/LAZY_AREAS/)
  })

  it('leave filters and decision history out of the words of the inbox skeleton', () => {
    expect(en.desk.inbox).not.toHaveProperty('filters')
    expect(en.desk.inbox).not.toHaveProperty('decided')
    expect(en.inboxPage).toHaveProperty('filters')
    expect(en.inboxPage).toHaveProperty('decided')
  })

  it('find an area from its file: a file added to areas/ is an area, with no other edit', () => {
    expect(lazyAreasOf(['core.ts', 'all.ts', 'overview.ts', 'zzNewArea.ts', 'zzNewArea.test.ts'])).toEqual(['overview', 'zzNewArea'])
    // The glob that imports them all finds the same files as the folder holds.
    const found = Object.keys(import.meta.glob(['./areas/*.ts', '!./areas/all.ts', '!./areas/*.test.ts'])).map((path) => path.replace('./areas/', ''))
    expect(lazyAreasOf(found).sort()).toEqual(lazyAreas().sort())
    expect(found).toContain('core.ts')
  })

  it('are not taken from the whole catalog by the code of a page, which would load every area', () => {
    const wholes = sources(SRC).filter((file) => takesWhole(readFileSync(file, 'utf8')))
    expect(wholes.map((file) => relative(SRC, file))).toEqual([])
  })

  it.each(["'../i18n/en'", "'../../i18n/ja'", "'@/i18n/ja'"])('are seen to be taken whole from %s', (place) => {
    expect(takesWhole(`import { ${place.includes('ja') ? 'ja' : 'en'} } from ${place}`)).toBe(true)
  })

  it('are not taken whole by an import of a type or of what gives the words of the language', () => {
    expect(takesWhole("import type { Messages } from '@/i18n/en'")).toBe(false)
    expect(takesWhole("import { useI18n } from '@/i18n'")).toBe(false)
  })
})
