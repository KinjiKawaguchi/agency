// The second pass of a mutation run (agency#4852): the first puts the mutants to the tests nearest to the changed files (nearestTests.ts), which
// is quick but misses a line that only a test elsewhere pins, and every line of a file that no test is near. The mutants it lets through are put
// again to every test that reaches them, and only those that survive that too are survivors, as the Rust side's second pass does
// (scripts/ci/mutants-in-diff.sh). Pure: the reports come in as the parsed `mutation.json`.
import type { TestChoice } from './nearestTests.ts'
import type { MutantReport, Report } from './survivors.ts'

const LET_THROUGH = new Set(['Survived', 'NoCoverage'])

/**
 * Stryker's `--mutate` range of one mutant. It takes the mutants that lie wholly inside a range, and a range starts at a column counted from 0
 * while the report counts from 1, so the range starts one column before the mutant and ends where it ends.
 */
export const rangeOf = (file: string, mutant: MutantReport): string => {
  const { start, end } = mutant.location
  return `${file}:${start.line}:${start.column - 1}-${end.line}:${end.column}`
}

/**
 * The ranges to put to every test: the mutants the first pass let through, each once. None when the first pass already ran every test that
 * reaches the changed files (no test was chosen for them), since a second run would be the same run.
 */
export function secondPassRanges(first: Report, choice: TestChoice): string[] {
  if (choice.testFiles.length === 0) return []
  const ranges = Object.entries(first.files).flatMap(([file, one]) => one.mutants.filter((mutant) => LET_THROUGH.has(mutant.status)).map((mutant) => rangeOf(file, mutant)))
  return [...new Set(ranges)]
}

const sameMutant = (one: MutantReport, other: MutantReport): boolean =>
  one.mutatorName === other.mutatorName &&
  one.replacement === other.replacement &&
  one.location.start.line === other.location.start.line &&
  one.location.start.column === other.location.start.column &&
  one.location.end.line === other.location.end.line &&
  one.location.end.column === other.location.end.column

/** The first report with each mutant the second pass judged again taking the second pass's verdict; the rest keep the first's. */
export function merged(first: Report, second: Report): Report {
  const files = Object.fromEntries(
    Object.entries(first.files).map(([file, one]) => {
      const again = second.files[file]?.mutants ?? []
      const mutants = one.mutants.map((mutant) => (LET_THROUGH.has(mutant.status) ? (again.find((other) => sameMutant(other, mutant)) ?? mutant) : mutant))
      return [file, { ...one, mutants }]
    }),
  )
  return { ...first, files }
}
