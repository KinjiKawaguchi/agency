import { useCallback, useLayoutEffect, useState } from 'react'
import { acknowledged, confirmationShown, isHeld, watchSeeing, type ExplanationWatch } from './watch'

export interface ExplanationWatching {
  /** The explanation is not the one the owner was shown: what sends waits until they have read it. */
  isHeld: boolean
  /** The owner has read a changed explanation: the next send is confirmed whatever the setting says. */
  isConfirmationForced: boolean
  /** "I have read it". */
  read: () => void
  /** The confirmation was asked for. */
  confirmationAsked: () => void
}

/** What the owner was shown of each request, for every way to answer it: a page that has two of them gives both the same. */
export type Watches = ReturnType<typeof useWatches>
export const useWatches = () => useState<ReadonlyMap<string, ExplanationWatch>>(() => new Map())

/**
 * What the owner has been shown of the open request. `id` names what is watched (the request, and whether its explanation is drawn at all): when it changes, the watch
 * starts from what is shown the first time. `key` is what is shown now.
 */
export function useExplanationWatch([state, setState]: Watches, id: string, key: string): ExplanationWatching {
  const watch = state.get(id) ?? watchSeeing(key)
  useLayoutEffect(() => setState((now) => (now.has(id) ? now : new Map([...now, [id, watchSeeing(key)]]))), [id])
  const update = useCallback((change: (now: ExplanationWatch) => ExplanationWatch) => setState((now) => {
    const previous = now.get(id)
    return previous === undefined ? now : new Map([...now, [id, change(previous)]])
  }), [id])
  return {
    isHeld: isHeld(watch, key),
    isConfirmationForced: watch.isConfirmationForced,
    read: () => update((now) => acknowledged(now, key)),
    confirmationAsked: () => update(confirmationShown),
  }
}
