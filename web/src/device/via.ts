import { printable } from '../shared/printable'

/** How a request reached the node, as the node wrote it when it took the request (never from what the request says). */
export type Via = { kind: 'access'; email: string } | { kind: 'oidc'; subject: string } | { kind: 'local' } | { kind: 'notRecorded' } | { kind: 'unknown' }

const text = (value: unknown): string | undefined => (typeof value === 'string' && value !== '' ? printable(value) : undefined)

/**
 * `via` of a request, read as it came over the wire: a request kept before the node wrote it has none (not recorded, never a guess), and a
 * kind this page does not know, or one with its address left out, is unknown and shows no address. What the node names is printed with each
 * hidden or reordering character as `?`, as a label is.
 */
export function viaOf(request: object): Via {
  const via: unknown = (request as { via?: unknown }).via
  if (via === undefined) return { kind: 'notRecorded' }
  if (typeof via !== 'object' || via === null) return { kind: 'unknown' }
  const { kind, email, subject } = via as { kind?: unknown; email?: unknown; subject?: unknown }
  if (kind === 'local') return { kind: 'local' }
  const address = kind === 'access' ? text(email) : kind === 'oidc' ? text(subject) : undefined
  if (address !== undefined) return kind === 'access' ? { kind: 'access', email: address } : { kind: 'oidc', subject: address }
  return { kind: 'unknown' }
}
