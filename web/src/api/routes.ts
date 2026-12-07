// A call of the Client API, named by its route template as the node names it (`GET /api/orgs/{org}/teams/{team}/view`) and given its
// path from that same template, so the two cannot drift: the template is what the page reports of how long a call took (never a
// path with an org or a team in it), and the path is what is asked. The node's own list of templates is testdata/route-templates.json.

/** A call: its route template, with the method, and the path with the values in it. */
export interface Target<Route extends string = string> {
  route: Route
  path: string
}

type Value = string | number

/**
 * A value that would not stay one path segment: empty, `.` or `..`, or text that cannot be written in an address (a lone surrogate). `encodeURIComponent` leaves `.` as it is and a URL parser resolves such a
 * segment, so a name in a node's or a runtime's answer (an org, a team, an agent, a ticket) could make the client ask for another route. The
 * call is refused before any request.
 */
export class UnsafeSegment extends Error {
  constructor() {
    super('A name in the node’s answer cannot be asked for: it is empty, “.” or “..”, or it is not text.')
    this.name = 'UnsafeSegment'
  }
}

/** The text as a part of an address; text that `encodeURIComponent` refuses (a lone surrogate, which a node's name may hold) is a name that cannot be asked for. */
function encoded(value: string): string {
  try {
    return encodeURIComponent(value)
  } catch {
    throw new UnsafeSegment()
  }
}

const isUnsafeSegment = (value: string): boolean => value === '' || value === '.' || value === '..'

/**
 * The target of a route template with the values of its `{name}` parts (each written as one path segment) and an optional query. A part
 * with no value, a value with no part, and a template that does not start with a method and `/api/` are mistakes of the code and throw. A
 * value that is empty, `.` or `..`, or text that cannot be written in an address, throws `UnsafeSegment`, whatever the route.
 */
export function at<Route extends `${'GET' | 'POST' | 'PUT' | 'DELETE'} /api/${string}`>(route: Route, values: Readonly<Record<string, Value>> = {}, query: Readonly<Record<string, Value | undefined>> = {}): Target<Route> {
  const template = route.slice(route.indexOf(' ') + 1)
  const wanted = [...template.matchAll(/\{([a-z]+)\}/g)].map((found) => found[1] ?? '' /* stand-in-ok(index): a part found by the pattern has its name */)
  const given = Object.keys(values)
  if (wanted.length !== given.length || wanted.some((name) => !Object.hasOwn(values, name))) throw new Error(`${route} takes {${wanted.join('}, {')}} and was given ${given.join(', ') || 'nothing'}`)
  if (wanted.some((name) => isUnsafeSegment(String(values[name])))) throw new UnsafeSegment()
  const path = template.replace(/\{([a-z]+)\}/g, (_part, name: string) => encoded(String(values[name])))
  const pairs = Object.entries(query).flatMap(([key, value]) => (value === undefined ? [] : [`${encoded(key)}=${encoded(String(value))}`]))
  return { route, path: pairs.length === 0 ? path : `${path}?${pairs.join('&')}` }
}
