import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type { PageCommand, PagePhase } from '../ui/page/usePageSession'
import type { PageNews, Place, PlaceBox } from './places'

// What the open request's header knows of its page and asks of it. The page's frame tells it (through `binding`) the places the relay listed, the option the page recommends, a place the owner
// picked in the page, and whether the page runs its scripts; the header asks the frame to start or stop a pick and to show a place. Nothing here goes into the page but those commands.

/** What the page's frame is given to tell the header and to take its commands. */
export interface PageBinding {
  onNews: (news: PageNews) => void
  onPhase: (phase: PagePhase) => void
  control: { current: ((command: PageCommand) => void) | null }
}

export interface PageLinks {
  /** The places of the page, as the relay listed them; none until it has. */
  places: readonly Place[] | undefined
  /** Where the listed places are drawn in the page's frame, as the relay last said; none until it has, and none while the page does not run its scripts. */
  boxes: readonly PlaceBox[] | undefined
  /** The key the page said it recommends, as it said it: who shows it checks it against the request's options. */
  recommended: string | undefined
  /** Whether a place can be picked in the page itself: only while it runs its scripts, which is when the guard that takes the press is there. */
  canPickInPage: boolean
  isPicking: boolean
  pick: () => void
  stopPicking: () => void
  show: (place: string) => void
  binding: PageBinding
}

/** The links between the open request's header and its page. `onPicked` is told a place the owner pressed in the page, once the relay names it as one of the page's places. */
export function usePageLinks(onPicked: (place: Place) => void): PageLinks {
  const [places, setPlaces] = useState<readonly Place[] | undefined>(undefined)
  const [recommended, setRecommended] = useState<string | undefined>(undefined)
  const [boxes, setBoxes] = useState<readonly PlaceBox[] | undefined>(undefined)
  const [canPickInPage, setCanPickInPage] = useState(false)
  const [isPicking, setIsPicking] = useState(false)
  const control = useRef<((command: PageCommand) => void) | null>(null)
  const known = useRef<readonly Place[] | undefined>(undefined)
  const picked = useRef(onPicked)
  useEffect(() => {
    picked.current = onPicked
  }, [onPicked])
  const onNews = useCallback((news: PageNews) => {
    if (news.kind === 'places') {
      known.current = news.places
      return setPlaces(news.places)
    }
    if (news.kind === 'recommends') return setRecommended(news.option)
    // Only the boxes of places the relay listed are kept: a pin is drawn on a place of the list or nowhere.
    if (news.kind === 'boxes') return setBoxes(news.boxes.filter((box) => known.current?.some((place) => place.id === box.id) === true))
    setIsPicking(false)
    if (news.kind !== 'picked') return
    const place = known.current?.find((one) => one.id === news.id)
    if (place !== undefined) picked.current(place)
  }, [])
  const onPhase = useCallback((phase: PagePhase) => {
    const isRunning = phase.name === 'running' && phase.scripts
    setCanPickInPage(isRunning)
    if (isRunning) return
    setIsPicking(false)
    setBoxes(undefined)
  }, [])
  const pick = useCallback(() => {
    if (control.current === null) return
    control.current({ kind: 'pick' })
    setIsPicking(true)
  }, [])
  const stopPicking = useCallback(() => {
    control.current?.({ kind: 'pick-end' })
    setIsPicking(false)
  }, [])
  // Escape ends a pick in the app too: the owner who pressed the app's button has the app's focus, not the page's.
  useEffect(() => {
    if (!isPicking) return
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === 'Escape') stopPicking()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [isPicking, stopPicking])
  const show = useCallback((place: string) => control.current?.({ kind: 'show', place }), [])
  const binding = useMemo(() => ({ onNews, onPhase, control }), [onNews, onPhase])
  return { places, boxes, recommended, canPickInPage, isPicking, pick, stopPicking, show, binding }
}
