import { readdirSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { readBudgetFiles } from '../../scripts/budgetFiles'
import { budgetFromFiles, budgetProblems, unusedLimits, type Asset, type BudgetFiles } from './budget'

const asset = (file: string, gzip = 1_000, isInitial = false, kind: Asset['kind'] = 'js'): Asset => ({ file, kind, isInitial, imports: [], raw: gzip * 3, gzip })

const SCALARS: BudgetFiles = {
  'initialJsGzip.json': '100000\n',
  'initialCssGzip.json': '10000\n',
  'loadDefaultGzip.json': '20000\n',
  'totalJsGzip.json': '160000\n',
  'growthInitialJsGzip.json': '2000\n',
  'growthLoadGzip.json': '5000\n',
}

describe('the budget read from its files', () => {
  it('is one limit to a file: the scalars by their name, a chunk by its name under chunks/, and what one pull request may add to it under growth/', () => {
    const budget = budgetFromFiles({ ...SCALARS, 'chunks/Markdown.json': '50000\n', 'chunks/Settings-Page_2.json': '28500\n', 'growth/Settings-Page_2.json': '9000\n' })
    expect(budget).toEqual({
      initialJsGzip: 100_000,
      initialCssGzip: 10_000,
      loadGzip: { Markdown: 50_000, 'Settings-Page_2': 28_500 },
      loadDefaultGzip: 20_000,
      totalJsGzip: 160_000,
      growth: { initialJsGzip: 2000, loadGzip: 5000, loadGzipOf: { 'Settings-Page_2': 9000 } },
    })
  })

  it('has no chunk limits when no file names a chunk, and the order of the files makes no difference', () => {
    expect(budgetFromFiles(SCALARS).loadGzip).toEqual({})
    const shuffled = Object.fromEntries(Object.entries({ ...SCALARS, 'chunks/A.json': '1\n', 'chunks/B.json': '2\n' }).reverse())
    expect(budgetFromFiles(shuffled).loadGzip).toEqual({ A: 1, B: 2 })
  })

  it.each(Object.keys(SCALARS))('says which limit is missing: %s', (path) => {
    const { [path]: _gone, ...rest } = SCALARS
    expect(() => budgetFromFiles(rest)).toThrow(`web/budget/${path} is missing`)
  })

  it.each([
    ['text', 'many'],
    ['a fraction', '28.5'],
    ['a text of a number', '"28500"'],
    ['zero', '0'],
    ['a negative number', '-1'],
    ['a number with units', '28k'],
    ['nothing', ''],
    ['a list', '[1]'],
    ['a number too big to be exact', '9007199254740993'],
  ])('refuses a limit that is not one whole number of bytes above zero: %s', (_what, text) => {
    expect(() => budgetFromFiles({ ...SCALARS, 'chunks/A.json': text })).toThrow('web/budget/chunks/A.json: a limit is one whole number of bytes above zero')
    expect(() => budgetFromFiles({ ...SCALARS, 'totalJsGzip.json': text })).toThrow('web/budget/totalJsGzip.json: a limit is one whole number of bytes above zero')
  })

  it.each(['notes.json', 'initialJsGzip.txt', 'chunks/A.txt', 'chunks/A/B.json', 'chunks/.json', 'chunks/a b.json', 'chunks/A.json.bak', 'a/chunks/A.json', 'initialJsGzip.json.bak', 'a/initialJsGzip.json', 'other/A.json', 'growth/A/B.json', 'growth/.json', 'a/growth/A.json', 'loadGzip.json', 'firstDeskMs.json'])(
    'refuses a file that is no limit, so that a misspelt one is not silently ignored: %s',
    (path) => {
      expect(() => budgetFromFiles({ ...SCALARS, [path]: '1\n' })).toThrow(`web/budget/${path} is not a limit`)
    },
  )

  it('accepts the limits of the load test as whole numbers, and does not need them to weigh', () => {
    expect(budgetFromFiles({ ...SCALARS, 'firstDeskColdPercentOfReference.json': '400\n', 'firstDeskWarmMs.json': '678\n' })).toEqual(budgetFromFiles(SCALARS))
    expect(() => budgetFromFiles({ ...SCALARS, 'firstDeskColdPercentOfReference.json': '4.5\n' })).toThrow('a limit is one whole number of bytes above zero')
    expect(() => budgetFromFiles({ ...SCALARS, 'firstDeskWarmMs.json': '0\n' })).toThrow('a limit is one whole number of bytes above zero')
  })

  it('reads the budget of a base that still has a limit of the first desk the load test does not read, and ignores it', () => {
    expect(budgetFromFiles({ ...SCALARS, 'firstDeskColdMs.json': '1000\n', 'firstDeskWarmPercentOfReference.json': '200\n' })).toEqual(budgetFromFiles(SCALARS))
  })

  it('does not take the name of a chunk for a property of an object', () => {
    const budget = budgetFromFiles({ ...SCALARS, 'chunks/__proto__.json': '7\n', 'chunks/constructor.json': '9\n' })
    expect(Object.keys(budget.loadGzip).sort()).toEqual(['__proto__', 'constructor'])
    expect(Object.getPrototypeOf(budget.loadGzip)).toBe(Object.prototype)
  })
})

describe('a limit for a chunk that the build does not have', () => {
  const budget = budgetFromFiles({ ...SCALARS, 'chunks/Markdown.json': '50000\n', 'chunks/Gone.json': '9000\n' })

  it('is named, one sentence for each, with the file to take out', () => {
    const built = [asset('index-AbCdEfGh.js', 90_000, true), asset('Markdown-12345678.js')]
    expect(unusedLimits(built, budget)).toEqual(['The budget has a limit for the chunk Gone, and the build has no such chunk: take web/budget/chunks/Gone.json out, or name the chunk it is now.'])
  })

  it('is none when every limit names a lazy chunk of the build, whatever else the build holds', () => {
    const built = [asset('index-AbCdEfGh.js', 90_000, true), asset('Markdown-12345678.js'), asset('Gone-12345678.js'), asset('Other-12345678.js')]
    expect(unusedLimits(built, budget)).toEqual([])
  })

  it('does not count the script every page loads, a style, or a chunk of another name that starts the same', () => {
    expect(unusedLimits([asset('Gone-12345678.js', 1_000, true), asset('Markdown-12345678.js')], budget)).toHaveLength(1)
    expect(unusedLimits([asset('Gone-12345678.css', 1_000, false, 'css'), asset('Markdown-12345678.js')], budget)).toHaveLength(1)
    expect(unusedLimits([asset('GoneNot-12345678.js'), asset('Markdown-12345678.js')], budget)).toHaveLength(1)
  })

  it('is named for the allowance of a chunk too, with the folder it is in', () => {
    const allowance = budgetFromFiles({ ...SCALARS, 'growth/Gone.json': '9000\n' })
    expect(unusedLimits([asset('Markdown-12345678.js')], allowance)).toEqual(['The budget has a limit for the chunk Gone, and the build has no such chunk: take web/budget/growth/Gone.json out, or name the chunk it is now.'])
    expect(unusedLimits([asset('Gone-12345678.js')], allowance)).toEqual([])
  })

  it('is every such limit, in the order of the files', () => {
    const many = budgetFromFiles({ ...SCALARS, 'chunks/B.json': '1\n', 'chunks/A.json': '1\n' })
    expect(unusedLimits([], many)).toHaveLength(2)
    expect(unusedLimits([], many)[0]).toContain('chunk B,')
  })
})

describe('what keeps the build from meeting its budget', () => {
  const budget = budgetFromFiles({ ...SCALARS, 'chunks/Markdown.json': '50000\n', 'chunks/Gone.json': '9000\n' })

  it('is what is over a limit first, and then the limits for a chunk the build does not have', () => {
    const built = [asset('index-AbCdEfGh.js', 100_001, true), asset('Markdown-12345678.js')]
    const found = budgetProblems(built, budget, 'judge')
    expect(found).toHaveLength(2)
    expect(found[0]).toContain('script every page loads')
    expect(found[1]).toContain('chunk Gone,')
  })

  it('is nothing for a build within the budget that has every chunk named', () => {
    expect(budgetProblems([asset('index-AbCdEfGh.js', 90_000, true), asset('Markdown-12345678.js'), asset('Gone-12345678.js')], budget, 'judge')).toEqual([])
  })

  it('is not what all the script weighs, however far it is over the number on record', () => {
    const light = budgetFromFiles({ ...SCALARS, 'totalJsGzip.json': '1\n' })
    expect(budgetProblems([asset('index-AbCdEfGh.js', 90_000, true), asset('Other-12345678.js')], light, 'judge')).toEqual([])
  })

  it('is only the limits for a chunk the build does not have while the limits are recorded', () => {
    const built = [asset('index-AbCdEfGh.js', 100_001, true), asset('Markdown-12345678.js')]
    expect(budgetProblems(built, budget, 'record')).toEqual([expect.stringContaining('chunk Gone,')])
  })
})

describe('the files of web/budget', () => {
  const dir = join(process.cwd(), 'budget')

  it('read as a budget, every limit a whole number', () => {
    const budget = budgetFromFiles(readBudgetFiles(dir))
    expect(Object.keys(budget.loadGzip).length).toBeGreaterThan(0)
    expect(Object.values(budget.loadGzip).every((limit) => Number.isInteger(limit) && limit > 0)).toBe(true)
  })

  it('hold each limit alone on the one line of its file, so an edit of one limit never touches another', () => {
    const files = readBudgetFiles(dir)
    expect(Object.keys(files).length).toBeGreaterThan(6)
    for (const [path, text] of Object.entries(files)) expect(text, path).toMatch(/^\d+\n$/)
  })

  it('are in two folders, chunks/ and growth/, besides the ones that are scalar limits, and are read with the path under budget/', () => {
    const folders = readdirSync(dir, { withFileTypes: true }).filter((one) => one.isDirectory()).map((one) => one.name)
    expect(folders.filter((one) => one !== 'growth')).toEqual(['chunks'])
    expect(Object.keys(readBudgetFiles(dir)).every((path) => !path.startsWith('/') && !path.includes('..'))).toBe(true)
  })
})
