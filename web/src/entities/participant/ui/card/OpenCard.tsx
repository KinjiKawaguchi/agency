import type { HoverCardStand } from '@/shared/ui/hover-card'
import { HoverCardContent } from '@/shared/ui/hover-card-content'
import type { Named } from '../../model/named'
import { CardBody } from './CardBody'

interface OpenCardProps {
  who: Named
  side: 'right' | 'bottom'
  stand: HoverCardStand
}

/** The open card beside a name, with what is on it: one file, so that a card never opens empty. */
export const OpenCard = ({ who, side, stand }: OpenCardProps) => (
  <HoverCardContent stand={stand} label={who.name} side={side}>
    <CardBody who={who} onLeave={stand.onClose} />
  </HoverCardContent>
)
