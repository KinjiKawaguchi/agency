import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { ceilingUsed, chunkName, isOverLimit, loadOf, overBudget, staticImports, withMargin, type Asset, type Budget } from './budget'

const asset = (file: string, gzip: number, isInitial = false, kind: Asset['kind'] = 'js', imports: string[] = []): Asset => ({ file, kind, isInitial, imports, raw: gzip * 3, gzip })
const budget: Budget = { initialJsGzip: 100_000, initialCssGzip: 10_000, loadGzip: { Markdown: 50_000 }, loadDefaultGzip: 20_000, totalJsGzip: 160_000, firstDeskMs: { cold: 3000, warm: 1500 } }
const within = [asset('index-AbCdEfGh.js', 90_000, true), asset('index-AbCdEfGh.css', 9_000, true, 'css'), asset('Markdown-12345678.js', 48_000)]

describe('the weight of the client', () => {
  it('is within the budget when nothing is over it, and a limit may be met exactly', () => {
    expect(overBudget(within, budget)).toEqual([])
    expect(overBudget([asset('index-AbCdEfGh.js', 100_000, true), asset('index-AbCdEfGh.css', 10_000, true, 'css')], budget)).toEqual([])
  })

  it('names the script every page loads when it is one byte over', () => {
    const found = overBudget([asset('index-AbCdEfGh.js', 100_001, true)], budget)
    expect(found).toHaveLength(1)
    expect(found[0]).toContain('script every page loads')
  })

  it('names the style every page loads when it is over', () => {
    expect(overBudget([asset('index-AbCdEfGh.css', 10_001, true, 'css')], budget)[0]).toContain('style every page loads')
  })

  it('holds a lazy chunk to the limit it has by name, and one with no name to the default, and says which', () => {
    expect(overBudget([asset('Markdown-12345678.js', 50_001)], budget)[0]).toMatch(/chunk Markdown takes 50\.0 kB gzipped; the budget is 50\.0 kB/)
    expect(overBudget([asset('Markdown-12345678.js', 50_000)], budget)).toEqual([])
    expect(overBudget([asset('Evaluation-12345678.js', 20_001)], budget)[0]).toMatch(/chunk Evaluation takes .* a chunk with no name in the budget may take 20\.0 kB/)
    expect(overBudget([asset('Evaluation-12345678.js', 20_000)], budget)).toEqual([])
  })

  it('does not take the name of a chunk for a property of an object', () => {
    expect(overBudget([asset('constructor-12345678.js', 20_001)], budget)[0]).toContain('a chunk with no name in the budget')
  })

  it('holds a screen to what loading it takes: its chunk and the lazy chunks it needs, once each, and not the script every page has', () => {
    const shared = asset('shared-12345678.js', 9_000, false, 'js', [])
    const page = (name: string, gzip: number) => asset(`${name}-12345678.js`, gzip, false, 'js', ['shared-12345678.js', 'index-AbCdEfGh.js'])
    const parts = [asset('index-AbCdEfGh.js', 90_000, true), shared, page('A', 11_000), page('B', 11_001)]
    const found = overBudget(parts, budget)
    expect(found).toEqual([expect.stringMatching(/chunk B \(with 1 it needs\) takes 20\.0 kB gzipped; a chunk with no name in the budget may take 20\.0 kB/)])
    expect(overBudget([...parts.slice(0, 3)], budget)).toEqual([])
  })

  it('does not count a chunk twice when a screen needs it through two ways, and follows what a needed chunk needs', () => {
    const parts = [
      asset('index-AbCdEfGh.js', 1_000, true),
      asset('a-12345678.js', 7_000, false, 'js', ['b-12345678.js', 'c-12345678.js']),
      asset('b-12345678.js', 6_000, false, 'js', ['d-12345678.js']),
      asset('c-12345678.js', 3_000, false, 'js', ['d-12345678.js']),
      asset('d-12345678.js', 4_000),
    ]
    const byFile = new Map(parts.map((one) => [one.file, one]))
    expect(loadOf(parts[1] as Asset, byFile).gzip).toBe(20_000)
    expect(overBudget(parts, budget)).toEqual([])
    expect(overBudget([...parts.slice(0, 4), asset('d-12345678.js', 4_001)], budget)).toEqual([expect.stringContaining('chunk a (with 3 it needs) takes 20.0 kB')])
  })

  it('ends where two chunks import each other', () => {
    const parts = [asset('a-12345678.js', 3_000, false, 'js', ['b-12345678.js']), asset('b-12345678.js', 4_000, false, 'js', ['a-12345678.js'])]
    expect(loadOf(parts[0] as Asset, new Map(parts.map((one) => [one.file, one]))).gzip).toBe(7_000)
  })

  it('says a chunk it cannot find, never counts it as nothing', () => {
    expect(() => overBudget([asset('a-12345678.js', 1_000, false, 'js', ['gone-12345678.js'])], budget)).toThrow('gone-12345678.js is imported and is not in the build')
  })

  it('does not hold a chunk to what the others of the screens weigh: a new screen is held to its own limit', () => {
    const screens = Array.from({ length: 20 }, (_, n) => asset(`Screen${n}-12345678.js`, 7_000))
    expect(overBudget([asset('index-AbCdEfGh.js', 90_000, true), ...screens], { ...budget, totalJsGzip: 1_000_000 })).toEqual([])
  })

  it('holds all the script together to its own limit, whatever the parts are', () => {
    const parts = [asset('index-AbCdEfGh.js', 99_000, true), asset('Markdown-12345678.js', 49_000), asset('A-12345678.js', 12_001)]
    expect(overBudget(parts, budget)).toEqual([expect.stringContaining('All the script is 160.0 kB')])
  })

  it('counts a style among none of the script', () => {
    expect(overBudget([asset('index-AbCdEfGh.js', 100_000, true), asset('x-12345678.css', 200_000, false, 'css')], budget)).toEqual([])
  })
})

