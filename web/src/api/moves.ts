// Where a request stands for the viewer by what they have just done, until the node's own word for it is read: put off, in talk, or waiting for them again.
import type { RequestHold, RequestInTalk } from './clientApi'
import type { TeamRequest } from './teamview'
import { keysOf, wordsKey, type Team } from './teams'

/** The group a request moves to: neither is the one of those that wait for the viewer. */
export interface MovedTo {
  held?: RequestHold
  inTalk?: RequestInTalk
}

/** What the viewer's own putting off and taking back of a request is kept under, by its `requestKey`: a decision on the request has another key, and moves nothing. */
export const holdKey = (key: string): string => `hold:${key}`

export interface Move {
  /** The request, by its `holdKey`; or the comment on it, by its `wordsKey` (which decides a request without options, and moves none). */
  key: string
  into: MovedTo
  /** The moment this page learned that the node has it; none while the node has not said so. */
  takenAt?: number | undefined
}

let last = 0

/**
 * The moment of what happens now: later than every one before it, and never the same as another, which a clock does not promise. A reading of a team keeps the one it began at and a
 * write the one it was taken at, so that which of the two came first is known.
 */
export const nextMoment = (): number => (last += 1)

/**
 * The team as a reading that began at `began` gave it, with the moves that the reading may not have. A reading that began after the node took a move is the truth, whatever it says. A node
 * that does not tell the groups apart has none to move a request to.
 */
export function withMoves(team: Team, began: number, moves: readonly Move[]): Team {
  const ahead = moves.filter(({ takenAt }) => takenAt === undefined || takenAt > began)
  return ahead.length === 0 || team.hasGroups !== true ? team : { ...team, moves: ahead }
}

/** Where the last move of a request puts it, if the reading of its team may not have one. */
export function movedTo(team: Team, request: TeamRequest): MovedTo | undefined {
  const keys = keysOf(team, request)
  const names = [holdKey(keys[0]), ...(request.options.length === 0 ? [] : keys.map(wordsKey))]
  return team.moves?.findLast(({ key }) => names.includes(key))?.into
}
