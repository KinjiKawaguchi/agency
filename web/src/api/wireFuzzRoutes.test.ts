import { readdirSync, readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { SURFACES } from '../test/wireFuzz/surfaces'

// A read added to the client is met by `wireFuzz.test.ts` only when it is in `SURFACES`: this reads the sources for the routes they ask for and fails for one that no call makes. It reads the
// text of the sources, which mutation testing rewrites, so it does not run there (`READS_THE_SOURCE_TEXT` in `vitest.mutation.config.ts`).

/** The GET routes the client asks for that are not fuzzed here, each with why. */
const NOT_FUZZED: Readonly<Record<string, string>> = {
  '/api/session': 'asked only to renew the write token after a write was refused for it, which no call of the client does by itself: `client.test.ts` drives it, with answers that are not a token',
}

/** The sources of the app that ask the node for something: not the tests, the stand-in node or the fuzz itself. */
function sourcesOf(directory: string): string[] {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const path = join(directory, entry.name)
    if (entry.isDirectory()) return ['mock', 'test'].includes(entry.name) ? [] : sourcesOf(path)
    return /\.tsx?$/.test(entry.name) && !/\.test\./.test(entry.name) ? [path] : []
  })
}

describe('every read of the client is fuzzed, or says why not', () => {
  it('has a call in SURFACES for each GET route that the sources ask for', () => {
    const routes = new Set(sourcesOf(resolve(process.cwd(), 'src')).flatMap((file) => [...readFileSync(file, 'utf8').matchAll(/at\('GET (\/api[^'?]*)'/g)].map((match) => match[1] as string)))
    expect(routes.size, 'no route was found in the sources').toBeGreaterThan(20)
    const asRegExp = (route: string): RegExp => new RegExp(`^${route.replaceAll(/\{[a-z]+\}/g, '[^/]+')}$`)
    const unnamed = [...routes].filter((route) => !SURFACES.some((surface) => asRegExp(route).test(surface.path)) && NOT_FUZZED[route] === undefined)
    expect(unnamed, 'a read that no call of SURFACES makes, nor NOT_FUZZED names').toEqual([])
    expect(Object.keys(NOT_FUZZED).filter((route) => !routes.has(route)), 'a route of NOT_FUZZED that no source asks for any more').toEqual([])
  })
})
