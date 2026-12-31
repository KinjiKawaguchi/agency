import { useLayoutEffect, useRef, type RefObject } from 'react'

/** Gives the focus to a control that comes in the place of the one that was pressed, where that one took it away with it. Whatever has the focus otherwise keeps it. */
export function useFollowFocus(isFollowing: boolean): RefObject<HTMLButtonElement | null> {
  const control = useRef<HTMLButtonElement>(null)
  useLayoutEffect(() => {
    if (isFollowing && (document.activeElement === null || document.activeElement === document.body)) control.current?.focus({ preventScroll: true })
  }, [isFollowing])
  return control
}
