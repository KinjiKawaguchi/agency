import { useCallback, useEffect, useRef, useState } from 'react'
import { useToast } from '../shared/Toasts'

/**
 * Why something failed, for the place where it was tried to say. A row can leave the page at any moment, since the node's list is read again and again, and what is said in it would
 * go with it: a failure whose place is gone, before it is said or while it still stands there, is said as a notice instead. Say `undefined` when the person has left it behind.
 */
export function useFailureHere(): readonly [string | undefined, (failure: string | undefined) => void] {
  const toast = useToast()
  const [shown, setShown] = useState<string>()
  const standing = useRef<string>(undefined)
  const isHere = useRef(false)
  useEffect(() => {
    isHere.current = true
    return () => {
      isHere.current = false
      if (standing.current !== undefined) toast(standing.current, 'error')
      standing.current = undefined
    }
  }, [toast])
  const say = useCallback(
    (failure: string | undefined) => {
      if (isHere.current) {
        standing.current = failure
        setShown(failure)
      } else if (failure !== undefined) toast(failure, 'error')
    },
    [toast],
  )
  return [shown, say]
}
