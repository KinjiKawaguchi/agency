import type { OrgMember } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import type { IconName } from '@/icons/names'
import { Badge } from '@/shared/ui/badge'
import '@/i18n/areas/members'

/** How one stands in the org: a member, a member who has no address to sign in with yet, a seat no one has taken, or an external party. */
export const STANDINGS = ['joined', 'noAddress', 'notJoined', 'outside'] as const
export type Standing = (typeof STANDINGS)[number]
export type StandingFilter = Standing | 'all'

const ICONS = { joined: 'joined', noAddress: 'mail', notJoined: 'not-joined', outside: 'outside' } as const satisfies Record<Standing, IconName>

/** Only the node that hosts a member says whether a sign-in is set for them: of anyone else nothing is said, and nothing is missing. */
export const standingOf = (member: OrgMember): Standing => (member.isHosted && member.hasSignIn === false ? 'noAddress' : 'joined')

/** Whoever has no address yet has joined too. */
export const isOf = (standing: Standing, filter: StandingFilter): boolean => filter === 'all' || standing === filter || (filter === 'joined' && standing === 'noAddress')

export const StandingIcon = ({ standing }: { standing: Standing }) => (
  <span className="mb-standing" data-standing={standing}>
    <Icon name={ICONS[standing]} />
  </span>
)

export function StandingBadge({ standing }: { standing: Standing }) {
  const { t } = useI18n()
  return (
    <Badge variant="outline">
      <StandingIcon standing={standing} />
      {t.members.standings[standing]}
    </Badge>
  )
}
