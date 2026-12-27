import type { LibraryRef } from './libraryRefs'
import { MAX_LIBRARIES_BYTES, MAX_LIBRARY_BYTES } from './pageLimits'

// The libraries of a page, from the owner's home node: the page's frame asks no one, and neither does this device ask a public host. A library the node cannot give, that is too large, that does not
// match the integrity the page wrote, or that could not be put in a page whole is "not available": the page is drawn without it, and the device never asks the host itself.

/** What goes to the relay for a library: the address the page wrote, its kind, and its text. */
export interface LoadedLibrary {
  url: string
  kind: 'script' | 'style'
  text: string
}

/** Asks the node for the bytes of one library of the list; it rejects when the node does not give it. */
export type FetchLibrary = (url: string, signal: AbortSignal) => Promise<ArrayBuffer>

/** What would end an inline `script` or `style` early, or hide its end from the parser: such a file cannot be put in a page whole. */
const UNSAFE_INLINE = /<\/(script|style)|<!--/i

const ALGORITHMS: Readonly<Record<string, string>> = { sha256: 'SHA-256', sha384: 'SHA-384', sha512: 'SHA-512' }

const base64Of = (bytes: ArrayBuffer): string => btoa(String.fromCharCode(...new Uint8Array(bytes)))

/** Whether the bytes match one of the hashes of an `integrity` value; a value with no hash this browser knows checks nothing, as a browser does for a link. */
export async function matchesIntegrity(bytes: ArrayBuffer, integrity: string | undefined): Promise<boolean> {
  const tokens = integrity === undefined ? [] : integrity.split(/\s+/)
  const hashes = tokens.flatMap((token) => {
    const dash = token.indexOf('-')
    const algorithm = ALGORITHMS[token.slice(0, Math.max(dash, 0)).toLowerCase()]
    return algorithm === undefined ? [] : [{ algorithm, value: token.slice(dash + 1).replace(/\?.*$/, '') }]
  })
  if (hashes.length === 0) return true
  for (const hash of hashes) if (base64Of(await crypto.subtle.digest(hash.algorithm, bytes)) === hash.value) return true
  return false
}

async function textOf(bytes: ArrayBuffer, ref: LibraryRef): Promise<string | undefined> {
  if (bytes.byteLength === 0 || bytes.byteLength > MAX_LIBRARY_BYTES || !(await matchesIntegrity(bytes, ref.integrity))) return undefined
  try {
    const text = new TextDecoder('utf-8', { fatal: true }).decode(bytes)
    return UNSAFE_INLINE.test(text) ? undefined : text
  } catch {
    return undefined
  }
}

async function oneOf(ref: LibraryRef, fetchLibrary: FetchLibrary, signal: AbortSignal): Promise<LoadedLibrary | undefined> {
  if (ref.kind === 'font') return undefined
  try {
    const text = await textOf(await fetchLibrary(ref.url, signal), ref)
    return text === undefined ? undefined : { url: ref.url, kind: ref.kind, text }
  } catch {
    return undefined
  }
}

const byteLengthOf = (library: LoadedLibrary): number => new TextEncoder().encode(library.text).byteLength

/**
 * The first position at which the libraries answered so far, in the page's order, add up to more than the page's total, a library not yet answered counting as nothing. Whatever the others bring,
 * the total up to that position can only be larger, so every library after it is out.
 */
export function firstPastTotal(answered: readonly (number | undefined)[]): number | undefined {
  let total = 0
  for (const [position, size] of answered.entries()) {
    if (size === undefined) continue
    total += size
    if (total > MAX_LIBRARIES_BYTES) return position
  }
  return undefined
}

/** The libraries that came, in the order the page named them, up to the page's total: the one that passes it is "not available" too, and so is each after it. */
function withinTotal(loaded: readonly (LoadedLibrary | undefined)[]): LoadedLibrary[] {
  let total = 0
  return loaded.flatMap((library) => {
    if (library === undefined) return []
    total += byteLengthOf(library)
    return total > MAX_LIBRARIES_BYTES ? [] : [library]
  })
}

/**
 * The libraries that could be had, in the order the page named them, up to the page's total. They are asked for together, each with a request of its own; once the libraries answered pass the
 * total up to a position, no request after it keeps reading, since nothing after it can be taken.
 */
export async function loadLibraries(refs: readonly LibraryRef[], fetchLibrary: FetchLibrary, signal: AbortSignal): Promise<LoadedLibrary[]> {
  const requests = refs.map(() => new AbortController())
  const abortAll = (): void => requests.forEach((request) => request.abort())
  // Stryker disable ObjectLiteral,BooleanLiteral: a signal aborts once, so the listener runs once whether or not it is told to
  if (signal.aborted) abortAll()
  else signal.addEventListener('abort', abortAll, { once: true })
  // Stryker restore ObjectLiteral,BooleanLiteral
  const answered: (number | undefined)[] = refs.map(() => undefined)
  const loaded = await Promise.all(
    refs.map(async (ref, position) => {
      const library = await oneOf(ref, fetchLibrary, (requests[position] as AbortController).signal)
      answered[position] = library === undefined ? 0 : byteLengthOf(library)
      const cut = firstPastTotal(answered)
      if (cut !== undefined) requests.slice(cut + 1).forEach((request) => request.abort())
      return library
    }),
  )
  return withinTotal(loaded)
}
