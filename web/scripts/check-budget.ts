// Weighs the built client (dist/) and fails when it is over the budget (web/budget/, one limit to a file). Run by `npm run build`; `--table` prints the
// numbers and never fails, for a reader who wants them.
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { brotliCompressSync, constants, gzipSync } from 'node:zlib'
import { budgetFromFiles, budgetProblems, ceilingUsed, chunkName, loadOf, staticImports, type Asset } from '../src/perf/budget.ts'
import { readBudgetFiles } from './budgetFiles.ts'

const dist = join(import.meta.dirname, '..', 'dist')
const index = readFileSync(join(dist, 'index.html'), 'utf8')
const initial = new Set([...index.matchAll(/(?:src|href)="\/assets\/([^"]+)"/g)].map((found) => found[1] ?? ''))

const assets: Asset[] = readdirSync(join(dist, 'assets'))
  .filter((file) => /\.(js|css)$/.test(file))
  .map((file) => {
    const bytes = readFileSync(join(dist, 'assets', file))
    const imports = file.endsWith('.css') ? [] : staticImports(bytes.toString('utf8'))
    return { file, kind: file.endsWith('.css') ? 'css' : 'js', isInitial: initial.has(file), imports, raw: bytes.length, gzip: gzipSync(bytes, { level: 9 }).length } satisfies Asset
  })
  .sort((a, b) => Number(b.isInitial) - Number(a.isInitial) || b.gzip - a.gzip)

const kb = (bytes: number): string => (bytes / 1000).toFixed(1).padStart(7)
const byFile = new Map(assets.map((one) => [one.file, one]))
console.log('\nWhat the browser downloads (kB):    raw   gzip  brotli   loading it takes')
for (const one of assets) {
  const brotli = brotliCompressSync(readFileSync(join(dist, 'assets', one.file)), { params: { [constants.BROTLI_PARAM_QUALITY]: 11 } }).length
  const takes = one.isInitial || one.kind === 'css' ? '' : kb(loadOf(one, byFile).gzip)
  console.log(`${one.isInitial ? 'every page ' : 'on demand  '}${chunkName(one.file).padEnd(22)} ${kb(one.raw)} ${kb(one.gzip)} ${kb(brotli)} ${takes}`)
}
if (process.argv.includes('--table')) process.exit(0)
const budget = budgetFromFiles(readBudgetFiles(join(import.meta.dirname, '..', 'budget')))
const found = budgetProblems(assets, budget)
if (found.length > 0) {
  console.error(`\nThe client does not meet its budget (web/budget/):\n- ${found.join('\n- ')}\nIf the weight is meant, say so in its file of web/budget/ in the same pull request.`)
  process.exit(1)
}
console.log('Within the budget (web/budget/).')
const used = ceilingUsed(assets, budget)
if (used >= 0.9) console.log(`Note: all the script is ${Math.round(used * 100)}% of its ceiling (totalJsGzip). It is a ceiling with room, looked at when a release is made (docs/releasing.md); a pull request need not move it.`)
