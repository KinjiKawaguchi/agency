import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import type { PageCommand, PageNews, PagePhase, Place, PlaceBox } from '@/entities/explanation'
import type { PageLinks } from '../../../model/pageLinks'

// What the open request's header knows of its page and asks of it. The page's frame tells it (through `binding`) the places the relay listed, the option the page recommends, a place the owner
// picked in the page, and whether the page runs its scripts; the header asks the frame to start or stop a pick and to show a place. Nothing here goes into the page but those commands.

/** The links between the open request's header and its page. One requested pick can select one listed place. */
export function usePageLinks(onPicked: (place: Place) => void, onPickEnded?: () => void): PageLinks {
  const [places, setPlaces] = useState<readonly Place[] | undefined>(undefined)
  const [recommended, setRecommended] = useState<string | undefined>(undefined)
  const [boxes, setBoxes] = useState<readonly PlaceBox[] | undefined>(undefined)
  const [canPickInPage, setCanPickInPage] = useState(false)
  const [isPicking, setIsPicking] = useState(false)
  const picking = useRef(false)
  const control = useRef<((command: PageCommand) => void) | null>(null)
  const known = useRef<readonly Place[] | undefined>(undefined)
  const handlers = useRef({ onPicked, onPickEnded })
  useEffect(() => {
    handlers.current = { onPicked, onPickEnded }
  }, [onPicked, onPickEnded])
  const pick = useCallback(() => {
    if (control.current === null) return
    picking.current = true
    setIsPicking(true)
    control.current({ kind: 'pick' })
  }, [])
  const endPicking = useCallback(() => {
    picking.current = false
    setIsPicking(false)
    handlers.current.onPickEnded?.()
  }, [])
  const onNews = useCallback((news: PageNews) => {
    if (news.kind === 'places') {
      known.current = news.places
      return setPlaces(news.places)
    }
    if (news.kind === 'recommends') return setRecommended(news.option)
    // Only the boxes of places the relay listed are kept: a pin is drawn on a place of the list or nowhere.
    if (news.kind === 'boxes') return setBoxes(news.boxes.filter((box) => known.current?.some((place) => place.id === box.id) === true))
    if (news.kind === 'selection' || !picking.current) return
    if (news.kind !== 'picked') return endPicking()
    const place = known.current?.find((one) => one.id === news.id)
    if (place === undefined) return endPicking()
    picking.current = false
    setIsPicking(false)
    handlers.current.onPicked(place)
  }, [endPicking])
  const onPhase = useCallback((phase: PagePhase) => {
    const isRunning = phase.name === 'running' && phase.scripts
    setCanPickInPage(isRunning)
    if (isRunning) return
    endPicking()
    setBoxes(undefined)
    setRecommended(undefined)
  }, [endPicking])
  const stopPicking = useCallback(() => {
    control.current?.({ kind: 'pick-end' })
    endPicking()
  }, [endPicking])
  usePickEscape(isPicking, stopPicking)
  const show = useCallback((place: string) => control.current?.({ kind: 'show', place }), [])
  const binding = useMemo(() => ({ onNews, onPhase, control }), [onNews, onPhase])
  return { places, boxes, recommended, canPickInPage, isPicking, pick, stopPicking, show, binding }
}

/** Escape ends the pick when focus is in the app and leaves the viewer's full-screen setting in place. */
function usePickEscape(isPicking: boolean, stopPicking: () => void): void {
  useEffect(() => {
    if (!isPicking) return
    const onKey = (event: KeyboardEvent): void => {
      if (event.key !== 'Escape' || event.isComposing) return
      event.preventDefault()
      stopPicking()
    }
    window.addEventListener('keydown', onKey, true)
    return () => window.removeEventListener('keydown', onKey, true)
  }, [isPicking, stopPicking])
}
