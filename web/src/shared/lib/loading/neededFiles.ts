import { fetchBuiltFile } from '../../../api/client'
import { FilesLostError } from '../../../api/errors'

const coming = new Map<string, Promise<void>>()
/** The scripts whose request ahead failed once in this page. */
const lost = new Set<string>()

/** A browser that does not know `modulepreload` never says how a request ahead ended: there the import alone asks, as it does without this. */
const canAskAhead = (): boolean => document.createElement('link').relList?.supports?.('modulepreload') === true

/** The browser's own request ahead: the import that follows takes what it brought, and the script is downloaded once. */
function askAhead(path: string): Promise<void> {
  return new Promise<void>((resolve, reject) => {
    const link = document.createElement('link')
    link.rel = 'modulepreload'
    link.crossOrigin = ''
    link.href = path
    link.addEventListener('load', () => resolve(), { once: true })
    link.addEventListener('error', () => {
      link.remove()
      reject(new FilesLostError(`A file of the page did not come: ${path}`))
    }, { once: true })
    document.head.append(link)
  })
}

/**
 * Whether a script that was lost before can be had again. Firefox does not send a request ahead a second time once it failed, so that this one is a plain request, and the script is downloaded
 * again by the import (the node lets no browser keep a file). A page in the script's place, which something before the node may give, is not the script.
 */
async function askAnew(path: string): Promise<void> {
  const answer = await fetchBuiltFile(path).catch(() => undefined)
  const kind = answer?.ok === true ? answer.headers.get('content-type') : null
  // Read to its end: a connection may drop while the script is on its way.
  const isWhole = kind !== null && /javascript/i.test(kind) && (await answer?.text().then(() => true, () => false)) === true
  if (!isWhole) throw new FilesLostError(`A file of the page did not come: ${path}`)
}

function bring(path: string): Promise<void> {
  const asked = (lost.has(path) ? askAnew(path) : askAhead(path)).catch((reason: unknown) => {
    lost.add(path)
    coming.delete(path)
    throw reason
  })
  coming.set(path, asked)
  return asked
}

/**
 * The scripts of an import, its own first, as the build lists them. Its own, once lost, is left to the import: no browser keeps the failure of a script that was imported itself, and a plain
 * request before it would download it twice.
 */
async function bringNeeded(paths: readonly string[]): Promise<void> {
  if (!canAskAhead()) return
  const [own] = paths
  const needed = paths.filter((path) => path.endsWith('.js') && !(path === own && lost.has(path)))
  await Promise.all(needed.map((path) => coming.get(path) ?? bring(path)))
}

/**
 * Imports a script once the scripts it needs are here, or fails without importing. WebKit keeps the failure of a script that another one needs for as long as the page is open, and then the
 * import never works again, however often it is asked for (e2e-browsers/importAgain.spec.ts). A request ahead leaves no such mark. Whatever did not come is a `FilesLostError`.
 *
 * `withStyles` is the build's own loader: it asks for the style sheets and calls what it is given once they are here. Both are asked for at once, so that a page waits for the slower and not for one after the other.
 */
export async function importOnceHere<Loaded>(paths: readonly string[], load: () => Promise<Loaded>, withStyles: (load: () => Promise<Loaded>) => Promise<Loaded>): Promise<Loaded> {
  const needed = bringNeeded(paths)
  // Where a style sheet is lost nobody waits for the scripts any more: their failure is told at the next try.
  needed.catch(() => undefined)
  return withStyles(async () => {
    await needed
    try {
      return await load()
    } catch (reason) {
      // A script that did not come is a `TypeError` in every browser; anything else is the script's own failure.
      throw reason instanceof TypeError ? new FilesLostError(undefined, { cause: reason }) : reason
    }
  })
}
