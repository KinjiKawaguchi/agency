// Fails when the built client (dist/) is heavier than the base of the pull request by more than one pull request may add (budget.json,
// `growth`, the base's own number). Run by the web checks of a pull request after check-budget.ts has weighed the base (`--weight`):
//   node scripts/check-growth.ts <weight of the base, as check-budget.ts --weight wrote it>
// While the limits are recorded (src/perf/judging.ts) it says so and does not fail.
// The ceilings (check-budget.ts) are for what many pull requests add up to; this is for what this one adds.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { grewTooMuch, weightOf, type Weight } from '../src/perf/growth.ts'
import { failing, JUDGING } from '../src/perf/judging.ts'
import { weigh } from './weigh.ts'

const baseFile = process.argv[2]
if (baseFile === undefined) {
  console.error('usage: node scripts/check-growth.ts <weight of the base>')
  process.exit(2)
}
const base = JSON.parse(readFileSync(baseFile, 'utf8')) as Weight
const head = weightOf(weigh(join(import.meta.dirname, '..', 'dist')), base.growth)
const found = grewTooMuch(base, head)
if (failing(found, JUDGING).length > 0) {
  console.error(`\nThis pull request makes the client heavier than one pull request may (the base's allowance, web/budget.json):\n- ${found.join('\n- ')}\nCut it, or split it into pull requests that each fit; a ceiling is not what is moved for this (web/README.md, Weight).`)
  process.exit(1)
}
if (found.length > 0) console.log(`More than one pull request may add, recorded and not judged (src/perf/judging.ts):\n- ${found.join('\n- ')}`)
else console.log(`Within what one pull request may add (the script every page loads +${((head.initialJsGzip - base.initialJsGzip) / 1000).toFixed(1)} kB of ${(base.growth.initialJsGzip / 1000).toFixed(1)} kB).`)
