import { join } from 'node:path'
import { readBudgetFiles } from '../../scripts/budgetFiles'
import { budgetFromFiles, type Asset } from './budget'
import { grewTooMuch, weightOf, type Growth } from './growth'

const asset = (file: string, gzip: number, isInitial = false, imports: string[] = []): Asset => ({ file, kind: 'js', isInitial, imports, raw: gzip * 3, gzip })
const growth: Growth = { initialJsGzip: 2_000, loadGzip: 5_000, loadGzipOf: {} }
const base = weightOf([asset('index-AbCdEfGh.js', 100_000, true), asset('Tasks-12345678.js', 10_000)], growth)
const head = (initial: number, tasks: number, more: Asset[] = []) => weightOf([asset('index-AbCdEfGh.js', initial, true), asset('Tasks-12345678.js', tasks), ...more], growth)

describe('what a pull request weighs', () => {
  it('is the script every page loads, and what loading each lazy chunk takes by its name', () => {
    const parts = [asset('index-AbCdEfGh.js', 90_000, true), { ...asset('index-Zz.css', 5_000, true), kind: 'css' as const }, asset('A-12345678.js', 6_000, false, ['shared-12345678.js']), asset('shared-12345678.js', 3_000)]
    expect(weightOf(parts, growth)).toEqual({ initialJsGzip: 90_000, loadGzip: { A: 9_000, shared: 3_000 }, growth })
  })

  it('takes the heavier of two chunks of one name, and leaves a style out of the script', () => {
    const parts = [asset('x-87654321.js', 7_000), asset('x-12345678.js', 4_000), { ...asset('x-AbCdEfGh.css', 50_000), kind: 'css' as const }]
    expect(weightOf(parts, growth).loadGzip).toEqual({ x: 7_000 })
  })
})

describe('what one pull request adds', () => {
  it('may be the allowance exactly and nothing over it, for the script every page loads', () => {
    expect(grewTooMuch(base, head(102_000, 10_000))).toEqual([])
    const found = grewTooMuch(base, head(102_001, 10_000))
    expect(found).toEqual([expect.stringMatching(/script every page loads grew by 2\.0 kB gzipped \(100\.0 kB to 102\.0 kB\); one pull request may add 2\.0 kB/)])
  })

  it('may be the allowance exactly and nothing over it, for loading a chunk the base has', () => {
    expect(grewTooMuch(base, head(100_000, 15_000))).toEqual([])
    expect(grewTooMuch(base, head(100_000, 15_001))).toEqual([expect.stringMatching(/chunk Tasks grew by 5\.0 kB gzipped \(10\.0 kB to 15\.0 kB\); one pull request may add 5\.0 kB/)])
  })

  it('names each one that grew too much, and a script that got lighter is not one', () => {
    expect(grewTooMuch(base, head(103_000, 16_000))).toHaveLength(2)
    expect(grewTooMuch(base, head(50_000, 1_000))).toEqual([])
  })

  it('does not hold a chunk the base does not have to the growth: the ceilings hold a new screen to its own limit', () => {
    expect(grewTooMuch(base, head(100_000, 10_000, [asset('NewScreen-12345678.js', 18_000)]))).toEqual([])
  })

  it('is held to the allowance of its own that the base gives a chunk, and no other chunk is', () => {
    const own = weightOf([asset('Tasks-12345678.js', 10_000), asset('Goals-12345678.js', 10_000)], { ...growth, loadGzipOf: { Tasks: 24_000 } })
    const grown = (tasks: number, goals: number) => weightOf([asset('Tasks-12345678.js', tasks), asset('Goals-12345678.js', goals)], growth)
    expect(grewTooMuch(own, grown(34_000, 15_000))).toEqual([])
    expect(grewTooMuch(own, grown(34_001, 10_000))).toEqual([expect.stringMatching(/chunk Tasks grew by 24\.0 kB .*one pull request may add 24\.0 kB/)])
    expect(grewTooMuch(own, grown(10_000, 15_001))).toEqual([expect.stringMatching(/chunk Goals .*one pull request may add 5\.0 kB/)])
  })

  it('does not take the name of a chunk for a property of an object', () => {
    const heavy = weightOf([asset('index-AbCdEfGh.js', 1, true), asset('constructor-12345678.js', 9_000)], growth)
    expect(grewTooMuch(base, heavy)).toEqual([])
  })

  it('takes the allowance from the base, so a pull request cannot raise its own', () => {
    const generous = { ...head(110_000, 10_000), growth: { initialJsGzip: 50_000, loadGzip: 50_000, loadGzipOf: {} } }
    expect(grewTooMuch(base, generous)).toHaveLength(1)
    const generousChunk = { ...head(100_000, 16_000), growth: { initialJsGzip: 50_000, loadGzip: 50_000, loadGzipOf: { Tasks: 50_000 } } }
    expect(grewTooMuch(base, generousChunk)).toHaveLength(1)
  })

  it('does not depend on any other pull request: the same growth passes on a base that moved', () => {
    const moved = weightOf([asset('index-AbCdEfGh.js', 150_000, true), asset('Tasks-12345678.js', 10_000)], growth)
    const grown = weightOf([asset('index-AbCdEfGh.js', 151_500, true), asset('Tasks-12345678.js', 10_000)], growth)
    expect(grewTooMuch(base, head(101_500, 10_000))).toEqual([])
    expect(grewTooMuch(moved, grown)).toEqual([])
  })
})

describe('the allowance of the budget', () => {
  it('is what the files of web/budget/ say: 2 kB of the first script and 5 kB of every chunk, and more for the chunks that the common parts come to next', () => {
    const files = readBudgetFiles(join(process.cwd(), 'budget'))
    expect(budgetFromFiles(files).growth).toEqual({ initialJsGzip: 2_000, loadGzip: 5_000, loadGzipOf: { DeskPage: 30_500, HistorySection: 17_000, MembersSection: 16_000, 'page-rows': 13_000 } })
  })
})
