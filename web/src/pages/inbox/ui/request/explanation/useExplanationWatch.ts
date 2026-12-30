import { useCallback, useState } from 'react'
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

/**
 * What the owner has been shown of the open request's explanation. `id` names what is watched (the request, and whether its explanation is drawn at all): when it changes, the watch
 * starts from what is shown the first time. `key` is the explanation as it is shown now (`explanationKey`).
 */
export function useExplanationWatch(id: string, key: string): ExplanationWatching {
  const [state, setState] = useState<ReadonlyMap<string, ExplanationWatch>>(() => new Map())
  const watch = state.get(id) ?? watchSeeing(key)
  if (!state.has(id)) setState(new Map([...state, [id, watch]]))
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
