// Weighs the built client (dist/) and fails when it is over the budget (web/budget/, one limit to a file). Run by `npm run build`; `--table` prints the
// numbers and never fails, for a reader who wants them.
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { brotliCompressSync, constants, gzipSync } from 'node:zlib'
import { budgetFromFiles, budgetProblems, ceilingNotes, chunkName, lazyImports, loadOf, staticImports, type Asset } from '../src/perf/budget.ts'
import { readBudgetFiles } from './budgetFiles.ts'

/** Where each limit lives, for a person whose pull request is over one or kept the old web/budget.json. */
const WHERE = 'Where the limits are: web/budget/chunks/<chunk name>.json (the name is the file name without its hash, as the table above prints it; a chunk with no file takes web/budget/loadDefaultGzip.json), and web/budget/initialJsGzip.json, initialCssGzip.json, totalJsGzip.json, firstDeskColdMs.json and firstDeskWarmMs.json. Each holds one whole number.'

const dist = join(import.meta.dirname, '..', 'dist')
const index = readFileSync(join(dist, 'index.html'), 'utf8')
const initial = new Set([...index.matchAll(/(?:src|href)="\/assets\/([^"]+)"/g)].map((found) => found[1] ?? ''))

const assets: Asset[] = readdirSync(join(dist, 'assets'))
  .filter((file) => /\.(js|css)$/.test(file))
  .map((file) => {
    const bytes = readFileSync(join(dist, 'assets', file))
    const source = file.endsWith('.css') ? '' : bytes.toString('utf8')
    return { file, kind: file.endsWith('.css') ? 'css' : 'js', isInitial: initial.has(file), imports: staticImports(source), lazyImports: lazyImports(source), raw: bytes.length, gzip: gzipSync(bytes, { level: 9 }).length } satisfies Asset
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
// A web/budget.json left by a merge holds numbers that nothing reads, so it is refused by name.
if (existsSync(join(import.meta.dirname, '..', 'budget.json'))) {
  console.error('\nweb/budget.json must not exist: each limit is a file of web/budget/. Delete web/budget.json and write your number into the file of that limit.\n' + WHERE)
  process.exit(1)
}
const budget = budgetFromFiles(readBudgetFiles(join(import.meta.dirname, '..', 'budget')))
const found = budgetProblems(assets, budget)
if (found.length > 0) {
  console.error(`\nThe client does not meet its budget (web/budget/):\n- ${found.join('\n- ')}\nA limit is a ceiling with room in it, so a pull request that is over one has added a jump. If the weight is meant, raise the ceiling in the file of that limit and say in the pull request what grew (docs/releasing.md, step 7).\n${WHERE}`)
  process.exit(1)
}
console.log('Within the budget (web/budget/).')
const notes = ceilingNotes(assets, budget)
if (notes.length > 0) console.log(`Note: ${notes.length === 1 ? 'a ceiling has' : `${notes.length} ceilings have`} little room left. A ceiling is looked at when a release is made (docs/releasing.md, step 7), and a pull request need not move it:\n- ${notes.join('\n- ')}`)
