import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { gunzipSync } from 'node:zlib'
import { compressed } from '../../vite/compressed'

// The hook as the build calls it: with the folder it wrote to and the files it wrote.
type Hook = (options: { dir?: string }, bundle: Record<string, unknown>) => void
const write = compressed().writeBundle as unknown as Hook

describe('the built files that are written a second time, compressed', () => {
  let dir: string
  beforeEach(() => {
    dir = mkdtempSync(join(tmpdir(), 'agency-compressed-'))
  })
  afterEach(() => rmSync(dir, { recursive: true }))

  const build = (files: Readonly<Record<string, string>>): void => {
    for (const folder of ['assets', 'icons']) mkdirSync(join(dir, folder))
    for (const [file, text] of Object.entries(files)) writeFileSync(join(dir, file), text)
    write({ dir }, Object.fromEntries(Object.keys(files).map((file) => [file, {}])))
  }
  const written = () => readdirSync(dir, { recursive: true, encoding: 'utf8' }).filter((file) => file.endsWith('.gz')).sort()

  it('are the scripts and style sheets, each with the bytes that stand beside it', () => {
    const files = { 'assets/index-1a.js': 'const a = 1\n'.repeat(200), 'assets/index-1a.css': '.a { color: red }\n'.repeat(200) }
    build(files)
    expect(written()).toEqual(['assets/index-1a.css.gz', 'assets/index-1a.js.gz'])
    for (const [file, text] of Object.entries(files)) {
      const bytes = readFileSync(join(dir, `${file}.gz`))
      expect(gunzipSync(bytes).toString()).toBe(text)
      expect(bytes.length).toBeLessThan(text.length / 10)
    }
  })

  it('are never the page, which the node writes a token into, nor anything outside the assets', () => {
    build({ 'index.html': '<html></html>', 'assets/page.html': '<p></p>', 'assets/mark.svg': '<svg/>', 'sw.js': 'self', 'icons/icon.js': 'x' })
    expect(written()).toEqual([])
  })

  it('stop a build that names no folder', () => {
    expect(() => write({}, {})).toThrow('names no folder')
  })
})
