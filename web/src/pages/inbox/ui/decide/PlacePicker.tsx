import '@/i18n/areas/pagePlaces'
import { useI18n } from '@/i18n'
import { printable } from '@/shared/printable'
import { PlainButton } from '@/shared/ui/plain-button'
import { NativeSelect, NativeSelectOption } from '@/shared/ui/native-select'
import type { Place } from '@/entities/explanation'
import type { PageLinks } from '../../model/pageLinks'
import './placePicker.css'

/** Read back the section of a draft in a composer that has no section picker. */
export function DraftPlace({ place }: { place: Place }) {
  const { t } = useI18n()
  return <p className="hint">{t.pagePlaces.placeLabel} <b>{printable(place.heading)}</b></p>
}

interface PlacePickerProps {
  links: PageLinks
  place: Place | undefined
  onChange: (place: Place | undefined) => void
  id: string
  /** In the comments drawer, the page's own mode is the visible control when it can take a press. */
  isDrawer?: boolean
}

/** Which place of the page the words are about: chosen from the page's places here (always), or pressed in the page while it runs its scripts. */
export function PlacePicker({ links, place, onChange, id, isDrawer = false }: PlacePickerProps) {
  const { t } = useI18n()
  const text = t.pagePlaces
  // stand-in-ok(device): the places this device's relay listed of the page; none listed yet adds none to the list
  const places = links.places ?? []
  // A place kept in the draft that the page no longer has stays chosen until it is changed: what is sent is what is shown.
  const shown = place === undefined || places.some((one) => one.id === place.id) ? places : [...places, place]
  if (shown.length === 0) return null
  return (
    <div className={isDrawer && links.canPickInPage ? 'inbox-place-picker is-focus-only' : 'inbox-place-picker'}>
      <label htmlFor={id}>{text.placeLabel}</label>
      <div className="inbox-place-row">
        {/* stand-in-ok(routing): the empty value is the option of the whole request, never a value that is shown */}
        <NativeSelect id={id} value={place?.id ?? ''} onChange={(event) => onChange(shown.find((one) => one.id === event.target.value))}>
          <NativeSelectOption value="">{text.wholeRequest}</NativeSelectOption>
          {shown.map((one) => (
            <NativeSelectOption key={one.id} value={one.id}>
              {printable(one.heading)}
            </NativeSelectOption>
          ))}
        </NativeSelect>
        {isDrawer || !links.canPickInPage ? null : links.isPicking ? (
          <PlainButton look="outline" onClick={links.stopPicking}>
            {text.stopPicking}
          </PlainButton>
        ) : (
          <PlainButton look="outline" onClick={links.pick}>
            {text.pick}
          </PlainButton>
        )}
      </div>
      {!isDrawer && links.isPicking ? (
        <p className="hint" role="status">
          {text.picking}
        </p>
      ) : null}
    </div>
  )
}
