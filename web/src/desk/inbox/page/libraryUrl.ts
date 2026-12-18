// The short list of public libraries a page may name (docs/protocol.md, "Request pages"). An address is on the list only when the whole string, byte for byte, has one of the forms below: the host,
// then the pinned version in the path, then a file of a kind the page may load. It is never parsed first (a parser would resolve `..`, lower-case the host, drop a port and so make a different address of
// the one that was written), and the same rule is the one the node holds, so that the app asks the node for nothing that is off the list.

export type LibraryKind = 'script' | 'style' | 'font'

export interface LibraryUrl {
  url: string
  kind: LibraryKind
}

/** What each extension of a file is: the only extensions the forms below end in. */
const KINDS: Readonly<Record<string, LibraryKind>> = { js: 'script', mjs: 'script', css: 'style', woff2: 'font' }
const EXTENSIONS = Object.keys(KINDS).join('|')

/** An npm name, with its scope when it has one: lower case, and not starting with a dot or an underscore. */
const NAME = String.raw`(?:@[a-z0-9~-][a-z0-9._~-]*/)?[a-z0-9~-][a-z0-9._~-]*`
/** A version written out in full (MAJOR.MINOR.PATCH, and a pre-release): never a range, a tag or `latest`. */
const VERSION = String.raw`\d+\.\d+\.\d+(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?`
/** A file: segments of letters, digits, dot, underscore and hyphen, none of them `.` (and no `..` anywhere, below), ending in the extension of a script, a style or a font. */
const FILE = String.raw`(?:(?!\./)[A-Za-z0-9._-]+/)*[A-Za-z0-9._-]+\.(?:${EXTENSIONS})`
/** A library's name on cdnjs: not a dot. */
const LIBRARY = String.raw`(?!\./)[A-Za-z0-9._-]+`

const FORMS: readonly RegExp[] = [
  new RegExp(String.raw`^https://cdn\.jsdelivr\.net/npm/${NAME}@${VERSION}/${FILE}$`),
  new RegExp(String.raw`^https://unpkg\.com/${NAME}@${VERSION}/${FILE}$`),
  new RegExp(String.raw`^https://cdnjs\.cloudflare\.com/ajax/libs/${LIBRARY}/${VERSION}/${FILE}$`),
]

/** The longest address taken at all: a bound on the work the forms do on a string a page chose. */
const MAX_URL_LENGTH = 300

/** The address and its kind when it is on the list, or nothing. White space around it is not part of it. */
export function libraryUrlOf(address: string): LibraryUrl | undefined {
  const url = address.trim()
  if (url.length > MAX_URL_LENGTH || url.includes('..') || !FORMS.some((form) => form.test(url))) return undefined
  const kind = KINDS[url.slice(url.lastIndexOf('.') + 1)]
  return kind === undefined ? undefined : { url, kind }
}
