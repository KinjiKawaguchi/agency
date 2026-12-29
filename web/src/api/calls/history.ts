import type { OrgHistory } from '../../../../bindings/OrgHistory'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export type { ChangeKind } from '../../../../bindings/ChangeKind'
export type { ChangeOutcome } from '../../../../bindings/ChangeOutcome'
export type { ChangeSubject } from '../../../../bindings/ChangeSubject'
export type { HistoryChange } from '../../../../bindings/HistoryChange'
export type { HistoryEntry } from '../../../../bindings/HistoryEntry'
export type { HistorySigner } from '../../../../bindings/HistorySigner'
export type { OrgHistory } from '../../../../bindings/OrgHistory'
export type { SignatureCheck } from '../../../../bindings/SignatureCheck'
export type { SignerKey } from '../../../../bindings/SignerKey'

export interface HistoryCalls {
  /** The org's change history, oldest first, as the node works it out: at most `limit` entries after the version `after` (none: from the first), and `more` when the node left later ones out. The owner's alone (403 for anyone else, 404 for an org that is not theirs). */
  orgHistory: (org: string, page: { after?: number; limit?: number }) => Promise<OrgHistory>
}

// The readers of a screen that loads on demand are fetched with it, not with the script every page loads: nothing reads an answer before the screen is asked for.
export const historyCalls = ({ get }: Transport): HistoryCalls => ({
  orgHistory: async (org, { after, limit }) => {
    const raw = await get<unknown>(at('GET /api/orgs/{org}/history', { org }, { after, limit }))
    return checked((await import('../historyAnswers')).readHistory)(raw)
  },
})
