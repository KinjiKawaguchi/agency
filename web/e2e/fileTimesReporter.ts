import { relative } from 'node:path'
import type { FullConfig, Reporter, Suite, TestCase, TestResult } from '@playwright/test/reporter'

/** What a leg of the browser tests prints at its end: the seconds each test file took, in the shape of `e2e/timings.json`. */
export const FILE_TIMES_PREFIX = 'e2e file seconds: '

/** A time as the table keeps it: whole seconds from 3, tenths below. */
// Stryker disable next-line EqualityOperator: at exactly 3 seconds the whole and the tenth form give the same number
export const roundedSeconds = (seconds: number): number => (seconds >= 3 ? Math.round(seconds) : Math.round(seconds * 10) / 10)

/**
 * The test file a test is in: the file whose suite holds it, which is the file a leg selects, and not the place of its `test()` call, which may be a helper that a spec file calls.
 */
export function specFileOf(test: TestCase): string {
  for (let suite: Suite | undefined = test.parent; suite !== undefined; suite = suite.parent) if (suite.type === 'file' && suite.location !== undefined) return suite.location.file
  return test.location.file
}

/**
 * Adds up, for each test file, the seconds its tests took (every try of a test counts: the table is what a leg costs, a retry included), and prints them in one line when
 * the run ends. `scripts/ci/e2e-shards.py` cuts the legs from that table, so the table is renewed from the lines of the legs of one run on the runner that ran them, and
 * not from a machine that is slower or faster.
 */
export default class FileTimesReporter implements Reporter {
  private directory = ''
  private readonly milliseconds = new Map<string, number>()

  onBegin(config: FullConfig): void {
    this.directory = config.projects[0]?.testDir ?? config.rootDir
  }

  onTestEnd(test: TestCase, result: TestResult): void {
    const file = relative(this.directory, specFileOf(test))
    this.milliseconds.set(file, (this.milliseconds.get(file) ?? 0) + result.duration)
  }

  onEnd(): void {
    const table = Object.fromEntries([...this.milliseconds].sort(([one], [other]) => (one < other ? -1 : 1)).map(([file, ms]) => [file, roundedSeconds(ms / 1000)]))
    process.stdout.write(`\n${FILE_TIMES_PREFIX}${JSON.stringify(table)}\n`)
  }
}
