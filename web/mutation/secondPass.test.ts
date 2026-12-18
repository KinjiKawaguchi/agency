import { testsFor } from './nearestTests'
import { merged, rangeOf, secondPassRanges } from './secondPass'
import { survivorsOf, type MutantReport, type Report } from './survivors'

const mutant = (status: string, line: number, replacement: string, columns: [number, number] = [5, 12]): MutantReport => ({
  mutatorName: 'ConditionalExpression',
  replacement,
  status,
  location: { start: { line, column: columns[0] }, end: { line, column: columns[1] } },
})
const source = ['export function f(a: number) {', '  if (a > 1) return 1', '  return 2', '}'].join('\n')

// `src/api/query.ts` has a test of its own; `src/desk/Page.tsx` has none: only a screen's test reaches it, through the app, so the first pass,
// which runs the nearest tests, runs no test of it.
const sources = {
  'src/api/query.ts': 'export const q = 1',
  'src/api/query.test.ts': "import { q } from './query'",
  'src/desk/Page.tsx': "import { q } from '../api/query'",
  'src/app/App.tsx': "import { Page } from '../desk/Page'",
  'src/test/render.tsx': "import { App } from '../app/App'",
  'src/desk/Page.test.tsx': "import { render } from '../test/render'",
}

const first: Report = {
  files: {
    'src/api/query.ts': { source, mutants: [mutant('Killed', 2, 'false'), mutant('Survived', 3, 'true', [3, 11])] },
    'src/desk/Page.tsx': { source, mutants: [mutant('NoCoverage', 2, 'false', [7, 12]), mutant('NoCoverage', 2, 'true', [7, 12])] },
  },
}

describe('the second pass of a mutation run', () => {
  it('puts the mutants of a file no test is near, and the survivors of the nearest tests, to every test again', () => {
    const choice = testsFor(['src/api/query.ts', 'src/desk/Page.tsx'], sources)
    expect(choice).toEqual({ testFiles: ['src/api/query.test.ts'], untested: ['src/desk/Page.tsx'] })
    expect(secondPassRanges(first, choice)).toEqual(['src/api/query.ts:3:2-3:11', 'src/desk/Page.tsx:2:6-2:12'])
  })

  it('has nothing to do when the first pass ran every test that reaches the files, or let nothing through', () => {
    expect(secondPassRanges(first, { testFiles: [], untested: ['src/desk/Page.tsx'] })).toEqual([])
    const allKilled: Report = { files: { 'src/api/query.ts': { source, mutants: [mutant('Killed', 2, 'false'), mutant('Timeout', 3, 'true')] } } }
    expect(secondPassRanges(allKilled, { testFiles: ['src/api/query.test.ts'], untested: [] })).toEqual([])
  })

  it('starts the range of a mutant a column before it, as Stryker counts a range from 0 and the report from 1', () => {
    expect(rangeOf('src/a.ts', mutant('Survived', 7, 'x', [87, 116]))).toBe('src/a.ts:7:86-7:116')
  })

  it('names as survivors only the mutants every test let through, and keeps the first verdict of the rest', () => {
    const second: Report = {
      files: {
        'src/api/query.ts': { source, mutants: [mutant('Survived', 3, 'true', [3, 11])] },
        'src/desk/Page.tsx': { source, mutants: [mutant('Killed', 2, 'false', [7, 12]), mutant('Killed', 2, 'true', [7, 12])] },
      },
    }
    const report = merged(first, second)
    expect(survivorsOf(report).map((one) => `${one.file}:${one.line}:${one.replacement}`)).toEqual(['src/api/query.ts:3:true'])
    expect(report.files['src/api/query.ts']?.mutants.map((one) => one.status)).toEqual(['Killed', 'Survived'])
    expect(report.files['src/desk/Page.tsx']?.mutants.map((one) => one.status)).toEqual(['Killed', 'Killed'])
  })

  it('takes a second verdict only for the same mutant: the same place, mutator and replacement', () => {
    const elsewhere: Report = {
      files: { 'src/desk/Page.tsx': { source, mutants: [mutant('Killed', 2, 'false', [7, 13]), { ...mutant('Killed', 2, 'true', [7, 12]), mutatorName: 'BooleanLiteral' }, mutant('Killed', 3, 'false', [7, 12])] } },
    }
    expect(merged(first, elsewhere).files['src/desk/Page.tsx']?.mutants.map((one) => one.status)).toEqual(['NoCoverage', 'NoCoverage'])
  })
})
