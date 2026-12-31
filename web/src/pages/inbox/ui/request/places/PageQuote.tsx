import '@/i18n/areas/pagePlaces'
import { useCallback, useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { PageBinding, Place, PlaceBox } from '@/entities/explanation'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { PlainButton } from '@/shared/ui/plain-button'
import { quotePosition, type QuotePoint } from './quotePosition'

interface Quote extends QuotePoint {
  place: Place
  words: string
}

/** Holds an offer in this page only. News from the frame never edits a draft. */
export function usePageQuote(binding: PageBinding, places: readonly Place[] | undefined, canOffer: boolean) {
  const [current, setCurrent] = useState<Quote>()
  const [wasAllowed, setWasAllowed] = useState(canOffer)
  if (wasAllowed !== canOffer) {
    setWasAllowed(canOffer)
    setCurrent(undefined)
  }
  const clear = useCallback(() => setCurrent(undefined), [])
  const onPhase: PageBinding['onPhase'] = useCallback((phase) => {
    binding.onPhase(phase)
    if (phase.name !== 'running' || !phase.scripts) clear()
  }, [binding, clear])
  const onNews: PageBinding['onNews'] = useCallback((news) => {
    if (news.kind !== 'selection') {
      if (news.kind === 'places') clear()
      binding.onNews(news)
      return
    }
    if (!canOffer) return
    const place = places?.find((one) => one.id === news.placeId)
    setCurrent(place === undefined ? undefined : { place, words: news.text, left: news.left, bottom: news.bottom })
  }, [binding, canOffer, clear, places])
  const withQuoteNews = useMemo(() => ({ control: binding.control, onNews, onPhase }), [binding.control, onNews, onPhase])
  return { current, clear, binding: withQuoteNews }
}

interface QuoteButtonProps {
  quote: Quote
  boxes: readonly PlaceBox[] | undefined
  prepareQuote: PrepareQuote
  onUse: () => void
}

export type PrepareQuote = (place: Place, words: string) => (() => void) | undefined

/** The action is rendered and handled by the app. Sending still uses the comment composer's own action. */
export function QuoteButton({ quote, boxes, prepareQuote, onUse }: QuoteButtonProps) {
  const box = boxes?.find((one) => one.id === quote.place.id)
  if (box === undefined) return null
  const comment = prepareQuote(quote.place, quote.words)
  return comment === undefined ? null : <QuoteControl point={quote} box={box} onClick={() => { onUse(); comment() }} />
}

function QuoteControl({ point: { left, bottom }, box, onClick }: { point: QuotePoint; box: PlaceBox; onClick: () => void }) {
  const { t } = useI18n()
  const layer = useRef<HTMLDivElement>(null)
  const action = useRef<HTMLDivElement>(null)
  const [position, setPosition] = useState<ReturnType<typeof quotePosition>>()
  useLayoutEffect(() => {
    const frame = layer.current
    const button = action.current
    if (frame === null || button === null) return
    const measure = () => setPosition(quotePosition({ left, bottom }, box, frame.getBoundingClientRect(), button.getBoundingClientRect()))
    measure()
    if (typeof ResizeObserver === 'undefined') return
    const observer = new ResizeObserver(measure)
    observer.observe(frame)
    observer.observe(button)
    return () => observer.disconnect()
  }, [box, left, bottom])
  return (
    <div className="page-pins" ref={layer}>
      <div className="page-quote" ref={action} style={position ?? { visibility: 'hidden' }}>
        <PlainButton look="primary" aria-label={t.pagePlaces.quoteSelection} onClick={onClick}>
          <Icon name="chat" />
          {t.pagePlaces.commentLabel}
        </PlainButton>
      </div>
    </div>
  )
}
