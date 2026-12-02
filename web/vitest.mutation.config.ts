import { defineConfig, mergeConfig } from 'vitest/config'
import base from './vitest.config.ts'

// The tests as Stryker runs them: the client's own configuration, CI's retries included, so that a flake in the tests that cover a mutant does not
// call it caught or end the run; without the reporter that writes the flakes down, which has nothing to say about a mutant.
export default mergeConfig(base, defineConfig({ test: { reporters: ['default'] } }))
