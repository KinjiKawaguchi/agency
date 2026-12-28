import react from '@vitejs/plugin-react'
import { availableParallelism } from 'node:os'
import { defineConfig } from 'vitest/config'
import { maxWorkersOf } from './src/test/maxWorkers'
import { iconSprite } from './vite/iconSprite.ts'

// Kept apart from vite.config.ts so tests do not load the dev-server mock node plugin.
/** A number from the run's id, so that every run has its own order and a rerun the same; without one (another CI), from the time. */
const seedOfRun = (runId: string | undefined): number => (runId !== undefined && /^\d+$/.test(runId) ? Number(runId) % 1_000_000 : Date.now() % 1_000_000)

export default defineConfig({
  plugins: [react(), iconSprite()],
  resolve: { tsconfigPaths: true },
  // The icons are one file shared with the iPhone and Android apps (design/icons), outside this folder.
  server: { fs: { allow: ['.', '../design/icons'] } },
  test: {
    globals: true,
    setupFiles: ['./src/test/setup.ts'],
    css: false,
    // mutation/ is the tooling that reads the lines a pull request changes (scripts/mutate-diff.ts); it is not the app.
    // A test of a screen (.test.tsx) draws it in jsdom, which costs about a third of a second each time it is made: a quarter of all the work of the suite. A test of
    // logic (.test.ts) has no page, so it runs in plain Node; one that does need a page says so in its first line: // @vitest-environment jsdom.
    projects: [
      { extends: true, test: { name: 'screens', environment: 'jsdom', include: ['src/**/*.test.tsx'] } },
      { extends: true, test: { name: 'logic', environment: 'node', include: ['src/**/*.test.ts', 'mutation/**/*.test.ts'] } },
    ],
    // Workers: VITEST_MAX_WORKERS if set, else the cores the machine shows, up to eight (src/test/maxWorkers.ts). A self-hosted runner shows 32 cores and may run on 4,
    // and vitest starts a worker per core it sees, which then fight over the few it has. The whole suite under a 4-CPU limit, median of three runs, wall time:
    //   32 workers (the default) 155 s | 4 workers 125 s | 6 workers 110 s | 8 workers 111 s | 12 workers 112 s
    // so eight is on the flat part, and it is the cap that costs a machine with more cores the least.
    maxWorkers: maxWorkersOf(process.env.VITEST_MAX_WORKERS, availableParallelism()),
    // Several agents share this machine and its load can be far above its cores; a test that is only slow
    // should not fail. A test that is wrong still fails, only later.
    testTimeout: 20_000,
    // A hook gets the same time as a test: a file that imports the pages it draws in a `beforeAll` (src/test/warmPages.ts) puts there what its first test would have spent inside its own 20 s,
    // and at the start of a run every worker does that at once with nothing transformed yet (on CI, one test of the same run took 21 s, the file of a hook that timed out at 10 s began in those seconds).
    hookTimeout: 20_000,
    // On CI a failing test is run twice more, and one that then passes is written down (see
    // src/test/flakyReporter.ts) and shown in the summary of the run, so a flake does not stop a merge
    // but does not go unseen either.
    retry: process.env.CI ? 2 : 0,
    // On CI the tests run in an order of the run's own, so that a test that only passes after another (a state it leaves, a page it left drawn) fails where it is found and not on the day
    // a test is added. The seed comes from the run, so the rerun of a run has the order of the run, and the log says it ("Running tests with seed"): `npx vitest run --sequence.seed=<it>`
    // runs it again here (with `--sequence.shuffle`).
    sequence: process.env.CI ? { shuffle: true, seed: seedOfRun(process.env.GITHUB_RUN_ID) } : {},
    reporters: process.env.CI ? ['default', './src/test/flakyReporter.ts'] : ['default'],
  },
})
