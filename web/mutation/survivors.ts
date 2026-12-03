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

const code = (text: string): string => `\`${text.replaceAll('`', "'")}\``

/** The summary: the verdict first, then one line for each survivor, then what was not looked at. */
export function summary(report: Report, selection: { lines: number; leftOut: number }): string {
  const survivors = survivorsOf(report)
  const tally = counts(report)
  const made = Object.values(tally).reduce((sum, count) => sum + count, 0)
  const head = [`### Mutation testing of the web client's changed lines (report only)`]
  head.push(`${selection.lines} changed lines were mutated: ${made} mutants, ${survivors.length} survived (${tally.NoCoverage ?? 0} on lines no test runs).`)
  if (selection.leftOut > 0) head.push(`**${selection.leftOut} more changed lines were not mutated:** a run looks at the first ${selection.lines}.`)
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
  return `### Mutation testing of the web client's changed lines (report only)\n\nNo test runs any of the ${selection.lines} changed lines: no test file imports ${files.length === 1 ? 'the file' : 'these files'}, so no mutant of them can be caught.${more}\n\n${names}\n`
}