describe('the files a script needs', () => {
  it('are the ones it imports statically, in the forms a build writes, once each, and not those it asks for later', () => {
    const source = 'import{a as b}from"./x-AbCdEfGh.js";import"./side-12345678.js";export*from"./x-AbCdEfGh.js";const l=()=>import("./lazy-12345678.js");import{c}from"./y.js";'
    expect(staticImports(source)).toEqual(['x-AbCdEfGh.js', 'side-12345678.js', 'y.js'])
  })

  it('leave out a file of another folder and any text that is not an import', () => {
    expect(staticImports('import{a}from"../up.js";import{a}from"https://x/y.js";const s="from ./x.js"')).toEqual([])
  })
})

describe('the ceiling on all the script', () => {
  it('says how much of it the script uses, styles left out', () => {
    expect(ceilingUsed([asset('index-AbCdEfGh.js', 80_000, true), asset('A-12345678.js', 64_000), asset('x-12345678.css', 90_000, false, 'css')], budget)).toBe(0.9)
  })
})

describe('the name of a chunk', () => {
  it('is the file without its hash and its extension', () => {
    expect(['Markdown-BvnFk_b2.js', 'index-CkEdG-6w.css', 'EvaluationPage-A_-1b2c3.js'].map(chunkName)).toEqual(['Markdown', 'index', 'EvaluationPage'])
    expect(chunkName('plain.js')).toBe('plain')
  })
})

describe('the margin of a budget', () => {
  it('is a tenth over what was measured, rounded up to the kilobyte', () => {
    expect([184_050, 10_101, 48_648, 232_698].map(withMargin)).toEqual([203_000, 12_000, 54_000, 256_000])
    expect(withMargin(1000)).toBe(2000)
  })
})

describe('the budget file', () => {
  // Every PR that adds or raises a chunk's limit edits web/budget.json. With all the limits on one line, two such PRs clash on that line
  // without disagreeing about anything, and the merge train drops one of them; one chunk to a line keeps their edits apart.
  it('keeps each chunk limit on a line of its own', () => {
    const text = readFileSync(join(process.cwd(), 'budget.json'), 'utf8')
    const names = Object.keys((JSON.parse(text) as Budget).loadGzip)
    const lines = text.split('\n')
    expect(names.length).toBeGreaterThan(0)
    for (const name of names) {
      expect(lines.filter((line) => line.includes(`"${name}"`)), name).toHaveLength(1)
      expect(lines.some((line) => new RegExp(`^\\s+"${name}": \\d+,?$`).test(line)), name).toBe(true)
    }
  })
})

describe('a chunk against its limit', () => {
  it('is over it by one byte, and not at it or under it', () => {
    expect(isOverLimit(100_001, 100_000)).toBe(true)
    expect(isOverLimit(100_000, 100_000)).toBe(false)
    expect(isOverLimit(99_999, 100_000)).toBe(false)
  })
})
