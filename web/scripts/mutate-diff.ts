// Mutation testing of the lines a pull request changes in the client: Stryker runs on those lines only, and the survivors are named in the
// summary of the run. With MUTATION_BLOCKING=1 (the pull request's run sets it) a survivor fails the run; without it a survivor is only reported.
// MUTATION_BASE is the branch the pull request goes to (default: origin/$GITHUB_BASE_REF, else origin/main); MUTATION_MOST_LINES caps the run.
import { execFileSync, spawnSync } from 'node:child_process'
import { appendFileSync, existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { addedRanges, select } from '../mutation/changedLines.ts'
import { testsFor, type Sources } from '../mutation/nearestTests.ts'
import { merged, secondPassRanges } from '../mutation/secondPass.ts'
import { exitCodeOf, summary, unfinishedSecondPass, unfinishedSummary, untestedSummary, type Report } from '../mutation/survivors.ts'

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
  say("### Mutation testing of the web client's changed lines\n\nThis pull request changes no source line of the client that a test could pin.")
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
  say(unfinishedSummary(run.status, `${run.stdout}${run.stderr}`))
  process.exit(1)
}
const first = JSON.parse(readFileSync(reportFile, 'utf8')) as Report

// The mutants the nearest tests let through, a file no test is near included, are put again to every test that reaches them (mutation/secondPass.ts),
// so that a line a test elsewhere pins is not named a survivor. The merged report is written where the first was: the nightly files its issues from it.
const again = secondPassRanges(first, choice)
const secondRun = again.length === 0 ? undefined : spawnSync('npx', ['stryker', 'run', '--inPlace', '--mutate', again.join(',')], { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 })
if (secondRun !== undefined) {
  process.stdout.write(secondRun.stdout)
  process.stderr.write(secondRun.stderr)
}
const isSecondDone = secondRun !== undefined && secondRun.status === 0 && existsSync(reportFile)
const report = isSecondDone ? merged(first, JSON.parse(readFileSync(reportFile, 'utf8')) as Report) : first
writeFileSync(reportFile, JSON.stringify(report))
if (secondRun !== undefined && !isSecondDone) say(unfinishedSecondPass(secondRun.status, `${secondRun.stdout}${secondRun.stderr}`))
say(summary(report, { ...runSelection, ...(isSecondDone ? { againstEveryTest: again.length } : {}) }))
process.exit(exitCodeOf(report, isBlocking))
