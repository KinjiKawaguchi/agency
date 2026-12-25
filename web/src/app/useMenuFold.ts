import { useCallback, useState } from 'react'

const KEY = 'agency.menu'

/** Storage can be refused; then the choice lasts as long as the page. */
function wasFolded(): boolean {
  try {
    return window.localStorage.getItem(KEY) === 'folded'
  } catch {
    return false
  }
}

/** Whether the main menu is open to its words, as it is until the person folds it to its icons. What they chose stays on every page; it is kept in this browser. */
export function useMenuFold(): readonly [boolean, (isOpen: boolean) => void] {
  const [isOpen, setOpen] = useState(() => !wasFolded())
  const choose = useCallback((next: boolean) => {
    setOpen(next)
    try {
      window.localStorage.setItem(KEY, next ? 'open' : 'folded')
    } catch {
      // It lasts as long as the page.
    }
  }, [])
  return [isOpen, choose]
}
