// Mutation testing of the lines a pull request changes in the client: Stryker runs on those lines only, and the survivors are named in the
// summary of the run. Report only unless MUTATION_BLOCKING=1, which fails the run when a mutant survived.
// MUTATION_BASE is the branch the pull request goes to (default: origin/$GITHUB_BASE_REF, else origin/main); MUTATION_MOST_LINES caps the run.
import { execFileSync, spawnSync } from 'node:child_process'
import { appendFileSync, existsSync, readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { addedRanges, select } from '../mutation/changedLines.ts'
import { testsFor, type Sources } from '../mutation/nearestTests.ts'
import { exitCodeOf, summary, untestedSummary, type Report } from '../mutation/survivors.ts'

const root = join(import.meta.dirname, '..')
const base = process.env.MUTATION_BASE ?? `origin/${process.env.GITHUB_BASE_REF ?? 'main'}`
const mostLines = Number(process.env.MUTATION_MOST_LINES ?? 120)
const isBlocking = process.env.MUTATION_BLOCKING === '1'

const say = (text: string): void => {
  console.log(text)
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${text}\n`)
}

const diff = execFileSync('git', ['diff', '-U0', '--relative', '--no-color', `${base}...HEAD`, '--', 'src'], { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 })
const selection = select(addedRanges(diff), mostLines)
if (selection.mutate.length === 0) {
  say("### Mutation testing of the web client's changed lines (report only)\n\nThis pull request changes no source line of the client that a test could pin.")
  process.exit(0)
}

const changedFiles = [...new Set(selection.mutate.map((range) => range.slice(0, range.lastIndexOf(':'))))]
const sources: Sources = Object.fromEntries(
  readdirSync(join(root, 'src'), { recursive: true, encoding: 'utf8' })
    .filter((name) => /\.tsx?$/.test(name))
    .map((name) => [`src/${name}`, readFileSync(join(root, 'src', name), 'utf8')]),
)
const choice = testsFor(changedFiles, sources)
const runSelection = { ...selection, testFiles: choice.testFiles.length > 0 ? choice.testFiles.length : undefined, untested: choice.testFiles.length > 0 ? choice.untested : undefined }

// Stryker's own copy of the project needs the TypeScript compiler's API, which TypeScript 7 does not have: it mutates in place and puts the files
// back (without their executable bit, so run it on a throwaway checkout, as CI does). It runs the tests nearest to the changed files (the first run of
// every test that reaches a screen's file is half the suite and takes minutes: mutation/nearestTests.ts), and, when no test is near any of them, the
// tests that import them by any path, and stops when there are none: then no test runs these lines, which is what the summary says.
const testArguments = choice.testFiles.length > 0 ? ['--testFiles', choice.testFiles.join(',')] : []
const run = spawnSync('npx', ['stryker', 'run', '--inPlace', '--mutate', selection.mutate.join(','), ...testArguments], { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 })
process.stdout.write(run.stdout)
process.stderr.write(run.stderr)
const reportFile = join(root, 'reports', 'mutation', 'mutation.json')
if (run.status !== 0 && `${run.stdout}${run.stderr}`.includes('No tests were executed')) {
  say(untestedSummary(changedFiles, selection))
  process.exit(isBlocking ? 1 : 0)
}
if (run.status !== 0 || !existsSync(reportFile)) {
  say(`### Mutation testing of the web client's changed lines (report only)\n\nStryker did not finish (exit ${run.status}), so no mutant was judged.`)
  process.exit(1)
}
const report = JSON.parse(readFileSync(reportFile, 'utf8')) as Report
say(summary(report, runSelection))
process.exit(exitCodeOf(report, isBlocking))
