import { defineConfig, mergeConfig } from 'vitest/config'
import base from './vitest.config.ts'

// The tests as Stryker runs them: a failing test is the answer ("this mutant is caught"), so it is not retried
// the way CI retries a flake, and the flake reporter has nothing to say about a mutant.
export default mergeConfig(
  base,
  defineConfig({ test: { retry: 0, reporters: ['default'] } }),
)
