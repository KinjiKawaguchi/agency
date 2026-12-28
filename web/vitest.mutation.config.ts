import { configDefaults, defineConfig, mergeConfig } from 'vitest/config'
import base from './vitest.config.ts'

// Tests that read the text of the sources. Stryker instruments the sources in place (its coverage counter is code in each of them), so a test of the text of the
// app finds the instrumentation and fails the first run, before any mutant is judged; and a change to the text is no behaviour a mutant could break.
export const READS_THE_SOURCE_TEXT = ['src/shared/standInValues.test.ts', 'src/api/wireFuzzRoutes.test.ts', 'src/entities/explanation/ui/linksGuard.test.ts']

// The tests as Stryker runs them: the client's own configuration, CI's retries included, so that a flake in the tests that cover a mutant does not
// call it caught or end the run; without the reporter that writes the flakes down, which has nothing to say about a mutant.
// The wire fuzz tests (`src/api/wireFuzz.test.ts`, `src/app/wireFuzzScreens.N.test.tsx`) cover nearly every reader and take more than a minute at their usual number of cases; a mutant is judged by the tests
// that cover it, one run each, so they run a few cases here and a few of the values at the edges (the same seed, so the same ones each time). A reader that a mutant breaks is still met by every fixture.
export const FEWER_FUZZ_CASES = { AGENCY_FUZZ_CASES: '40', AGENCY_FUZZ_RENDER_CASES: '2', AGENCY_FUZZ_RENDER_EDGES: '1', AGENCY_FUZZ_EDGES: '150' }

export default mergeConfig(base, defineConfig({ test: { reporters: ['default'], env: FEWER_FUZZ_CASES, exclude: [...configDefaults.exclude, ...READS_THE_SOURCE_TEXT] } }))
