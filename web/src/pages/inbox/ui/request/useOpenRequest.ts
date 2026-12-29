import { useCallback, useEffect, useState } from 'react'
import type { Draft } from '@/entities/draft'
import type { Place } from '@/entities/explanation'
import type { SidebarControl } from '@/shared/sidebar'
import { useDrawer } from './places/useDrawer'
import { usePageLinks } from './places/usePageLinks'
import type { PageLinks } from '../../model/pageLinks'

interface OpenRequest {
  /** What the head knows of the request's page and asks of it. */
  pageLinks: PageLinks
  sidebar: SidebarControl
  isDrawn: boolean
  setDrawn: (isDrawn: boolean) => void
  isDeciding: boolean
  setDeciding: (isDeciding: boolean) => void
  /** The comment whose pin was pressed or is pointed at. */
  marked: string | undefined
  setMarked: (comment: string | undefined) => void
  /** Opens the comments on the one whose pin was pressed. */
  openComment: (comment: string) => void
  showPlace: (place: string) => void
  /** A place was picked in the page: the box to write takes the focus. */
  hasPicked: boolean
}

/** What is open of a request (its comments, the menu to decide), and how the places of its page lead to it. */
export function useOpenRequest(onChange: (change: Partial<Draft>) => void): OpenRequest {
  const { isOpen: isDrawn, set: setDrawn, sidebar, isPhone } = useDrawer()
  const [isDeciding, setIsDeciding] = useState(false)
  const [marked, setMarked] = useState<string | undefined>(undefined)
  const [hasPicked, setHasPicked] = useState(false)
  // A place pressed in the page is what the next words are about: the comments open with the box to write one, unless the menu to decide asked for it.
  const onPicked = useCallback(
    (place: Place) => {
      onChange({ place })
      setHasPicked(true)
      if (!isDeciding) setDrawn(true)
    },
    [onChange, isDeciding, setDrawn],
  )
  const pageLinks = usePageLinks(onPicked)
  const { isPicking, stopPicking } = pageLinks
  // A pick ends when what asked for it closes.
  useEffect(() => {
    if (!isDrawn && !isDeciding && isPicking) stopPicking()
  }, [isDrawn, isDeciding, isPicking, stopPicking])
  // On a phone the comments and the menu both cover the page: one is open at a time.
  const setDeciding = useCallback(
    (isOpen: boolean) => {
      setIsDeciding(isOpen)
      if (isOpen && isPhone) setDrawn(false)
    },
    [isPhone, setDrawn],
  )
  const openComment = useCallback(
    (comment: string) => {
      setDrawn(true)
      setMarked(comment)
    },
    [setDrawn],
  )
  // Where the comments cover the page, they go, so that the place can be seen.
  const showPlace = (place: string): void => {
    if (isPhone) setDrawn(false)
    pageLinks.show(place)
  }
  return { pageLinks, sidebar, isDrawn, setDrawn, isDeciding, setDeciding, marked, setMarked, openComment, showPlace, hasPicked }
}
