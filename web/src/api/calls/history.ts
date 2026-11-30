import type { OrgHistory } from '../../../../bindings/OrgHistory'
import { readHistory } from '../historyAnswers'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export type { HistoryEntry } from '../../../../bindings/HistoryEntry'
export type { OrgHistory } from '../../../../bindings/OrgHistory'
export type { SignatureCheck } from '../../../../bindings/SignatureCheck'

export interface HistoryCalls {
  /** The org's change history, oldest first, as the node works it out: at most `limit` entries after the version `after` (none: from the first), and `more` when the node left later ones out. The owner's alone (403 for anyone else, 404 for an org that is not theirs). */
  orgHistory: (org: string, page: { after?: number; limit?: number }) => Promise<OrgHistory>
}

export const historyCalls = ({ get }: Transport): HistoryCalls => ({
  orgHistory: (org, { after, limit }) => get<unknown>(at('GET /api/orgs/{org}/history', { org }, { after, limit })).then(checked(readHistory)),
})
