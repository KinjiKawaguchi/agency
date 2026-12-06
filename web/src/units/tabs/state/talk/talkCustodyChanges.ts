import type { Custody } from '../../../../api/clientApi'
import type { PendingRootAnswer } from '../../../../../../bindings/PendingRootAnswer'
import type { TalkCustodyChanged } from '../../../../../../bindings/TalkCustodyChanged'
import { checked } from '../../../../api/calls/transport'
import type { Transport } from '../../../../api/calls/transport'
import { MalformedAnswer } from '../../../../api/malformedAnswer'
import { at } from '../../../../api/routes'

export type TalkCustodyAnswer = { kind: 'held'; data: PendingRootAnswer } | { kind: 'changed'; data: TalkCustodyChanged }

/** The two lists a team may take: the hardware only, or browsers too. */
export const HARDWARE_ONLY: readonly Custody[] = ['hardware']
export const BROWSERS_TOO: readonly Custody[] = ['hardware', 'browser']

/** A held change and a signed version are distinct; neither stands in for the team's setting, which the chart gives. */
export function readTalkCustodyChange(raw: unknown, org: string, team: string): TalkCustodyAnswer {
  if (typeof raw !== 'object' || raw === null || Array.isArray(raw)) throw new MalformedAnswer('talk custody change object')
  const value = raw as Record<string, unknown>
  if ('pending' in value) {
    if (typeof value.pending !== 'string' || value.pending === '' || typeof value.message !== 'string' || value.message === '' || 'version' in value) throw new MalformedAnswer('held talk custody change')
    return { kind: 'held', data: { pending: value.pending, message: value.message } }
  }
  if (value.org !== org || value.team !== team || typeof value.version !== 'number' || !Number.isSafeInteger(value.version) || value.version < 0) throw new MalformedAnswer('signed talk custody change')
  return { kind: 'changed', data: { org, team, version: value.version } }
}

export const talkCustodyCalls = ({ post }: Transport) => ({
  set: async (org: string, team: string, custody: readonly Custody[]) =>
    checked((raw: unknown) => readTalkCustodyChange(raw, org, team))(await post(at('POST /api/orgs/{org}/teams/{team}/talk-custody', { org, team }), { custody })),
})

/** Whether browsers may write, as a list says it. */
export const letsBrowsers = (custody: readonly Custody[] | undefined): boolean => custody?.includes('browser') === true
