import type { ReactNode } from 'react'
import { WhoCard, type Named } from '@/entities/participant'

/** The name of someone on the team with their card, which a press opens too where the name stands alone. A name of what is no one on the team, such as the board, is a name alone. */
export function CardOf({ who, isPressed = false, children }: { who: Named | undefined; isPressed?: boolean; children: ReactNode }) {
  if (who === undefined) return children
  return (
    <WhoCard who={who} isPressed={isPressed} side={isPressed ? 'bottom' : 'right'}>
      {children}
    </WhoCard>
  )
}
