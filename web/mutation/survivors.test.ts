import { counts, exitCodeOf, FIRST_RUN_TIMED_OUT, judgement, summary, survivorsOf, unfinishedSecondPass, unfinishedSummary, untestedSummary, type MutantReport, type Report } from './survivors'

const mutant = (status: string, line: number, replacement: string, columns: [number, number] = [5, 12]): MutantReport => ({
  mutatorName: 'ConditionalExpression',
  replacement,
  status,
  location: { start: { line, column: columns[0] }, end: { line, column: columns[1] } },
})
const source = ['export function f(a: number) {', '  if (a > 1) return 1', '  return 2', '}'].join('\n')
const report: Report = {
  files: {
    'src/talk/b.ts': { source, mutants: [mutant('Killed', 2, 'false'), mutant('Survived', 3, 'true', [3, 11])] },
    'src/talk/a.ts': { source, mutants: [mutant('NoCoverage', 2, 'false', [7, 12]), mutant('Timeout', 2, 'x'), mutant('CompileError', 2, 'y')] },
  },
}

describe('what a mutation run found', () => {
  it('names a mutant no test caught with its file, line, code and replacement, in the order of the files and lines', () => {
    expect(survivorsOf(report)).toEqual([
      { file: 'src/talk/a.ts', line: 2, mutator: 'ConditionalExpression', original: 'a > 1', replacement: 'false', isUncovered: true },
      { file: 'src/talk/b.ts', line: 3, mutator: 'ConditionalExpression', original: 'return 2', replacement: 'true', isUncovered: false },
    ])
  })

  it('orders the survivors of a file by line as numbers, and shows a missing replacement as nothing', () => {
    const lines: Report = { files: { 'src/x.ts': { source, mutants: [mutant('Survived', 10, 'a'), mutant('Survived', 2, 'b'), { ...mutant('Survived', 3, ''), replacement: undefined }] } } }
    expect(survivorsOf(lines).map((one) => `${one.line}:${one.replacement}`)).toEqual(['2:b', '3:', '10:a'])
  })

  it('collapses the white space of what it shows, and cuts what is longer than 80 characters at 79 with an ellipsis', () => {
    const long = `${'a'.repeat(79)}b`
    const wide: Report = { files: { 'src/x.ts': { source: `  x   =\n  y`, mutants: [mutant('Survived', 1, ` ${'a'.repeat(81)}`, [3, 14]), mutant('Survived', 2, long)] } } }
    const [first, second] = survivorsOf(wide)
    expect(first?.original).toBe('x =')
    expect(first?.replacement).toBe(`${'a'.repeat(79)}…`)
    expect(second?.replacement).toBe(long)
  })

  it('counts the mutants by what became of them', () => {
    expect(counts(report)).toEqual({ Killed: 1, Survived: 1, NoCoverage: 1, Timeout: 1, CompileError: 1 })
  })

  it('reads a mutant over several lines from where it starts to where it ends', () => {
    const wide: Report = { files: { 'src/x.ts': { source, mutants: [{ ...mutant('Survived', 1, '{}'), location: { start: { line: 1, column: 8 }, end: { line: 3, column: 11 } } }] } } }
    expect(survivorsOf(wide)[0]?.original).toBe('function f(a: number) { … return 2')
    const cut: Report = { files: { 'src/x.ts': { source, mutants: [{ ...mutant('Survived', 1, '{}'), location: { start: { line: 1, column: 8 }, end: { line: 2, column: 7 } } }] } } }
    expect(survivorsOf(cut)[0]?.original).toBe('function f(a: number) { … if (')
  })

  it('says every mutant was caught when none survived, and how many lines were mutated', () => {
    const text = summary({ files: { 'src/a.ts': { source, mutants: [mutant('Killed', 2, 'false')] } } }, { lines: 12, leftOut: 0 })
    expect(text).toBe(
      "### Mutation testing of the web client's changed lines\n\n12 changed lines were mutated: 1 mutants, 0 survived (0 on lines no test runs).\n\nEvery mutant was caught by a test.\n",
    )
  })

  it('lists the survivors, says which no test runs, and says how many changed lines it left out', () => {
    const text = summary(report, { lines: 300, leftOut: 41 })
    expect(text).toContain('2 survived (1 on lines no test runs)')
    expect(text).toContain('`src/talk/a.ts:2` ConditionalExpression (no test runs it): `a > 1` → `false`')
    expect(text).toContain('`src/talk/b.ts:3` ConditionalExpression: `return 2` → `true`')
    expect(text).toContain('**41 more changed lines were not mutated:** a run looks at the first 300.')
    expect(text).toContain('// Stryker disable next-line all: why')
    expect(text).toContain('`false`\n- `src/talk/b.ts:3`')
    expect(text.startsWith("### Mutation testing of the web client's changed lines\n\n")).toBe(true)
    expect(text).toContain("changed lines\n\n300 changed lines were mutated")
    expect(text).toContain('(1 on lines no test runs).\n\n**41 more')
    expect(text).toContain('first 300.\n\nA survivor is a change to the line that no test notices')
  })

  it('shows a back tick of the code as a quote, so that the line stays one Markdown span', () => {
    const ticks: Report = { files: { 'src/x.ts': { source: 'a`b`c', mutants: [mutant('Survived', 1, '`x`', [1, 6])] } } }
    expect(summary(ticks, { lines: 1, leftOut: 0 })).toContain("`src/x.ts:1` ConditionalExpression: `a'b'c` → `'x'`")
  })
})

