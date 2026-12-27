import { useCallback, useState } from 'react'
import { useMediaQuery } from '../shared/useMediaQuery'

const KEY = 'agency.menu'
/** The widths at which the open menu would leave too little room for what stands beside it. Below them the menu is a bar, which is never folded. */
export const NARROW = '(min-width: 720px) and (max-width: 999px)'

type Choice = 'open' | 'folded'

/** Storage can be refused; then the choice lasts as long as the page. */
function keptChoice(): Choice | undefined {
  try {
    const kept = window.localStorage.getItem(KEY)
    return kept === 'open' || kept === 'folded' ? kept : undefined
  } catch {
    return undefined
  }
}

/** Whether the main menu is open to its words. Until the person chooses, it is open where the window has the room for it. What they chose stays on every page and at every width; it is kept in this browser. */
export function useMenuFold(): readonly [boolean, (isOpen: boolean) => void] {
  const [chosen, setChosen] = useState(keptChoice)
  const isNarrow = useMediaQuery(NARROW)
  const choose = useCallback((isOpen: boolean) => {
    const next: Choice = isOpen ? 'open' : 'folded'
    setChosen(next)
    try {
      window.localStorage.setItem(KEY, next)
    } catch {
      // It lasts as long as the page.
    }
  }, [])
  return [chosen === undefined ? !isNarrow : chosen === 'open', choose]
}
