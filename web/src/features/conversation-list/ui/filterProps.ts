import type { ShownAgent } from '@/api/conversationAnswers'
import type { Choice, PlaceOf } from '../model/place'

/** What the filter's tree is made of, and what it says is chosen. */
export interface FilterProps {
  isLoading: boolean
  agents: readonly ShownAgent[]
  orgs: readonly { id: string; label: string }[]
  placeOf: PlaceOf
  chosen: readonly Choice[]
  onChange: (chosen: readonly Choice[]) => void
}
