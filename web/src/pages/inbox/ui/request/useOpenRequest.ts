import { useCallback, useEffect, useState } from 'react'
import type { Draft } from '@/entities/draft'
import type { Place } from '@/entities/explanation'
import type { SidebarControl } from '@/shared/sidebar'
import { useDrawer } from './places/useDrawer'
import { usePageLinks } from './places/usePageLinks'
import { showWords } from './quotes'
import type { PageLinks } from '../../model/pageLinks'

interface CommentStart {
  /** What the head knows of the request's page and asks of it. */
  pageLinks: PageLinks
  /** How many times a comment was started from what it is about; each takes the focus to the box. */
  focusAsked: number
  startComment: () => void
  /** Whether the next press in the page chooses what a comment is about, asked for from the head. */
  isCommentMode: boolean
  toggleCommentMode: () => void
}

interface OpenRequest extends CommentStart {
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
  /** Brings words of the request's own text into view. */
  showWordsOf: (bodyId: string, words: string) => void
}

/** How a comment starts from what it is about: a place pressed in the page, or words chosen in the text. */
function useCommentStart(onChange: (change: Partial<Draft>) => void, { isOpen: isDrawn, set: setDrawn, isPhone }: ReturnType<typeof useDrawer>, isDeciding: boolean): CommentStart {
  // stand-in-ok(device): how many times this page was asked for the box to write, before any
  const [focusAsked, setFocusAsked] = useState(0)
  const [isModeAsked, setIsModeAsked] = useState(false)
  const startComment = useCallback(() => {
    setFocusAsked((count) => count + 1)
    setDrawn(true)
  }, [setDrawn])
  // A place pressed in the page is what the next words are about: the comments open with the box to write one, unless the menu to decide asked for it.
  const onPicked = useCallback(
    (place: Place) => {
      onChange({ place })
      if (!isDeciding || isModeAsked) startComment()
    },
    [onChange, isDeciding, isModeAsked, startComment],
  )
  const pageLinks = usePageLinks(onPicked)
  const { isPicking, pick, stopPicking } = pageLinks
  if (isModeAsked && !isPicking) setIsModeAsked(false)
  // A pick ends when what asked for it closes. The comment mode was asked for from the head, which stays.
  useEffect(() => {
    if (!isDrawn && !isDeciding && isPicking && !isModeAsked) stopPicking()
  }, [isDrawn, isDeciding, isPicking, isModeAsked, stopPicking])
  const toggleCommentMode = (): void => {
    if (isPicking) return stopPicking()
    // Where the comments cover the page, they go, so that its parts can be pressed.
    if (isPhone) setDrawn(false)
    setIsModeAsked(true)
    pick()
  }
  return { pageLinks, focusAsked, startComment, isCommentMode: isModeAsked && isPicking, toggleCommentMode }
}

/** What is open of a request (its comments, the menu to decide), and how what a comment is about and the comment lead to each other. */
export function useOpenRequest(onChange: (change: Partial<Draft>) => void): OpenRequest {
  const drawer = useDrawer()
  const { isOpen: isDrawn, set: setDrawn, sidebar, isPhone } = drawer
  const [isDeciding, setIsDeciding] = useState(false)
  const [marked, setMarked] = useState<string | undefined>(undefined)
  const start = useCommentStart(onChange, drawer, isDeciding)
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
  // Where the comments cover the request, they go, so that what they are about can be seen.
  const showPlace = (place: string): void => {
    if (isPhone) setDrawn(false)
    start.pageLinks.show(place)
  }
  const showWordsOf = (bodyId: string, words: string): void => {
    if (isPhone) setDrawn(false)
    showWords(document.getElementById(bodyId), words)
  }
  return { ...start, sidebar, isDrawn, setDrawn, isDeciding, setDeciding, marked, setMarked, openComment, showPlace, showWordsOf }
}
