import { iconId, type IconName } from './names'

/**
 * An icon of the set, 20 px, drawn from the sprite. It is a picture and never a name: it is hidden from a screen reader. A control that holds only an icon is an `IconButton`, which carries
 * the word; an icon that stands beside its own word, or beside a number, needs nothing more.
 */
export function Icon({ name }: { name: IconName }) {
  return (
    <svg className="icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false">
      <use href={`#${iconId(name)}`} />
    </svg>
  )
}
