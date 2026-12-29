import type { ReactNode } from 'react'
import { onDemand, OnDemandPart } from '@/shared/lib/loading'

type States = typeof import('./states')

// The states of a chat are rare, and the chat window has little room: they are asked for when one of them is first drawn.
const states = onDemand((): Promise<States> => import('./states'))

export function LaterState({ children }: { children: (part: States) => ReactNode }) {
  return (
    <OnDemandPart source={states} shape={null}>
      {children}
    </OnDemandPart>
  )
}
