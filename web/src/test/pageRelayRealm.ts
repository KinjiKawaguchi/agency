import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { createContext, runInContext, type Context } from 'node:vm'

/** The script of the relay of a request's page, as the node serves it. */
export const RELAY_SOURCE = readFileSync(join(process.cwd(), 'public/frame/page.js'), 'utf8')

/**
 * Runs the relay (public/frame/page.js) in a realm of its own, as a browser runs it in a frame of its own: the relay freezes the prototypes of its realm before it reads a page, and a test's realm is
 * not to be frozen with it. It is given the test's stand-ins for its parent and its listener, the test's document and parser, and the test's timers and clock, looked up at each call so that fake
 * timers reach it. Returns the relay's realm.
 */
export function runRelay(parent: unknown, addEventListener: (type: string, listener: (event: MessageEvent) => void) => void, document: Document, parser: typeof DOMParser): Context {
  const realm = createContext({
    parent,
    addEventListener,
    document,
    DOMParser: parser,
    setTimeout: (...args: Parameters<typeof setTimeout>) => globalThis.setTimeout(...args),
    clearTimeout: (...args: Parameters<typeof clearTimeout>) => globalThis.clearTimeout(...args),
    setInterval: (...args: Parameters<typeof setInterval>) => globalThis.setInterval(...args),
    get performance() {
      return globalThis.performance
    },
  })
  runInContext(RELAY_SOURCE, realm, { filename: 'page.js' })
  return realm
}

/** Whether the realm's prototypes of objects, arrays and functions are frozen. */
export const frozenPrototypes = (realm: Context): boolean[] => runInContext('[Object.prototype, Array.prototype, Function.prototype].map(function (one) { return Object.isFrozen(one) })', realm) as boolean[]
