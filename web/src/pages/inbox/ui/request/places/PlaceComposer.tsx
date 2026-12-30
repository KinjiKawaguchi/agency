import '@/i18n/areas/pagePlaces'
import type { CSSProperties, ComponentProps } from 'react'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import type { PlaceBox } from '@/entities/explanation'
import { CommentComposer } from '../../decide/CommentComposer'
import './placeComposer.css'

interface PlaceComposerProps extends Omit<ComponentProps<typeof CommentComposer>, 'focusAsked'> {
  box: PlaceBox | undefined
  onClose: () => void
}

/** A comment beside a section of the request's page. The app owns the box where it is written. */
export function PlaceComposer({ box, onClose, ...props }: PlaceComposerProps) {
  const { t } = useI18n()
  const position = box === undefined ? undefined : {
    '--section-inline': `${props.quotePrefix === undefined ? box.left + box.width - 24 : box.left + 8}px`,
    '--section-top': `${box.top + 32}px`,
  } as CSSProperties

  return (
    <div className="place-composer-layer">
      {box === undefined ? null : <span aria-hidden className="place-composer-outline" style={{ left: box.left, top: box.top, width: box.width, height: box.height }} />}
      <section
        id={props.id}
        className="place-composer"
        aria-label={props.draft.place === undefined ? t.pagePlaces.commentLabel : t.pagePlaces.commentAbout(props.draft.place.heading)}
        style={position}
        onKeyDown={(event) => {
          if (event.key !== 'Escape' || event.nativeEvent.isComposing) return
          event.preventDefault()
          event.stopPropagation()
          onClose()
        }}
      >
        <IconButton icon="close" className="place-composer-close" label={t.pagePlaces.close} onClick={onClose} />
        <CommentComposer {...props} id={`${props.id}-words`} focusAsked={1} />
      </section>
    </div>
  )
}
