// Where a request stands for the viewer by what they have just done, until the node's own word for it is read: put off, in talk, or waiting for them again.
import type { RequestHold, RequestInTalk } from './clientApi'
import { answerKey, requestKey, wordsKey, type Team } from './teams'

/** The group a request moves to: neither is the one of those that wait for the viewer. */
export interface MovedTo {
  held?: RequestHold
  inTalk?: RequestInTalk
}

export interface Move {
  /** The request, by its `requestKey`; or the comment on it, by its `wordsKey` (which decides a request without options, and moves none). */
  key: string
  to: MovedTo
  /** The moment this page learned that the node has it; none while the node has not said so. */
  takenAt?: number | undefined
}

let last = 0

/**
 * The moment of what happens now: later than every one before it, and never the same as another, which a clock does not promise. A reading of a team keeps the one it began at and a
 * write the one it was taken at, so that which of the two came first is known.
 */
export const nextMoment = (): number => (last += 1)

/** The team with the request in its new group alone, if it is the viewer's: one that has left them meanwhile is not brought back. */
function moved(team: Team, id: string, { held, inTalk }: MovedTo): Team {
  if (![team.mine, team.held, team.inTalk].some((group) => group?.has(id))) return team
  const isOther = (one: string): boolean => one !== id
  const group = <Value>(all: ReadonlyMap<string, Value> | undefined, value: Value | undefined): ReadonlyMap<string, Value> =>
    new Map([...(all ?? new Map<string, Value>()), ...(value === undefined ? [] : [[id, value] as const])].filter(([one, its]) => isOther(one) || its === value))
  const groups = { ...team, held: group(team.held, held), inTalk: group(team.inTalk, inTalk) }
  if (held === undefined && inTalk === undefined) return { ...groups, mine: new Set([...team.mine, id]) }
  // The viewer has seen the change by putting it off or commenting on it: the node drops the mark then too.
  return { ...groups, mine: new Set([...team.mine].filter(isOther)), changed: new Set([...(team.changed ?? new Set<string>())].filter(isOther)) }
}

/**
 * The team as a reading that began at `began` gave it, with each request where the last move that the reading may not have puts it. A reading that began after the node took the move is the
 * truth, whatever it says. A node that does not tell the groups apart has none to move a request to.
 */
export function withMoves(team: Team, began: number, moves: readonly Move[]): Team {
  const ahead = moves.filter(({ takenAt }) => takenAt === undefined || takenAt > began)
  if (ahead.length === 0 || team.hasGroups !== true) return team
  return team.view.requests.reduce((now, request) => {
    const keys = [requestKey(team.view, request), answerKey(team.view, request.answerWith)]
    const names = request.options.length === 0 ? keys : [...keys, ...keys.map(wordsKey)]
    const move = ahead.findLast(({ key }) => names.includes(key))
    return move === undefined ? now : moved(now, request.id, move.to)
  }, team)
}
