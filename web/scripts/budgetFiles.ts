// Reads the files of web/budget/ (one limit to a file) as the text of each by its path under that folder, for `budgetFromFiles`.
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import type { BudgetFiles } from '../src/perf/budget.ts'

export function readBudgetFiles(dir: string): BudgetFiles {
  const paths = readdirSync(dir, { recursive: true, encoding: 'utf8' }).filter((path) => statSync(join(dir, path)).isFile())
  return Object.fromEntries(paths.map((path) => [path, readFileSync(join(dir, path), 'utf8')]))
}
