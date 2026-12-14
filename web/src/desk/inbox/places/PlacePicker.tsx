import '../../../i18n/areas/pagePlaces'
import { useI18n } from '../../../i18n'
import { printable } from '../../../shared/printable'
import type { Place } from './places'
import type { PageLinks } from './usePageLinks'

interface PlacePickerProps {
  links: PageLinks
  place: Place | undefined
  onChange: (place: Place | undefined) => void
  id: string
}

/** Which place of the page the words are about: chosen from the page's places here (always), or pressed in the page while it runs its scripts. */
export function PlacePicker({ links, place, onChange, id }: PlacePickerProps) {
  const { t } = useI18n()
  const text = t.pagePlaces
  // stand-in-ok(device): the places this device's relay listed of the page; none listed yet adds none to the list
  const places = links.places ?? []
  // A place kept in the draft that the page no longer has stays chosen until it is changed: what is sent is what is shown.
  const shown = place === undefined || places.some((one) => one.id === place.id) ? places : [...places, place]
  if (shown.length === 0) return null
  return (
    <div className="inbox-place-picker">
      <label htmlFor={id}>{text.placeLabel}</label>
      <div className="inbox-place-row">
        {/* stand-in-ok(routing): the empty value is the option of the whole request, never a value that is shown */}
        <select id={id} value={place?.id ?? ''} onChange={(event) => onChange(shown.find((one) => one.id === event.target.value))}>
          <option value="">{text.wholeRequest}</option>
          {shown.map((one) => (
            <option key={one.id} value={one.id}>
              {printable(one.heading)}
            </option>
          ))}
        </select>
        {!links.canPickInPage ? null : links.isPicking ? (
          <button type="button" className="btn" onClick={links.stopPicking}>
            {text.stopPicking}
          </button>
        ) : (
          <button type="button" className="btn" onClick={links.pick}>
            {text.pick}
          </button>
        )}
      </div>
      {links.isPicking ? (
        <p className="hint" role="status">
          {text.picking}
        </p>
      ) : null}
    </div>
  )
}
