import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { AlertMark } from '@/shared/ui/alert-mark'
import { PlainBadge } from '@/shared/ui/plain-badge'
import { SeatCircle } from './SeatCircle'
import '@/shared/ui/theme.css'
import '@/i18n/areas/orgUnits'

interface HeadBadgeProps {
  /** They sit elsewhere and head this unit too. */
  isAlso: boolean
  /** The name of the unit they sit in, where the org put them in one. */
  sitsIn?: string | undefined
}

/** The one who answers for a unit, or that they do so beside their own place. */
export function HeadBadge({ isAlso, sitsIn }: HeadBadgeProps) {
  const { t } = useI18n()
  const text = t.orgUnits.badges
  return (
    <PlainBadge variant="secondary" className="unit-badge" title={isAlso && sitsIn !== undefined ? text.alsoOf(sitsIn) : undefined}>
      <Icon name="head" />
      {isAlso ? text.also : text.head}
    </PlainBadge>
  )
}

/** A place that no one has taken yet. */
export function SeatBadge() {
  const { t } = useI18n()
  return (
    <PlainBadge variant="outline" className="unit-badge">
      <SeatCircle size={12} />
      {t.orgUnits.notJoined}
    </PlainBadge>
  )
}

/** A rule of one of the unit's plugins is not kept, where the tab that says which stands. */
export function BrokenMark() {
  const { t } = useI18n()
  const { title, label } = t.orgUnits.brokenRule
  return (
    <span className="unit-broken" role="img" title={title} aria-label={label}>
      <AlertMark />
    </span>
  )
}
