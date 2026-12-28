import { readdirSync, readFileSync } from 'node:fs'
import { dirname, join, relative, resolve } from 'node:path'

// The folders every screen is built on import nothing from the folders of the screens, so that a screen can be moved or changed without them. They may import each other.
const LOWER = ['api', 'i18n', 'icons', 'shared', 'theme'] as const

const SRC = resolve(import.meta.dirname, '..')
/** The place an import names, in every form: `import … from`, `export … from`, `import '…'`, `import('…')`, and `@import '…'` in a stylesheet; relative, or from `src/` as `@/…`. */
const PLACE = /\b(?:from|import)\s*\(?\s*['"]((?:\.{1,2}|@)\/[^'"]+)['"]/g

/** The places under `src/` that a source imports, each from `src/`. `file` is its own path from there. */
const placesIn = (source: string, file: string): string[] =>
  [...source.matchAll(PLACE)]
    .map((found) => found[1] as string)
    .map((named) => relative(SRC, named.startsWith('@/') ? resolve(SRC, named.slice(2)) : resolve(SRC, dirname(file), named)))
    .filter((place) => !place.startsWith('..'))

const folderOf = (place: string): string => place.split(/[\\/]/)[0] as string

/** The imports of a source that lead from a lower folder to a folder that is not one. */
const reachesUp = (source: string, file: string): string[] =>
  placesIn(source, file)
    .filter((place) => !(LOWER as readonly string[]).includes(folderOf(place)))
    .map((place) => `${file} imports ${place}`)

/** The imports of a source that lead to the folder that puts the screens together. */
const reachesTheApp = (source: string, file: string): string[] =>
  placesIn(source, file)
    .filter((place) => folderOf(place) === 'app')
    .map((place) => `${file} imports ${place}`)

/** The imports of a source that lead past the `index.ts` of a page it is not part of. Steiger says so of a file in a layer; a folder that is not one yet is judged here. */
const goesPastAnIndex = (source: string, file: string): string[] =>
  placesIn(source, file)
    .filter((place) => /^pages[\\/][^\\/]+[\\/](?!index(?:\.ts)?$)/.test(place) && pageOf(place) !== pageOf(file))
    .map((place) => `${file} imports ${place}`)
const pageOf = (path: string): string => path.split(/[\\/]/).slice(0, 2).join('/')

const sourcesOf = (folder: string): string[] =>
  readdirSync(join(SRC, folder), { recursive: true, encoding: 'utf8' })
    .filter((name) => /\.(ts|tsx|css)$/.test(name) && !/\.test\.tsx?$/.test(name))
    .map((name) => join(folder, name))

describe('the folders the screens are built on', () => {
  it.each(LOWER)('%s imports nothing from the folders above it', (folder) => {
    const files = sourcesOf(folder)
    expect(files.length).toBeGreaterThan(0)
    expect(files.flatMap((file) => reachesUp(readFileSync(join(SRC, file), 'utf8'), file))).toEqual([])
  })
})

describe('the folder that puts the screens together', () => {
  // `test` draws the whole app for the tests of the screens.
  const folders = readdirSync(SRC, { withFileTypes: true }).filter((entry) => entry.isDirectory() && !['app', 'test'].includes(entry.name))

  it('is imported by no other folder', () => {
    const files = folders.flatMap((folder) => sourcesOf(folder.name))
    expect(files.length).toBeGreaterThan(300)
    expect(files.flatMap((file) => reachesTheApp(readFileSync(join(SRC, file), 'utf8'), file))).toEqual([])
  })

  it('is reached by an import of any of its files, and not by one of a folder with a like name', () => {
    expect(reachesTheApp("import { App } from '../app/App'", 'desk/DeskPage.tsx')).toEqual(['desk/DeskPage.tsx imports app/App'])
    expect(reachesTheApp("const page = await import('@/app/router')", 'desk/DeskPage.tsx')).toHaveLength(1)
    expect(reachesTheApp("import { a } from '../apple/items'", 'desk/DeskPage.tsx')).toEqual([])
  })
})

describe('a page', () => {
  // `test` takes a page's parts by their path for the tests of the screens: what it warms, fixtures and the readers it fuzzes, which an index that the first script imports does not give.
  const folders = readdirSync(SRC, { withFileTypes: true }).filter((entry) => entry.isDirectory() && entry.name !== 'test')

  it('is entered only by its index', () => {
    const files = folders.flatMap((folder) => sourcesOf(folder.name))
    expect(files.length).toBeGreaterThan(300)
    expect(files.flatMap((file) => goesPastAnIndex(readFileSync(join(SRC, file), 'utf8'), file))).toEqual([])
  })

  it.each([
    "import { rows } from '../pages/settings/ui/rows'",
    "import type { Row } from '@/pages/settings/model/row'",
    "const page = await import('@/pages/settings/ui/SettingsPage')",
    '@import "../pages/settings/ui/settings.css";',
  ])('is not entered by %s', (source) => {
    expect(goesPastAnIndex(source, 'desk/DeskPage.tsx')).toHaveLength(1)
  })

  it('is entered by its folder or by its index, and may name its own files', () => {
    expect(goesPastAnIndex("import { SettingsPage } from '@/pages/settings'\nimport { SettingsPage as Same } from '../pages/settings/index'", 'desk/DeskPage.tsx')).toEqual([])
    expect(goesPastAnIndex("import type { Row } from '../model/row'", 'pages/settings/ui/RowList.tsx')).toEqual([])
    expect(goesPastAnIndex("import type { Row } from '../../settings/model/row'", 'pages/talk/ui/Talk.tsx')).toHaveLength(1)
  })
})

describe('what counts as reaching up', () => {
  it.each([
    "import { useOutbox } from '../outbox/OutboxProvider'",
    "import type { Sample } from '../telemetry/samples'",
    "import {\n  one,\n  two,\n} from '../desk/items'",
    "export { one } from '../desk/items'",
    "import '../desk/desk.css'",
    "const page = await import('../desk/DeskPage')",
    '@import "../desk/desk.css";',
    "import { App } from '../App'",
    'import { one } from "@/desk/items"',
    "const page = await import('@/desk/DeskPage')",
  ])('%s', (source) => {
    expect(reachesUp(source, 'api/queries.ts')).toHaveLength(1)
  })

  it('is judged from the folder the file is in', () => {
    expect(reachesUp("import { a } from '../desk/items'", 'api/calls/claim.ts')).toEqual([])
    expect(reachesUp("import { a } from '../../desk/items'", 'api/calls/claim.ts')).toEqual(['api/calls/claim.ts imports desk/items'])
  })

  it('is not an import of a lower folder, of the generated types, or of a package', () => {
    const source = "import { a } from './client'\nimport { b } from '../shared/printable'\nimport type { Me } from '../../bindings/Me'\nimport { useQuery } from '@tanstack/react-query'\nimport { Button } from '@/shared/ui/button'"
    expect(reachesUp(source, 'api/queries.ts')).toEqual([])
  })
})
