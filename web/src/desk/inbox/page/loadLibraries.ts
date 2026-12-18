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

/**
 * The libraries that could be had, in the order the page named them, up to the page's total: one that would pass it is "not available" too, and so is each after it. They are asked for together;
 * once one passes the total, the requests not yet answered are aborted, since nothing after it can be taken.
 */
export async function loadLibraries(refs: readonly LibraryRef[], fetchLibrary: FetchLibrary, signal: AbortSignal): Promise<LoadedLibrary[]> {
  const pastTotal = new AbortController()
  const asking = AbortSignal.any([signal, pastTotal.signal])
  const pending = refs.map((ref) => oneOf(ref, fetchLibrary, asking))
  const had: LoadedLibrary[] = []
  let total = 0
  for (const next of pending) {
    const library = await next
    if (library === undefined) continue
    total += new TextEncoder().encode(library.text).byteLength
    if (total > MAX_LIBRARIES_BYTES) pastTotal.abort()
    else had.push(library)
  }
  return had
}
