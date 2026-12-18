// What a Stryker run says about the changed lines, as the summary a reviewer reads: the mutants no test caught, each with the file, the line,
// the code and what it was changed to. Pure: the report comes in as the parsed `mutation.json`.

export interface Location {
  readonly start: { readonly line: number; readonly column: number }
  readonly end: { readonly line: number; readonly column: number }
}

export interface MutantReport {
  readonly mutatorName: string
  readonly replacement?: string
  readonly status: string
  readonly location: Location
}

export interface Report {
  readonly files: Readonly<Record<string, { readonly source: string; readonly mutants: readonly MutantReport[] }>>
}

export interface Survivor {
  readonly file: string
  readonly line: number
  readonly mutator: string
  readonly original: string
  readonly replacement: string
  /** True when no test runs the line at all, which is a gap of its own. */
  readonly isUncovered: boolean
}

const SURVIVING = new Set(['Survived', 'NoCoverage'])
// What a test run decided about a mutant: a test caught it, none did, or none runs the line. The rest (invalid code, a mutant left out) was never put to a test.
const DECIDED = new Set(['Killed', 'Timeout', 'Survived', 'NoCoverage'])
const SHOWN = 80

const shortened = (text: string): string => {
  const oneLine = text.replace(/\s+/g, ' ').trim()
  return oneLine.length > SHOWN ? `${oneLine.slice(0, SHOWN - 1)}…` : oneLine
}

/** The code a mutant replaced: the text between its start and its end in the file. */
function originalOf(source: string, location: Location): string {
  const lines = source.split('\n')
  // Stryker disable next-line StringLiteral: a line the report names is in its source; the fallback is for the type
  const lineAt = (line: number): string => lines[line - 1] ?? ''
  const { start, end } = location
  if (start.line === end.line) return lineAt(start.line).slice(start.column - 1, end.column - 1)
  return `${lineAt(start.line).slice(start.column - 1)} … ${lineAt(end.line).slice(0, end.column - 1)}`
}

export function survivorsOf(report: Report): Survivor[] {
  return Object.entries(report.files).flatMap(([file, one]) =>
    one.mutants
      .filter((mutant) => SURVIVING.has(mutant.status))
      .map((mutant) => ({
        file,
        line: mutant.location.start.line,
        mutator: mutant.mutatorName,
        original: shortened(originalOf(one.source, mutant.location)),
        replacement: shortened(mutant.replacement ?? ''),
        isUncovered: mutant.status === 'NoCoverage',
      })),
  ).sort((a, b) => a.file.localeCompare(b.file) || a.line - b.line)
}

export function counts(report: Report): Record<string, number> {
  const tally: Record<string, number> = {}
  for (const one of Object.values(report.files)) {
    for (const mutant of one.mutants) tally[mutant.status] = (tally[mutant.status] ?? 0) + 1
  }
  return tally
}

const total = (tally: Record<string, number>): number => Object.values(tally).reduce((sum, count) => sum + count, 0)

const code = (text: string): string => `\`${text.replaceAll('`', "'")}\``

/** What a run was given to look at: the changed lines, and the tests chosen for them (none chosen is Stryker's own choice, every test that reaches a changed file). */
export interface RunSelection {
  readonly lines: number
  readonly leftOut: number
  readonly testFiles?: number
  /** The changed files that none of the chosen tests reaches. */
  readonly untested?: readonly string[]
  /** How many mutants the chosen tests let through and were put again to every test that reaches them (mutation/secondPass.ts). */
  readonly againstEveryTest?: number
}

