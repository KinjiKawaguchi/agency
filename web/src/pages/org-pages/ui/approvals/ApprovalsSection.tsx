import type { WaitingClaim } from '@/api/calls/seatClaims'
import { useApi } from '@/api/context'
import { meQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { completeOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { OrgFilter } from '@/shared/OrgFilter'
import { byOrg, useClaimCards } from './claimCards'
import { ClaimCards } from './ClaimCards'
import { answerKey } from './claimRules'
import { useClaimAnswers } from './useClaimAnswers'
import { useShownOrgs } from './useShownOrgs'
import './approvals.css'
import '@/i18n/areas/members'
import '@/shared/ui/theme.css'

interface SectionProps {
  claims: readonly WaitingClaim[]
  /** The org the address names: shown alone, where somebody waits there when the page opens, until an org is chosen in the filter. */
  org: string | undefined
}

/**
 * The people who wait for the owner, under the org each is to join; its name is said where the owner has more than one. Only the orgs where somebody waits can be chosen. The choice is the
 * one of the members, which this page is a part of: made on either of the two, it holds on both.
 */
export function ApprovalsSection({ claims, org: named }: SectionProps) {
  const { t } = useI18n()
  const me = completeOf(useRead(meQuery(useApi())))
  const orgs = (me?.orgs ?? [] /* stand-in-ok(routing): the order of the orgs; without it the claims stand as the node lists them */).map((one) => one.id)
  const cards = useClaimCards(claims.toSorted((one, other) => orgs.indexOf(one.org) - orgs.indexOf(other.org)))
  const answers = useClaimAnswers()
  const scope = useShownOrgs(me, [...new Set(cards.map(({ claim }) => claim.org))], named)
  const nameOf = (org: string) => (orgs.length > 1 ? scope.labelOf(org) : undefined)
  return (
    <div className="org-list">
      <OrgFilter orgs={scope.options} chosen={scope.pressed} label={t.members.org} onChoose={scope.choose} />
      {byOrg(cards.filter(({ claim }) => scope.isShown(claim.org))).map((part) => (
        <section key={part.cards[0] && answerKey(part.cards[0].claim)} aria-label={nameOf(part.org)}>
          {nameOf(part.org) === undefined ? null : (
            <h3 className="approvals-org">
              <Icon name="org" />
              {nameOf(part.org)}
            </h3>
          )}
          <ClaimCards org={part.org} orgLabel={scope.labelOf(part.org)} cards={part.cards} answers={answers} />
        </section>
      ))}
    </div>
  )
}
