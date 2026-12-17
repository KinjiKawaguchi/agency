import type { Me } from '../api/clientApi'

/** The key a recent decision is opened by, in the address as an open request's is: no request's key starts so. */
const DECIDED_PREFIX = 'decided:'

export const decidedKeyOf = (id: string): string => `${DECIDED_PREFIX}${id}`

/** The id of the decision a key opens, or none for a key of a request or of a change to sign. */
export const decidedIdOf = (key: string | undefined): string | undefined => (key?.startsWith(DECIDED_PREFIX) === true ? key.slice(DECIDED_PREFIX.length) : undefined)

/** The team a decision was made in, by its label, with its org's when the account is in more than one. */
export function teamLabelOf(me: Me, entry: { org: string; team: string }): string {
  const org = me.orgs.find((one) => one.id === entry.org)
  const team = org?.teams.find((one) => one.id === entry.team)
  const teamLabel = team?.label ?? entry.team
  return me.orgs.length > 1 ? `${org?.label ?? entry.org} / ${teamLabel}` : teamLabel
}
