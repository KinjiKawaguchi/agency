// What a link in authored text may open, in one place, by the same rule as the Apple app's `LinkTarget`: an `http` or `https` URL whose authority, as it was
// written, is a host of letters, digits, dots and hyphens and an optional port, and nothing else. No user name or password (`https://a.test@b.test/` reads as
// `a.test` and opens `b.test`), no escape (`https://a.test%2Eb.test/`), no bracket and no backslash: the host the reader sees is the host the browser opens, and
// the browser's own reading of the address must give back that host as it was written. So a number in any shorthand (`127.1`, `0x7f.1`, `1.2.3.4.`), which the
// browser reads as another address, is no link, and four decimal parts are. And a link never leads to this machine, a private, link-local, shared or reserved
// network, or `localhost`, nor to a name of one label or of a network that is not the internet's (`.local`, `.home.arpa`, `.internal`, `.lan`): a click must not send
// the reader's browser to their own node or network. A public name that resolves to a private address cannot be told from here, and is not caught. Anything else
// is no link: it stays the words as written.

/** Names that are not the internet's: they lead to the reader's own network or machine, or to nothing. */
const PRIVATE_NAME_SUFFIXES = ['localhost', 'local', 'home.arpa', 'internal', 'lan']

/** A host in plain characters, and a port of digits. */
const PLAIN_AUTHORITY = /^([A-Za-z0-9.-]+)(?::[0-9]+)?$/

/** What stands between `://` and the first `/`, `?` or `#` of an address written with `://`: where the user name, the host and the port are. */
export function authorityOf(address: string): string {
  const rest = address.slice(address.indexOf('://') + 3)
  return rest.slice(0, rest.search(/[/?#]|$/))
}

/** Labels between the dots are not empty and do not begin or end with a hyphen; one trailing dot (a name written absolute) is allowed. */
function hasPlainLabels(name: string): boolean {
  const labels = name.split('.')
  const checked = name.endsWith('.') ? labels.slice(0, -1) : labels
  return checked.every((label) => label !== '' && !label.startsWith('-') && !label.endsWith('-'))
}

/** `0/8`, `10/8`, `100.64/10`, `127/8`, `169.254/16`, `172.16/12`, `192.168/16`, `198.18/15`, `224/4` and `240/4`. */
function isReserved(first: number, second: number): boolean {
  if (first === 0 || first === 10 || first === 127 || first >= 224) return true
  if (first === 169) return second === 254
  if (first === 192) return second === 168
  if (first === 172) return second >= 16 && second <= 31
  if (first === 100) return second >= 64 && second <= 127
  return first === 198 && (second === 18 || second === 19)
}

/**
 * Whether a host as the browser reads it is a name or an address of the internet. The browser writes an IPv4 address as four decimal parts, and takes a host whose
 * last label is a number only as one, so four numbers at its end are the whole host.
 */
function isPublicHost(host: string): boolean {
  const bare = host.endsWith('.') ? host.slice(0, -1) : host
  if (!bare.includes('.') || PRIVATE_NAME_SUFFIXES.some((suffix) => bare === suffix || bare.endsWith(`.${suffix}`))) return false
  const address = /(\d+)\.(\d+)\.\d+\.\d+$/.exec(bare)
  return address === null || !isReserved(Number(address[1]), Number(address[2]))
}

/** The URL a written address names, or `undefined` when it is not one that may be opened. */
export function openableUrl(written: string): URL | undefined {
  if (!URL.canParse(written)) return undefined
  const url = new URL(written)
  const name = PLAIN_AUTHORITY.exec(authorityOf(written))?.[1]
  const isWeb = url.protocol === 'http:' || url.protocol === 'https:'
  const isSeen = name !== undefined && name.toLowerCase() === url.hostname && hasPlainLabels(name)
  return isWeb && isSeen && isPublicHost(url.hostname) ? url : undefined
}
