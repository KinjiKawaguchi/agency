import { useContext, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { InPane, type Place } from './pane'

/** Draws a part of one organization's tree where the pane has it: over or under all the trees where several stand in one pane, and right here where the pane is its own. */
export function AtPlace({ place, children }: { place: Place; children: ReactNode }) {
  const shared = useContext(InPane)
  if (shared === undefined) return children
  const element = shared.places[place]
  return element === undefined ? null : createPortal(children, element)
}
