import { useCallback, useState } from 'react'

// Whether the inbox's list is hidden beside the open request, kept in this browser as a convenience: a browser that keeps nothing (a private window, blocked storage) shows the list again.
const KEY = 'agency.inbox.listHidden'

function remembered(): boolean {
  try {
    return window.localStorage.getItem(KEY) === 'true'
  } catch {
    return false
  }
}

/** Whether the list is hidden, and the way to hide it or show it again. */
export function useListHidden(): { isHidden: boolean; setHidden: (isHidden: boolean) => void } {
  const [isHidden, setIsHidden] = useState(remembered)
  const setHidden = useCallback((next: boolean) => {
    setIsHidden(next)
    try {
      if (next) window.localStorage.setItem(KEY, 'true')
      else window.localStorage.removeItem(KEY)
    } catch {
      // Nothing to keep it in: it is forgotten with the page.
    }
  }, [])
  return { isHidden, setHidden }
}
