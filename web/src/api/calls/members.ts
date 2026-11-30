import type { OrgMembers } from '../clientApi'
import { readMembers } from '../membersAnswers'
import { at } from '../routes'
import { checked, type Transport } from './transport'

export interface MembersCalls {
  /** The org's members with their devices, its open seats and external parties, and what waits for the root key: the owner's alone (403 for anyone else, 404 for an org that is not theirs). */
  orgMembers: (org: string) => Promise<OrgMembers>
}

export const membersCalls = ({ get }: Transport): MembersCalls => ({
  orgMembers: (org) => get<unknown>(at('GET /api/orgs/{org}/members', { org })).then(checked(readMembers)),
})
