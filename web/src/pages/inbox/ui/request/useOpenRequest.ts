import { useCallback, useEffect, useState } from 'react'
import type { Draft } from '@/entities/draft'
import type { Place } from '@/entities/explanation'
import type { SidebarControl } from '@/shared/sidebar'
import { embeddedQuoteOf } from '../../model/placedComment'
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
  /** The section with an open composer, when it was picked from the header. */
  commentPlace: string | undefined
  quotePrefix: string | undefined
  isQuoteOnly: boolean
  startQuoteAt: (id: string, quotePrefix: string) => void
  closeCommentAt: () => void
  /** Whether the head asked for comments on parts of the page. It lasts from one comment to the next, until it is ended. */
  isCommentMode: boolean
  /** Ends the comment mode, and closes the box beside a section. */
  leaveCommentMode: () => void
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
  markedPlace: string | undefined
  setMarked: (comment: string | undefined) => void
  /** Opens the thread at the first comment of the section whose pin was pressed. */
  openComment: (comment: string, place: string) => void
  showPlace: (place: string) => void
  /** Brings words of the request's own text into view. */
  showWordsOf: (bodyId: string, words: string) => void
}

/** How a comment starts from what it is about: a place pressed in the page, or words chosen in the text. */
function useCommentStart(onChange: (change: Partial<Draft>) => void, draft: Draft, { isOpen: isDrawn, set: setDrawn, isPhone }: ReturnType<typeof useDrawer>, isDeciding: boolean): CommentStart {
  // stand-in-ok(device): how many times this page was asked for the box to write, before any
  const [focusAsked, setFocusAsked] = useState(0)
  const [comment, setComment] = useState<{ id: string; quotePrefix?: string }>()
  const [isModeAsked, setIsModeAsked] = useState(false)
  const commentPlace = comment?.id
  const draftPlace = draft.place?.id
  const quote = embeddedQuoteOf(draft.text, comment?.quotePrefix)
  const isQuoteOnly = draftPlace === commentPlace && quote?.note.trim() === ''
  const endCommentMode = useCallback(() => {
    setComment(undefined)
    setIsModeAsked(false)
  }, [])
  const startComment = useCallback(() => {
    endCommentMode()
    setFocusAsked((count) => count + 1)
    setDrawn(true)
  }, [endCommentMode, setDrawn])
  // The header opens a box beside the section. A pick made by a box that is already open chooses just what its words are about.
  const onPicked = useCallback(
    (place: Place) => {
      onChange({ place })
      if (isModeAsked) {
        setComment({ id: place.id })
        return
      }
      if (!isDeciding) startComment()
    },
    [onChange, isDeciding, isModeAsked, startComment],
  )
  const pageLinks = usePageLinks(onPicked, endCommentMode)
  const { isPicking, canPickInPage, pick, stopPicking } = pageLinks
  const closeCommentAt = useCallback(() => {
    if (isQuoteOnly) onChange({ text: '' })
    setComment(undefined)
  }, [isQuoteOnly, onChange])
  const leaveCommentMode = useCallback(() => {
    closeCommentAt()
    if (isModeAsked) stopPicking()
  }, [closeCommentAt, isModeAsked, stopPicking])
  // The next section is asked for only once no box is open: the page says which one was pressed, and must not move words to another section while they are written.
  useEffect(() => {
    if (isModeAsked && canPickInPage && commentPlace === undefined) pick()
  }, [isModeAsked, canPickInPage, commentPlace, pick])
  // Sending clears the saved draft only after the comment is kept. A failed send leaves the section and its words open.
  useEffect(() => {
    if (commentPlace !== undefined && draftPlace !== commentPlace) closeCommentAt()
  }, [draftPlace, commentPlace, closeCommentAt])
  // A pick ends when what asked for it closes. The comment mode was asked for from the head, which stays.
  useEffect(() => {
    if (!isDrawn && !isDeciding && isPicking && !isModeAsked) stopPicking()
  }, [isDrawn, isDeciding, isPicking, isModeAsked, stopPicking])
  const toggleCommentMode = (): void => {
    leaveCommentMode()
    if (isModeAsked) return
    // Where the comments cover the page, they go, so that its parts can be pressed.
    if (isPhone) setDrawn(false)
    setIsModeAsked(true)
  }
  return {
    pageLinks, focusAsked, startComment, closeCommentAt, leaveCommentMode, toggleCommentMode,
    commentPlace, quotePrefix: comment?.quotePrefix, isQuoteOnly,
    startQuoteAt: (id, quotePrefix) => setComment({ id, quotePrefix }),
    isCommentMode: isModeAsked,
  }
}

/** What is open of a request (its comments, the menu to decide), and how what a comment is about and the comment lead to each other. */
export function useOpenRequest(onChange: (change: Partial<Draft>) => void, draft: Draft): OpenRequest {
  const drawer = useDrawer()
  const { isOpen: isDrawn, set: setDrawer, sidebar, isPhone } = drawer
  const [isDeciding, setIsDeciding] = useState(false)
  const [marked, setMarked] = useState<string | undefined>(undefined)
  const [markedPlace, setMarkedPlace] = useState<string>()
  const start = useCommentStart(onChange, draft, drawer, isDeciding)
  const { leaveCommentMode } = start
  const setDrawn = useCallback((isOpen: boolean) => {
    if (isOpen) leaveCommentMode()
    else setMarkedPlace(undefined)
    setDrawer(isOpen)
  }, [leaveCommentMode, setDrawer])
  // On a phone the comments and the menu both cover the page: one is open at a time.
  const setDeciding = useCallback(
    (isOpen: boolean) => {
      setIsDeciding(isOpen)
      if (isOpen) leaveCommentMode()
      if (isOpen && isPhone) setDrawn(false)
    },
    [leaveCommentMode, isPhone, setDrawn],
  )
  const openComment = useCallback(
    (comment: string, place: string) => {
      setDrawn(true)
      setMarked(comment)
      setMarkedPlace(place)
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
  return { ...start, sidebar, isDrawn, setDrawn, isDeciding, setDeciding, marked, markedPlace, setMarked, openComment, showPlace, showWordsOf }
}
