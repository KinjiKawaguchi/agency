import '@/i18n/areas/openRequest'
import '@/i18n/areas/pagePlaces'
import { useI18n } from '@/i18n'
import { printable } from '@/shared/printable'
import type { Place } from '@/shared/lib/placeId'
import { PlainButton } from '@/shared/ui/plain-button'
import './aboutWhat.css'

/** The mark of a place, as on a map. */
function PlaceShape() {
  return (
    <svg className="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M12 20.500s6.500-5.700 6.500-10.700a6.500 6.500 0 0 0-13 0c0 5 6.500 10.700 6.500 10.700z" fill="currentColor" fillOpacity="0.13" />
      <circle cx="12" cy="9.800" r="2.200" />
    </svg>
  )
}

/** What a comment is about, in quotes, as the small button over it that leads there. The button is one line: where it leads, the words stand whole. */
export function AboutWhat({ words, title, onPress }: { words: string; title: string; onPress: () => void }) {
  const { t } = useI18n()
  return (
    <PlainButton look="bare" className="inbox-post-place" title={title} onClick={onPress}>
      <PlaceShape />
      <span>{t.openRequest.quoted(printable(words))}</span>
    </PlainButton>
  )
}

interface AboutPlaceProps {
  place: Place
  /** The places of the request's page, as the page's relay listed them. */
  places: readonly Place[] | undefined
  /** Shows a place in the page; none when the page cannot be asked. */
  onShow: ((place: string) => void) | undefined
}

/** The place of the page a comment is about: by its heading in the page as it is now, else by the heading the comment's line names. It leads to the place, where the page can be asked to show it. */
export function AboutPlace({ place, places, onShow }: AboutPlaceProps) {
  const { t } = useI18n()
  const current = places?.find((one) => one.id === place.id)
  const heading = current?.heading ?? place.heading
  if (current !== undefined && onShow !== undefined) return <AboutWhat words={heading} title={t.pagePlaces.show} onPress={() => onShow(place.id)} />
  // A page that was not read yet, or is not drawn, says nothing of whether it still has the place.
  const isGone = places !== undefined && current === undefined
  return (
    <span className="inbox-post-place" title={isGone ? t.pagePlaces.notInPage : undefined}>
      <PlaceShape />
      <span>{t.openRequest.quoted(printable(heading))}</span>
      {isGone ? <span className="sr-only"> {t.pagePlaces.notInPage}</span> : null}
    </span>
  )
}
