import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join, relative } from 'node:path'
import { en } from './en'
import { LAZY_AREAS } from './registry'

// The words of an area that a page brings with it (see registry.ts) are loaded by the files that read them, so a file that reads one has to import it:
// a file that does not would show the area when another page has loaded it, and fail when it has not.
const SRC = join(process.cwd(), 'src')
const SKIPPED = ['i18n', 'test', 'mock']

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name)
    if (statSync(path).isDirectory()) return SKIPPED.includes(relative(SRC, path)) ? [] : sources(path)
    return /\.tsx?$/.test(name) && !/\.test\.tsx?$/.test(name) ? [path] : []
  })
}

const reads = (text: string, area: string): boolean => new RegExp(`\\b(?:t|text|words|messages)\\.${area}\\b`).test(text)

describe('the words that load with the code that reads them', () => {
  it('are imported by every file that reads them', () => {
    const missing = sources(SRC).flatMap((file) => {
      const text = readFileSync(file, 'utf8')
      return LAZY_AREAS.filter((area) => reads(text, area) && !new RegExp(`import '[./]+/i18n/areas/${area}'`).test(text)).map((area) => `${relative(SRC, file)} reads ${area}`)
    })
    expect(missing).toEqual([])
  })

  it('leave no area of the catalog without a place: the frame loads it, or a file that reads it does', () => {
    const core = ['app', 'nav', 'settings', 'person', 'time', 'loading', 'desk', 'devices', 'notices', 'claim', 'install', 'icons']
    expect(Object.keys(en).sort()).toEqual([...core, ...LAZY_AREAS].sort())
  })

  it('are not taken from the whole catalog by the code of a page, which would load every area', () => {
    const wholes = sources(SRC).filter((file) => /import\s+\{[^}]*\b(en|ja)\b[^}]*\}\s+from\s+'[./]+\/i18n\/(en|ja)'/.test(readFileSync(file, 'utf8')))
    expect(wholes.map((file) => relative(SRC, file))).toEqual([])
  })
})
