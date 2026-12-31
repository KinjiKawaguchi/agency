import { useEffect, type ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { onDemand } from '@/shared/lib/loading'
import { useToast } from '@/shared/Toasts'
import { HoverCard } from '@/shared/ui/hover-card'
import type { Named } from '../model/named'

/** The card and all it takes to open one come with the first name that is pointed at: a list of names brings none of it. */
const card = onDemand(() => import('./card/OpenCard').then((module) => module.OpenCard))

/** Says once that the card could not be loaded. The next press asks for it again. */
function NotLoaded() {
  const { t } = useI18n()
  const toast = useToast()
  useEffect(() => toast(t.app.pageLoad.partFailed, 'error'), [toast, t])
  return null
}

interface WhoCardProps {
  who: Named
  /** The name is not itself a part of something to press, so pressing it opens the card too: the way on a phone and with a keyboard. */
  isPressed?: boolean
  side?: 'right' | 'bottom'
  className?: string
  children: ReactNode
}

/** The name of an agent or a person, wherever one stands: resting on it opens their card. Nothing is read before that. */
export function WhoCard({ who, isPressed = false, side = 'right', className, children }: WhoCardProps) {
  return (
    <HoverCard
      // Another one in the same place is another card: an open one closes.
      key={JSON.stringify([who.org, who.team, who.member, who.participant, who.talkWith])}
      card={card}
      content={(OpenCard, stand) => <OpenCard who={who} side={side} stand={stand} />}
      failed={<NotLoaded />}
      isPressed={isPressed}
      {...(className === undefined ? {} : { className })}
    >
      {children}
    </HoverCard>
  )
}
