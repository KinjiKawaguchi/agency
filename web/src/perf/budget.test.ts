import { ceilingNotes, ceilingOf, chunkName, lazyImports, loadOf, overBudget, staticImports, type Asset, type Budget } from './budget'

const asset = (file: string, gzip: number, isInitial = false, kind: Asset['kind'] = 'js', imports: string[] = []): Asset => ({ file, kind, isInitial, imports, raw: gzip * 3, gzip })
const budget: Budget = { initialJsGzip: 100_000, initialCssGzip: 10_000, loadGzip: { Markdown: 50_000 }, loadDefaultGzip: 20_000, totalJsGzip: 160_000, firstDeskPercentOfReference: { cold: 300, warm: 150 }, growth: { initialJsGzip: 2_000, loadGzip: 5_000 } }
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

describe('what loading a chunk asked for by another takes', () => {
  // A unit page (lazy) asks for its tabs with import(); each tab imports the modules the tabs share, which the build puts in the page's chunk.
  const index = asset('index-AbCdEfGh.js', 1_000, true)
  const asking = (file: string, gzip: number, imports: string[], asks: string[]): Asset => ({ ...asset(file, gzip, false, 'js', imports), lazyImports: asks })
  const loadIn = (parts: readonly Asset[], file: string) => loadOf(parts.find((one) => one.file === file) as Asset, new Map(parts.map((one) => [one.file, one])))

  it('does not charge a tab for the page that asked for it and what that page needs: they are in the browser first', () => {
    const parts = [index, asking('Page-12345678.js', 12_000, ['model-12345678.js'], ['Tab-12345678.js']), asset('model-12345678.js', 1_000), asset('Tab-12345678.js', 3_000, false, 'js', ['Page-12345678.js', 'model-12345678.js', 'own-12345678.js']), asset('own-12345678.js', 500)]
    expect(loadIn(parts, 'Tab-12345678.js')).toEqual({ gzip: 3_500, files: ['Tab-12345678.js', 'own-12345678.js'] })
    expect(overBudget(parts.map((one) => (one.file === 'Page-12345678.js' ? { ...one, gzip: 19_000 } : one)), budget)).toEqual([])
  })

  it('takes off only what every chunk that asks for it needs, when more than one does', () => {
    const parts = [index, asking('A-12345678.js', 1_000, ['s1-12345678.js', 's2-12345678.js'], ['T-12345678.js']), asking('B-12345678.js', 1_000, ['s1-12345678.js'], ['T-12345678.js']), asset('s1-12345678.js', 2_000), asset('s2-12345678.js', 4_000), asset('T-12345678.js', 3_000, false, 'js', ['s1-12345678.js', 's2-12345678.js'])]
    expect(loadIn(parts, 'T-12345678.js')).toEqual({ gzip: 7_000, files: ['T-12345678.js', 's2-12345678.js'] })
  })

  it('takes off nothing more than the script every page has when a chunk loaded with every page asks for it', () => {
    const parts = [{ ...index, lazyImports: ['T-12345678.js'] }, asking('Page-12345678.js', 9_000, [], ['T-12345678.js']), asset('T-12345678.js', 3_000, false, 'js', ['Page-12345678.js'])]
    expect(loadIn(parts, 'T-12345678.js').gzip).toBe(12_000)
  })

  it('charges a chunk that asks for itself all it needs: the first load has nothing of it yet', () => {
    const parts = [index, asking('T-12345678.js', 3_000, ['s-12345678.js'], ['T-12345678.js']), asset('s-12345678.js', 2_000)]
    expect(loadIn(parts, 'T-12345678.js').gzip).toBe(5_000)
  })

  it('counts a chunk itself even where the one that asks for it also imports it', () => {
    const parts = [index, asking('Page-12345678.js', 9_000, ['T-12345678.js'], ['T-12345678.js']), asset('T-12345678.js', 3_000)]
    expect(loadIn(parts, 'T-12345678.js').gzip).toBe(3_000)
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

describe('the files a script asks for later', () => {
  it('are the ones of its import(), in the quotes a build writes, once each, and not those it imports statically', () => {
    const source = 'const a=()=>import(`./Tab-AbCdEfGh.js`);const b=()=>import("./Sheet-12345678.js");const c=()=>import( \'./x.js\' );import{d}from"./static-12345678.js";const e=()=>import(`./Tab-AbCdEfGh.js`)'
    expect(lazyImports(source)).toEqual(['Tab-AbCdEfGh.js', 'Sheet-12345678.js', 'x.js'])
  })

  it('leave out a file of another folder and any text that is not an import()', () => {
    expect(lazyImports('import(`../up.js`);import("https://x/y.js");const s="import(./x.js)";myimport(`./z.js`)')).toEqual([])
  })
})

describe('the ceilings that a release looks at', () => {
  const none = [asset('index-AbCdEfGh.js', 80_000, true), asset('index-AbCdEfGh.css', 8_000, true, 'css'), asset('Markdown-12345678.js', 40_000)]

  it('are none for a client with room everywhere', () => {
    expect(ceilingNotes(none, budget)).toEqual([])
  })

  it('name the script every page loads when less than 1 kB of room is left, and not at exactly 1 kB', () => {
    expect(ceilingNotes([asset('index-AbCdEfGh.js', 99_000, true)], budget)).toEqual([])
    expect(ceilingNotes([asset('index-AbCdEfGh.js', 99_001, true)], budget)).toEqual(['The script every page loads is 99.0 kB gzipped; its ceiling is 100.0 kB, 1.0 kB of room left.'])
  })

  it('name the style, and a chunk against its own limit or the default, in that order', () => {
    const found = ceilingNotes([asset('index-AbCdEfGh.js', 99_500, true), asset('index-AbCdEfGh.css', 9_500, true, 'css'), asset('Markdown-12345678.js', 49_500), asset('Other-12345678.js', 19_500)], budget)
    expect(found).toHaveLength(5)
    expect(found[0]).toContain('script every page loads')
    expect(found[1]).toContain('style every page loads')
    expect(found[2]).toMatch(/chunk Markdown is 49\.5 kB gzipped; its ceiling is 50\.0 kB, 0\.5 kB of room left/)
    expect(found[3]).toMatch(/chunk Other is 19\.5 kB gzipped; its ceiling is 20\.0 kB/)
    expect(found[4]).toContain('All the script is 105% of its ceiling')
  })

  it('count what a chunk needs, as the limit does, and show no negative room for a ceiling that is passed', () => {
    const found = ceilingNotes([asset('Tab-12345678.js', 19_000, false, 'js', ['Part-12345678.js']), asset('Part-12345678.js', 1_500)], budget)
    expect(found.some((one) => one.includes('chunk Tab is 20.5 kB') && one.includes('0.0 kB of room left'))).toBe(true)
  })

  it('name all the script when it is past 90% of its ceiling, and not at 90%', () => {
    const roomy: Budget = { ...budget, loadDefaultGzip: 1_000_000 }
    expect(ceilingNotes([asset('index-AbCdEfGh.js', 80_000, true), asset('A-12345678.js', 64_000), asset('x-12345678.css', 90_000, false, 'css')], roomy)).toEqual([])
    expect(ceilingNotes([asset('index-AbCdEfGh.js', 80_000, true), asset('A-12345678.js', 64_001)], roomy)).toEqual(['All the script is 90% of its ceiling (144.0 kB of 160.0 kB).'])
  })
})

describe('the name of a chunk', () => {
  it('is the file without its hash and its extension', () => {
    expect(['Markdown-BvnFk_b2.js', 'index-CkEdG-6w.css', 'EvaluationPage-A_-1b2c3.js'].map(chunkName)).toEqual(['Markdown', 'index', 'EvaluationPage'])
    expect(chunkName('plain.js')).toBe('plain')
  })
})

describe('the ceiling for a weight', () => {
  it('is room for as much growth again, at least 2 kB, rounded up to 100 B', () => {
    expect(ceilingOf(49_124, 296)).toBe(51_200)
    expect(ceilingOf(28_042, 5_003)).toBe(33_100)
    expect(ceilingOf(5_161, 148)).toBe(7_200)
    expect(ceilingOf(6_307, 1_246)).toBe(8_400)
    expect(ceilingOf(4_243, 0)).toBe(6_300)
  })

  it('is exact when the sum is a multiple of 100, and takes the growth when it is the larger room', () => {
    expect(ceilingOf(1_000, 0)).toBe(3_000)
    expect(ceilingOf(1_000, 2_000)).toBe(3_000)
    expect(ceilingOf(1_000, 2_001)).toBe(3_100)
  })
})
