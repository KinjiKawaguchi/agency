import '@/i18n/areas/pagePlaces'
import { useCallback, useMemo, useState } from 'react'
import type { PageBinding, Place, PlaceBox } from '@/entities/explanation'
import { useI18n } from '@/i18n'
import { PlainButton } from '@/shared/ui/plain-button'

interface Quote {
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
    setCurrent(place === undefined ? undefined : { place, words: news.text })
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
export function QuoteButton({ quote: { place, words }, boxes, prepareQuote, onUse }: QuoteButtonProps) {
  const { t } = useI18n()
  const box = boxes?.find((one) => one.id === place.id)
  if (box === undefined || box.width <= 0 || box.height <= 0) return null
  const comment = prepareQuote(place, words)
  if (comment === undefined) return null
  return (
    <div className="page-pins">
      <PlainButton look="outline" className="page-quote" style={{ top: Math.max(0, box.top), left: Math.max(0, box.left) }} onClick={() => {
        onUse()
        comment()
      }}>
        {t.pagePlaces.quoteSelection}
      </PlainButton>
    </div>
  )
}
