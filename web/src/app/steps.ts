import { useRouter, useRouterState } from '@tanstack/react-router'

/**
 * On a phone the list and an open item are two screens, so opening an item is a step forward that the back gesture undoes; wider, the item is open beside the list and
 * opening another only replaces the entry. A page says which it is (`isStep`) when it opens an item, the entry keeps that in its history state, and closing an item that was opened
 * by a step goes back, so that the list is not stacked twice.
 */
export interface StepOptions {
  isStep: boolean
}

const MARK = 'agencyOpenedFromList'

/** What a navigation that opens an item carries: the history state that marks the entry as a step, or nothing. */
export const stateOfStep = (options: StepOptions | undefined): { state?: never } => (options?.isStep === true ? ({ state: { [MARK]: true } } as unknown as { state?: never }) : {})

export function useSteps(): { isStep: boolean; back: () => void } {
  const router = useRouter()
  const isStep = useRouterState({ select: (state) => (state.location.state as unknown as Record<string, unknown>)[MARK] === true })
  return { isStep, back: () => router.history.back() }
}
