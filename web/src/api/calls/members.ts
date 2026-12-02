import type { OrgMembers } from '../../../../bindings/OrgMembers'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export type { KeyKind } from '../../../../bindings/KeyKind'
export type { MemberDevice } from '../../../../bindings/MemberDevice'
export type { OrgMember } from '../../../../bindings/OrgMember'
export type { OrgMembers } from '../../../../bindings/OrgMembers'
export type { OrgNodeAccount } from '../../../../bindings/OrgNodeAccount'
export type { OrgParty } from '../../../../bindings/OrgParty'

export interface MembersCalls {
  /** The org's members with their devices, its open seats and external parties, and what waits for the root key: the owner's alone (403 for anyone else, 404 for an org that is not theirs). */
  orgMembers: (org: string) => Promise<OrgMembers>
}

// The readers of a screen that loads on demand are fetched with it, not with the script every page loads: nothing reads an answer before the screen is asked for.
export const membersCalls = ({ get }: Transport): MembersCalls => ({
  orgMembers: async (org) => {
    const raw = await get<unknown>(at('GET /api/orgs/{org}/members', { org }))
    return checked((await import('../membersAnswers')).readMembers)(raw)
  },
})
