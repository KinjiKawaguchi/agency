import { configDefaults, defineConfig, mergeConfig } from 'vitest/config'
import base from './vitest.config.ts'

// Tests that read the text of the sources. Stryker instruments the sources in place (its coverage counter is code in each of them), so a test of the text of the
// app finds the instrumentation and fails the first run, before any mutant is judged; and a change to the text is no behaviour a mutant could break.
export const READS_THE_SOURCE_TEXT = ['src/shared/standInValues.test.ts', 'src/desk/inbox/explanation/linksGuard.test.ts']

// The tests as Stryker runs them: the client's own configuration, CI's retries included, so that a flake in the tests that cover a mutant does not
// call it caught or end the run; without the reporter that writes the flakes down, which has nothing to say about a mutant.
export default mergeConfig(base, defineConfig({ test: { reporters: ['default'], exclude: [...configDefaults.exclude, ...READS_THE_SOURCE_TEXT] } }))
