import { mkdtempSync, readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
import { cn } from 'cn'
import { build } from 'cn/build'
import { createCn } from 'cn/engine'
import { CLASS_SOURCES } from '../../vite/cnTables'

// The build cuts the table of `cn` to the classes that the sources name (vite/cnTables.ts), and the dev server and the tests use the whole one: this holds the two to one answer.
const built = await build({ content: CLASS_SOURCES, css: false, out: join(mkdtempSync(join(tmpdir(), 'cn-')), 'tables.mjs') })
const { default: tables } = (await import(/* @vite-ignore */ pathToFileURL(built.outPath).href)) as { default: Parameters<typeof createCn>[0] }
const cut = createCn(tables)
/** The classes that the sources name: the words of their text that the whole table knows, which it keeps once where they are said twice. */
const classes = [...built.tokens].filter((one) => cn(one, one) === one)

describe('the table of classes that the build ships', () => {
  it('is cut: it has fewer kinds of class than the package knows', () => {
    expect(built.usedGroups).toBeGreaterThan(20)
    expect(built.usedGroups ?? 0).toBeLessThan((built.totalGroups ?? 0) / 2)
    expect(built.source.length).toBeLessThan(readFileSync('node_modules/cn/dist/tables.js', 'utf8').length)
  })

  it('joins any two classes of the sources as the whole table does', () => {
    expect(classes.length).toBeGreaterThan(300)
    const differing = classes.flatMap((one) => classes.filter((other) => cut(one, other) !== cn(one, other)).map((other) => `${one} ${other}`))
    expect(differing).toEqual([])
    expect(cut(...classes)).toBe(cn(...classes))
    expect(cut(...classes.toReversed())).toBe(cn(...classes.toReversed()))
  })

  it('lets a later class replace an earlier one of its kind, and keeps what is apart', () => {
    expect(cut('h-9 px-4', 'h-8')).toBe('px-4 h-8')
    expect(cut('rounded-full hover:bg-muted', 'rounded-none')).toBe('hover:bg-muted rounded-none')
  })
})
