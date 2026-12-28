import type { PersonState } from '@/api/teamview'
import type { StateKind } from '@/icons/registry'

/** The state an agent is drawn with, as its team's runtime gives it; none for a state it does not give (never drawn as idle). */
export function presenceOf(state: PersonState | undefined): StateKind | undefined {
  return state === 'unknown' ? undefined : state
}
