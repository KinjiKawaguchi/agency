// Weighs a built client (dist/): each script and style under dist/assets, whether index.html loads it with the page, what it imports
// statically, and its size in gzip. check-budget.ts judges these against the ceilings and check-growth.ts against the base.
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { gzipSync } from 'node:zlib'
import { lazyImports, staticImports, type Asset } from '../src/perf/budget.ts'

export function weigh(dist: string): Asset[] {
  const index = readFileSync(join(dist, 'index.html'), 'utf8')
  const initial = new Set([...index.matchAll(/(?:src|href)="\/assets\/([^"]+)"/g)].map((found) => found[1] ?? ''))
  return readdirSync(join(dist, 'assets'))
    .filter((file) => /\.(js|css)$/.test(file))
    .map((file) => {
      const bytes = readFileSync(join(dist, 'assets', file))
      const source = file.endsWith('.css') ? '' : bytes.toString('utf8')
      return { file, kind: file.endsWith('.css') ? 'css' : 'js', isInitial: initial.has(file), imports: staticImports(source), lazyImports: lazyImports(source), raw: bytes.length, gzip: gzipSync(bytes, { level: 9 }).length } satisfies Asset
    })
    .sort((a, b) => Number(b.isInitial) - Number(a.isInitial) || b.gzip - a.gzip)
}
