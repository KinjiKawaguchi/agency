/** The place a thing is from, as a card says it: the org too only for someone who belongs to more than one. */
export const placeLabel = (orgLabel: string, teamLabel: string, isManyOrgs: boolean): string => (isManyOrgs ? `${orgLabel} / ${teamLabel}` : teamLabel)
