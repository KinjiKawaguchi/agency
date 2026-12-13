import { afterEach, describe, expect, it, vi } from 'vitest'
import type { FullConfig, TestCase, TestResult } from '@playwright/test/reporter'
import FileTimesReporter, { FILE_TIMES_PREFIX, roundedSeconds } from '../../e2e/fileTimesReporter'

const config = { rootDir: '/repo/web', projects: [{ testDir: '/repo/web/e2e' }] } as unknown as FullConfig
const test = (file: string) => ({ location: { file } }) as unknown as TestCase
const took = (duration: number) => ({ duration }) as unknown as TestResult

describe('the reporter that prints the seconds of each test file', () => {
  afterEach(() => vi.restoreAllMocks())

  const printed = (run: (reporter: FileTimesReporter) => void): unknown => {
    const write = vi.spyOn(process.stdout, 'write').mockReturnValue(true)
    const reporter = new FileTimesReporter()
    reporter.onBegin(config)
    run(reporter)
    reporter.onEnd()
    const line = write.mock.calls.map(([text]) => String(text)).join('').split('\n').find((one) => one.startsWith(FILE_TIMES_PREFIX))
    return line === undefined ? undefined : JSON.parse(line.slice(FILE_TIMES_PREFIX.length))
  }

  it('adds up the tests of a file and names the file relative to the folder of the tests', () => {
    expect(
      printed((reporter) => {
        reporter.onTestEnd(test('/repo/web/e2e/b.spec.ts'), took(4_000))
        reporter.onTestEnd(test('/repo/web/e2e/a.spec.ts'), took(1_000))
        reporter.onTestEnd(test('/repo/web/e2e/a.spec.ts'), took(2_500))
        reporter.onTestEnd(test('/repo/web/e2e/sub/c.spec.ts'), took(10_400))
      }),
    ).toEqual({ 'a.spec.ts': 4, 'b.spec.ts': 4, 'sub/c.spec.ts': 10 })
  })

  it('names the spec file a test is in, not the helper whose test() call made it', () => {
    const fileSuite = { type: 'file', location: { file: '/repo/web/e2e/page-loads.spec.ts' } }
    const describe = { type: 'describe', location: { file: '/repo/web/e2e/pageRun.ts' }, parent: fileSuite }
    const made = { location: { file: '/repo/web/e2e/pageRun.ts' }, parent: describe } as unknown as TestCase
    expect(printed((reporter) => reporter.onTestEnd(made, took(6_000)))).toEqual({ 'page-loads.spec.ts': 6 })
  })

  it('counts the try of a test that is run again, which the leg also paid for', () => {
    expect(
      printed((reporter) => {
        reporter.onTestEnd(test('/repo/web/e2e/a.spec.ts'), took(20_000))
        reporter.onTestEnd(test('/repo/web/e2e/a.spec.ts'), took(21_000))
      }),
    ).toEqual({ 'a.spec.ts': 41 })
  })

  it('prints the files in the order of their names, so that two runs print the same line', () => {
    const table = printed((reporter) => {
      reporter.onTestEnd(test('/repo/web/e2e/z.spec.ts'), took(1_000))
      reporter.onTestEnd(test('/repo/web/e2e/m.spec.ts'), took(1_000))
      reporter.onTestEnd(test('/repo/web/e2e/a.spec.ts'), took(1_000))
    }) as Record<string, number>
    expect(Object.keys(table)).toEqual(['a.spec.ts', 'm.spec.ts', 'z.spec.ts'])
  })

  it('prints an empty table for a run that ran no test', () => {
    expect(printed(() => undefined)).toEqual({})
  })

  it('keeps tenths below 3 seconds and whole seconds from 3, as the table does', () => {
    expect(roundedSeconds(0.46)).toBe(0.5)
    expect(roundedSeconds(2.94)).toBe(2.9)
    expect(roundedSeconds(3)).toBe(3)
    expect(roundedSeconds(3.4)).toBe(3)
    expect(roundedSeconds(3.5)).toBe(4)
  })
})