describe('which tests the mutants were put to', () => {
  const caught: Report = { files: { 'src/talk/a.ts': { source, mutants: [mutant('Killed', 2, 'false')] } } }

  it('says nothing about the tests when Stryker chose them itself', () => {
    expect(summary(caught, { lines: 3, leftOut: 0 })).not.toContain('nearest')
  })

  it('says how many test files the mutants were put to, and that they are the nearest ones', () => {
    expect(summary(caught, { lines: 3, leftOut: 0, testFiles: 2, untested: [] })).toContain('put to the 2 test files nearest to the changed files')
  })

  it('names the changed files that no chosen test reaches, so that a survivor there is read for what it is', () => {
    const text = summary(caught, { lines: 3, leftOut: 0, testFiles: 1, untested: ['src/talk/a.ts', 'src/talk/b.ts'] })
    expect(text).toContain('No test is near `src/talk/a.ts`, `src/talk/b.ts`, so its mutants are not put to one.')
  })

  it('says that what the nearest tests let through was put to every test, and then names no file as one no test is near', () => {
    const text = summary(caught, { lines: 3, leftOut: 0, testFiles: 1, untested: ['src/talk/a.ts'], againstEveryTest: 4 })
    expect(text).toContain('The 4 mutants they let through were put again to every test that reaches them, and a survivor below survived those too.')
    expect(text).not.toContain('No test is near')
  })

  it('says the second pass did not finish, and why when its first run of the tests ran out of time', () => {
    expect(unfinishedSecondPass(1, `x ${FIRST_RUN_TIMED_OUT} y`)).toBe(
      '**The second pass did not finish** (exit 1: its first run of all the tests took longer than `dryRunTimeoutMinutes` in `web/stryker.config.json` allows): the survivors below were put to the nearest tests only, and a test elsewhere may pin them.\n',
    )
    expect(unfinishedSecondPass(null, 'killed')).toContain('(exit null: the log of the run says why)')
  })

  it('names the untested files even when it says nothing of the chosen ones', () => {
    expect(summary(caught, { lines: 3, leftOut: 0, untested: ['src/talk/a.ts'] })).toContain('No test is near `src/talk/a.ts`')
  })
})

describe('when no test imports a changed file', () => {
  it('names the files and says no mutant of them can be caught', () => {
    expect(untestedSummary(['src/perf/band.ts'], { lines: 4, leftOut: 0 })).toBe(
      "### Mutation testing of the web client's changed lines\n\nNo test runs any of the 4 changed lines: no test file imports the file, so no mutant of them can be caught.\n\n- `src/perf/band.ts`\n",
    )
  })

  it('says “these files” for several, and how many changed lines it did not look at', () => {
    const text = untestedSummary(['src/a.ts', 'src/b.ts'], { lines: 120, leftOut: 30 })
    expect(text).toContain('no test file imports these files')
    expect(text).toContain('**30 more changed lines were not looked at:** a run looks at the first 120.')
    expect(text).toContain('- `src/a.ts`\n- `src/b.ts`\n')
  })
})

