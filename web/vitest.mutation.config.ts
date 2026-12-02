import { defineConfig, mergeConfig } from 'vitest/config'
import base from './vitest.config.ts'

// The tests as Stryker runs them: the client's own configuration (CI's two retries too, since the first run of Stryker is of every test and a
// flake there ends the whole run), without the reporter that writes the flakes down, which has nothing to say about a mutant.
export default mergeConfig(base, defineConfig({ test: { reporters: ['default'] } }))
