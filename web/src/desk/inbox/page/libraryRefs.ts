import { MAX_LIBRARIES } from './pageLimits'
import { libraryUrlOf, type LibraryUrl } from './libraryUrl'

// The libraries a page names, found by parsing the page as it was received (`DOMParser` runs nothing): a `script` with an address, and a `link` that is a stylesheet and nothing else, whose address
// is on the list. The relay (public/frame/page.js) applies the same two tests when it puts a library in, so what is asked for here is what it can use, and a test runs both over the same pages.

/** A library a page named, with the integrity it wrote for it, which the app checks against what the node gave. */
export interface LibraryRef extends LibraryUrl {
  integrity: string | undefined
}

/** The types of a script that is code; any other is taken out by the relay and names no library. */
const CODE_TYPES: readonly string[] = ['', 'text/javascript', 'application/javascript', 'module']

function refOf(element: Element): LibraryRef | undefined {
  const isScript = element.localName === 'script'
  const type = element.getAttribute('type')
  if (isScript && type !== null && !CODE_TYPES.includes(type.trim().toLowerCase())) return undefined
  const relation = element.getAttribute('rel')
  if (!isScript && relation?.toLowerCase().split(/\s+/).filter(Boolean).join(' ') !== 'stylesheet') return undefined
  const address = element.getAttribute(isScript ? 'src' : 'href')
  const library = address === null ? undefined : libraryUrlOf(address)
  if (library === undefined || library.kind !== (isScript ? 'script' : 'style')) return undefined
  return { ...library, integrity: element.getAttribute('integrity')?.trim() || undefined }
}

/** The libraries of the list that a page names, each once and the first MAX_LIBRARIES of them, in the order the page names them. */
export function libraryRefsOf(html: string): LibraryRef[] {
  const document = new DOMParser().parseFromString(html, 'text/html')
  const refs = Array.from(document.querySelectorAll('script[src],link[href]')).flatMap((element) => {
    const ref = refOf(element)
    return ref === undefined ? [] : [ref]
  })
  return refs.filter((ref, index) => refs.findIndex((other) => other.url === ref.url) === index).slice(0, MAX_LIBRARIES)
}