describe('a run that judged no mutant', () => {
  const only = (...statuses: string[]): Report => ({ files: { 'src/a.ts': { source, mutants: statuses.map((status) => mutant(status, 2, 'false')) } } })

  it('is judged when a test caught a mutant, none caught it, or no test runs the line, and not when every mutant was left out or invalid', () => {
    for (const status of ['Killed', 'Timeout', 'Survived', 'NoCoverage']) expect(judgement(only(status))).toBe('judged')
    expect(judgement(only('Ignored', 'CompileError', 'RuntimeError', 'Pending'))).toBe('none-run')
    expect(judgement(only('Ignored', 'Pending'))).toBe('none-run')
    expect(judgement(only('CompileError', 'CompileError'))).toBe('none-run')
    expect(judgement(only('Ignored'))).toBe('all-ignored')
    expect(judgement(only('Ignored', 'CompileError'))).toBe('all-ignored')
    expect(judgement(only('CompileError', 'Killed'))).toBe('judged')
  })

  it('has nothing to mutate when the report holds no mutant, in no file or in a file with none', () => {
    expect(judgement({ files: {} })).toBe('nothing-to-mutate')
    expect(judgement(only())).toBe('nothing-to-mutate')
  })

  it('fails the run only when no mutant could be put to a test, and a survivor fails it only when the run blocks', () => {
    expect(exitCodeOf(only('CompileError', 'RuntimeError'), false)).toBe(1)
    expect(exitCodeOf(only('Ignored', 'Pending'), true)).toBe(1)
    expect(exitCodeOf(only('Ignored', 'CompileError'), true)).toBe(0)
    expect(exitCodeOf(only(), false)).toBe(0)
    expect(exitCodeOf(only('Killed'), true)).toBe(0)
    expect(exitCodeOf(only('Survived'), false)).toBe(0)
    expect(exitCodeOf(only('NoCoverage'), true)).toBe(1)
  })

  it('says so for lines with nothing to put wrong, and never that every mutant was caught', () => {
    const text = summary(only(), { lines: 3, leftOut: 0 })
    expect(text).toBe(
      "### Mutation testing of the web client's changed lines\n\n**No mutant was judged:** the 3 changed lines hold nothing Stryker puts wrong (a comment, an import, a type), so there was nothing for a test to catch.\n",
    )
    expect(text).not.toContain('caught by a test')
  })

  it('says so, with what became of the mutants, when none could be put to a test, and how many lines it left out', () => {
    const text = summary(only('CompileError', 'CompileError', 'Pending'), { lines: 5, leftOut: 7 })
    expect(text).toContain('**No mutant was judged:** Stryker made 3 mutants and none of them could be put to a test (2 CompileError, 1 Pending): the run is at fault, not the lines.')
    expect(text).toContain('\n\n**7 more changed lines were not mutated:** a run looks at the first 5.\n')
    expect(text).not.toContain('caught by a test')
  })

  it('says that every mutant was left out, by file load or by a disable comment, and does not blame the run', () => {
    const text = summary(only('Ignored', 'Ignored', 'CompileError'), { lines: 2, leftOut: 0 })
    expect(text).toBe(
      "### Mutation testing of the web client's changed lines\n\n**No mutant was judged:** every mutant of the 2 changed lines was left out: each one runs only while its file loads (a constant, a function defined at the top of a file; `ignoreStatic` in `web/stryker.config.json`) or sits under a `// Stryker disable` comment, so no test was asked about them.\n",
    )
    expect(text).not.toContain('the run is at fault')
  })
})

describe('a run that ended without a report', () => {
  it('says no mutant was judged, with the exit status', () => {
    const text = unfinishedSummary(1, 'something else')
    expect(text).toContain("### Mutation testing of the web client's changed lines")
    expect(text).toContain('**No mutant was judged:** Stryker did not finish (exit 1)')
    expect(text).toContain('the log of the run says why')
    expect(text).not.toContain('dryRunTimeoutMinutes')
  })

  it('names the limit on the first run of the tests when Stryker says that ran out of time', () => {
    const text = unfinishedSummary(1, `12:00:00 (1) ERROR DryRunExecutor ${FIRST_RUN_TIMED_OUT}!`)
    expect(text).toContain('took longer than `dryRunTimeoutMinutes` in `web/stryker.config.json` allows')
    expect(text).not.toContain('the log of the run says why')
  })

  it('matches the words Stryker prints', () => {
    expect(FIRST_RUN_TIMED_OUT).toBe('Initial test run timed out')
  })
})
