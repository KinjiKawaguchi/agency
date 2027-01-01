// The convergence answer comes from the node and is read once, here, before a screen sees it (docs/protocol.md, "Convergence"): the node has worked out
// which version each node of the org holds, the newest of them, and which node is late, so a screen draws that and works out nothing of its own. A node's
// label and origin are the home node's own records and are made printable; a team state or a reason code the web does not know (a newer node's) is read
// as `unknown`, and the reason the node wrote is made a peer's one line of text, drawn only when its code is not known.
import { peerText } from '../shared/peerText'
import { isId } from '../shared/idForm'
import { printable } from '../shared/printable'
import { readReasonCode } from '../shared/reasonCode'
import type { NodeConvergenceEntry, NodeConvergenceState, OrgConvergence, TeamConvergence } from './clientApi'
import { MalformedAnswer } from './malformedAnswer'

type Raw = Record<string, unknown>

const asObject = (value: unknown, what: string): Raw => {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) throw new MalformedAnswer(what)
  return value as Raw
}

const asList = (value: unknown, what: string): readonly unknown[] => {
  if (!Array.isArray(value)) throw new MalformedAnswer(what)
  return value
}

const text = (value: unknown, what: string): string => {
  if (typeof value !== 'string' || value === '') throw new MalformedAnswer(what)
  return value
}

const isWholeNumber = (value: unknown): value is number => Number.isSafeInteger(value)

/** A version of the definition: a whole number. The newest is 0 only when no node answered. */
const version = (value: unknown, what: string): number => {
  if (!isWholeNumber(value) || value < 0) throw new MalformedAnswer(what)
  return value
}

const optionalTime = (value: unknown, what: string): string | undefined => (value === undefined ? undefined : text(value, what))

function teamOf(raw: unknown): TeamConvergence {
  const given = asObject(raw, 'team')
  const team = text(given.team, 'team')
  if (!isId(team)) throw new MalformedAnswer('team')
  switch (given.state) {
    case 'running': {
      const applied = given.applied === undefined ? undefined : version(given.applied, 'applied version')
      return { team, state: 'running', ...(applied === undefined ? {} : { applied }) }
    }
    case 'notStarted':
    case 'notConfigured':
      return { team, state: given.state }
    default:
      if (typeof given.state !== 'string') throw new MalformedAnswer('team state')
      return { team, state: 'unknown' }
  }
}

function stateOf(given: Raw): NodeConvergenceState {
  switch (given.state) {
    case 'read': {
      if (typeof given.isLate !== 'boolean') throw new MalformedAnswer('late flag')
      const tookAt = optionalTime(given.tookAt, 'time it took the version')
      const behindSince = optionalTime(given.behindSince, 'time it is behind since')
      return { state: 'read', version: version(given.version, 'version'), ...(tookAt === undefined ? {} : { tookAt }), isLate: given.isLate, ...(behindSince === undefined ? {} : { behindSince }), teams: asList(given.teams, 'teams').map(teamOf) }
    }
    case 'unreachable': {
      const code = readReasonCode(given.code)
      if (code === undefined) throw new MalformedAnswer('reason code')
      return { state: 'unreachable', reason: peerText(text(given.reason, 'reason')), code }
    }
    case 'notOffered':
      return { state: 'notOffered', release: printable(text(given.release, 'release')) }
    default:
      throw new MalformedAnswer('node state')
  }
}

function nodeOf(raw: unknown): NodeConvergenceEntry {
  const given = asObject(raw, 'node')
  const node = asObject(given.node, 'node')
  if (typeof given.isHome !== 'boolean') throw new MalformedAnswer('home flag')
  return { node: { origin: printable(text(node.origin, 'origin')), label: printable(text(node.label, 'label')) }, isHome: given.isHome, ...stateOf(given) }
}

export function readConvergence(raw: unknown): OrgConvergence {
  const given = asObject(raw, 'answer')
  const newest = asObject(given.newest, 'newest version')
  const since = optionalTime(newest.since, 'time of the newest version')
  return {
    org: text(given.org, 'org'),
    newest: { version: version(newest.version, 'newest version'), ...(since === undefined ? {} : { since }) },
    nodes: asList(given.nodes, 'nodes').map(nodeOf),
  }
}
