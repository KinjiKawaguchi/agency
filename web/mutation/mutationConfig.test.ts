import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import config, { READS_THE_SOURCE_TEXT } from '../vitest.mutation.config.ts'
import base from '../vitest.config.ts'

describe('the tests as Stryker runs them', () => {
  const exclude = config.test?.exclude ?? []

  it('leave out the tests that read the text of the sources, which Stryker instruments in place', () => {
    expect(READS_THE_SOURCE_TEXT).toContain('src/shared/standInValues.test.ts')
    for (const path of READS_THE_SOURCE_TEXT) expect(exclude).toContain(path)
  })

  it('name only files that exist, so that a rename does not leave a test running that should not', () => {
    for (const path of READS_THE_SOURCE_TEXT) expect(existsSync(join(import.meta.dirname, '..', path))).toBe(true)
  })

  it('keep what vitest leaves out by itself and run the tests of the client as they are', () => {
    expect(exclude).toContain('**/node_modules/**')
    expect(config.test?.include).toEqual(base.test?.include)
    expect(config.test?.retry).toBe(base.test?.retry)
  })
})

describe('the limit on the first run of the tests', () => {
  const stryker = JSON.parse(readFileSync(join(import.meta.dirname, '..', 'stryker.config.json'), 'utf8')) as { dryRunTimeoutMinutes?: number }

  // Stryker's own limit is 5 minutes. When no test is near a changed file the first run is every test that reaches it, which takes longer than that on a busy runner, and a run that times out there judges no mutant.
  it('is set, and longer than the five minutes Stryker allows by itself', () => {
    expect(stryker.dryRunTimeoutMinutes).toBeGreaterThan(5)
  })
})

describe('the mutants that run while a file loads', () => {
  const stryker = JSON.parse(readFileSync(join(import.meta.dirname, '..', 'stryker.config.json'), 'utf8')) as { ignoreStatic?: boolean }

  // The vitest runner puts a static mutant (a constant, a function defined at the top of a file) to every test but reports it as surviving although the same change by hand fails tests, so a survivor it files would not be real.
  it('are left out, so that no survivor is reported that the tests do catch', () => {
    expect(stryker.ignoreStatic).toBe(true)
  })
})
