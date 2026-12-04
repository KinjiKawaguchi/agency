import { existsSync } from 'node:fs'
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
