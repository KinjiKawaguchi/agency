// Weighs the built client (dist/) and fails when it is over the budget (web/budget/, one limit to a file), or only says so while the limits are
// recorded (src/perf/judging.ts). Run by `npm run build`; `--table` prints the
// numbers and never fails, for a reader who wants them.
//   --dist <dir>     the built client to weigh (default: dist)
//   --budget <dir>   the folder of limits to hold it to (default: budget)
//   --weight <file>  writes what the client weighs, with the growth the budget allows, for check-growth.ts, and does not judge it: this is
//                    how the base of a pull request is weighed by the checks of the pull request
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { brotliCompressSync, constants } from 'node:zlib'
import { allTheScript, budgetFromFiles, budgetProblems, ceilingNotes, chunkName, loadOf, overBudget } from '../src/perf/budget.ts'
import { weightOf } from '../src/perf/growth.ts'
import { JUDGING, recorded } from '../src/perf/judging.ts'
import { readBudgetFiles } from './budgetFiles.ts'
import { weigh } from './weigh.ts'

/** Where each limit lives, for a person whose pull request is over one or kept the old web/budget.json. */
const WHERE = 'Where the limits are: web/budget/chunks/<chunk name>.json (the name is the file name without its hash, as the table above prints it; a chunk with no file takes web/budget/loadDefaultGzip.json), and web/budget/initialJsGzip.json, initialCssGzip.json, firstDeskColdPercentOfReference.json and firstDeskWarmMs.json. Each holds one whole number. What one pull request may add is web/budget/growthInitialJsGzip.json and growthLoadGzip.json, or growth/<chunk name>.json for a chunk with an allowance of its own (not to be raised in a feature pull request).'

const option = (name: string, fallback: string): string => (process.argv.includes(name) ? (process.argv[process.argv.indexOf(name) + 1] ?? fallback) : fallback)
const dist = option('--dist', join(import.meta.dirname, '..', 'dist'))
const budgetDir = option('--budget', join(import.meta.dirname, '..', 'budget'))
const assets = weigh(dist)
const weightFile = process.argv.includes('--weight') ? option('--weight', '') : undefined
if (weightFile !== undefined) {
  writeFileSync(weightFile, `${JSON.stringify(weightOf(assets, budgetFromFiles(readBudgetFiles(budgetDir)).growth))}\n`)
  process.exit(0)
}

const kb = (bytes: number): string => (bytes / 1000).toFixed(1).padStart(7)
const byFile = new Map(assets.map((one) => [one.file, one]))
console.log('\nWhat the browser downloads (kB):    raw   gzip  brotli   loading it takes')
for (const one of assets) {
  const brotli = brotliCompressSync(readFileSync(join(dist, 'assets', one.file)), { params: { [constants.BROTLI_PARAM_QUALITY]: 11 } }).length
  const takes = one.isInitial || one.kind === 'css' ? '' : kb(loadOf(one, byFile).gzip)
  console.log(`${one.isInitial ? 'every page ' : 'on demand  '}${chunkName(one.file).padEnd(22)} ${kb(one.raw)} ${kb(one.gzip)} ${kb(brotli)} ${takes}`)
}
if (process.argv.includes('--table')) process.exit(0)
// A web/budget.json left by a merge holds numbers that nothing reads, so it is refused by name.
if (existsSync(join(import.meta.dirname, '..', 'budget.json'))) {
  console.error('\nweb/budget.json must not exist: each limit is a file of web/budget/. Delete web/budget.json and write your number into the file of that limit.\n' + WHERE)
  process.exit(1)
}
const budget = budgetFromFiles(readBudgetFiles(budgetDir))
console.log(`\n${allTheScript(assets, budget)}`)
const found = budgetProblems(assets, budget, JUDGING)
if (found.length > 0) {
  console.error(`\nThe client does not meet its budget (web/budget/):\n- ${found.join('\n- ')}\nA limit is a ceiling with room in it, so a pull request that is over one has added a jump. If the weight is meant, raise the ceiling in the file of that limit and say in the pull request what grew (docs/releasing.md, step 7).\n${WHERE}`)
  process.exit(1)
}
const told = recorded(overBudget(assets, budget), JUDGING)
console.log(told.length > 0 ? `Over the budget (web/budget/), recorded and not judged (src/perf/judging.ts):\n- ${told.join('\n- ')}` : 'Within the budget (web/budget/).')
const notes = ceilingNotes(assets, budget)
if (notes.length > 0) console.log(`Note: ${notes.length === 1 ? 'a ceiling has' : `${notes.length} ceilings have`} little room left. A ceiling is looked at when a release is made (docs/releasing.md, step 7), and a pull request need not move it:\n- ${notes.join('\n- ')}`)