/** The line that says which tests the mutants were put to, so that a survivor on a file nobody tests near is read for what it is. */
function testsNote(selection: RunSelection): string {
  const chosen = selection.testFiles === undefined ? '' : `The mutants were put to the ${selection.testFiles} test files nearest to the changed files (those that import them, or the files that import them), not to every test that reaches them.`
  const untested = selection.untested ?? []
  // A file no test is near was put to every test in the second pass, when there was one: then it is no longer a file without a test.
  const none = untested.length === 0 || selection.againstEveryTest !== undefined ? '' : ` No test is near ${untested.map((file) => `\`${file}\``).join(', ')}, so its mutants are not put to one.`
  const everyTest = selection.againstEveryTest === undefined ? '' : ` The ${selection.againstEveryTest} mutants they let through were put again to every test that reaches them, and a survivor below survived those too.`
  return `${chosen}${none}${everyTest}`.trim()
}

export type Judgement = 'judged' | 'nothing-to-mutate' | 'all-ignored' | 'none-run'

/** Whether the run judged any mutant: a report with none is no result, and must not read as one (“every mutant was caught” of no mutant at all). */
export function judgement(report: Report): Judgement {
  const tally = counts(report)
  if (total(tally) === 0) return 'nothing-to-mutate'
  if ([...DECIDED].some((status) => (tally[status] ?? 0) > 0)) return 'judged'
  const isOnlyLeftOut = Object.keys(tally).every((status) => status === 'Ignored' || status === 'CompileError') && (tally.Ignored ?? 0) > 0
  return isOnlyLeftOut ? 'all-ignored' : 'none-run'
}

/** What Stryker prints when its first run of all the tests, before any mutant, takes longer than `dryRunTimeoutMinutes` (web/stryker.config.json) allows. */
export const FIRST_RUN_TIMED_OUT = 'Initial test run timed out'

/** The summary when Stryker ended without a report: no mutant was judged, and when its own output says why (the first run of the tests ran out of time), so does the summary. */
export function unfinishedSummary(exitStatus: number | null, output: string): string {
  const why = output.includes(FIRST_RUN_TIMED_OUT)
    ? 'its first run of all the tests, before any mutant, took longer than `dryRunTimeoutMinutes` in `web/stryker.config.json` allows'
    : 'the log of the run says why'
  return `${HEADING}\n\n**No mutant was judged:** Stryker did not finish (exit ${exitStatus}): ${why}.\n`
}

/** The note when the second pass, of every test, ended without a report: the survivors that follow are of the nearest tests alone, and may be pinned elsewhere. */
export function unfinishedSecondPass(exitStatus: number | null, output: string): string {
  const why = output.includes(FIRST_RUN_TIMED_OUT) ? 'its first run of all the tests took longer than `dryRunTimeoutMinutes` in `web/stryker.config.json` allows' : 'the log of the run says why'
  return `**The second pass did not finish** (exit ${exitStatus}: ${why}): the survivors below were put to the nearest tests only, and a test elsewhere may pin them.\n`
}

/** The exit status of a run: a run that no mutant could be put to a test for is a failure of the run; a survivor is one only when the run is set to block. */
export function exitCodeOf(report: Report, isBlocking: boolean): number {
  if (judgement(report) === 'none-run') return 1
  return isBlocking && survivorsOf(report).length > 0 ? 1 : 0
}

const HEADING = "### Mutation testing of the web client's changed lines"

/** The summary of a run that judged no mutant: it says so, and why, and never that anything was caught. */
function unjudgedSummary(report: Report, selection: RunSelection): string {
  const tally = counts(report)
  const made = total(tally)
  const why =
    made === 0
      ? `the ${selection.lines} changed lines hold nothing Stryker puts wrong (a comment, an import, a type), so there was nothing for a test to catch.`
      : judgement(report) === 'all-ignored'
        ? `every mutant of the ${selection.lines} changed lines was left out: each one runs only while its file loads (a constant, a function defined at the top of a file; \`ignoreStatic\` in \`web/stryker.config.json\`) or sits under a \`// Stryker disable\` comment, so no test was asked about them.`
        : `Stryker made ${made} mutants and none of them could be put to a test (${Object.entries(tally).map(([status, count]) => `${count} ${status}`).join(', ')}): the run is at fault, not the lines.`
  const more = selection.leftOut > 0 ? `\n\n**${selection.leftOut} more changed lines were not mutated:** a run looks at the first ${selection.lines}.` : ''
  return `${HEADING}\n\n**No mutant was judged:** ${why}${more}\n`
}

/** The summary: the verdict first, then one line for each survivor, then what was not looked at. */
export function summary(report: Report, selection: RunSelection): string {
  if (judgement(report) !== 'judged') return unjudgedSummary(report, selection)
  const survivors = survivorsOf(report)
  const tally = counts(report)
  const made = total(tally)
  const head = [HEADING]
  head.push(`${selection.lines} changed lines were mutated: ${made} mutants, ${survivors.length} survived (${tally.NoCoverage ?? 0} on lines no test runs).`)
  if (selection.leftOut > 0) head.push(`**${selection.leftOut} more changed lines were not mutated:** a run looks at the first ${selection.lines}.`)
  if (testsNote(selection) !== '') head.push(testsNote(selection))
  if (survivors.length === 0) return `${head.join('\n\n')}\n\nEvery mutant was caught by a test.\n`
  const rows = survivors.map(
    (one) => `- \`${one.file}:${one.line}\` ${one.mutator}${one.isUncovered ? ' (no test runs it)' : ''}: ${code(one.original)} → ${code(one.replacement)}`,
  )
  return `${head.join('\n\n')}\n\nA survivor is a change to the line that no test notices: a test is missing, or the line does not decide anything (then say so with \`// Stryker disable next-line all: why\`).\n\n${rows.join('\n')}\n`
}

/** The summary when no test imports any changed file: Stryker has no test to run, so it judges nothing, and every mutant of these lines would survive. */
export function untestedSummary(files: readonly string[], selection: { lines: number; leftOut: number }): string {
  const names = files.map((file) => `- \`${file}\``).join('\n')
  const more = selection.leftOut > 0 ? `\n\n**${selection.leftOut} more changed lines were not looked at:** a run looks at the first ${selection.lines}.` : ''
  return `### Mutation testing of the web client's changed lines\n\nNo test runs any of the ${selection.lines} changed lines: no test file imports ${files.length === 1 ? 'the file' : 'these files'}, so no mutant of them can be caught.${more}\n\n${names}\n`
}
