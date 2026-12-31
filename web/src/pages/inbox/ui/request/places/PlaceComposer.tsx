import '@/i18n/areas/pagePlaces'
import '@/i18n/areas/requestText'
import type { CSSProperties, ComponentProps } from 'react'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { printable } from '@/shared/printable'
import { Info } from '@/shared/ui/info'
import type { PlaceBox } from '@/entities/explanation'
import { embeddedQuoteOf } from '../../../model/placedComment'
import { CannotSign } from '../../decide/CannotSign'
import { CommentComposer } from '../../decide/CommentComposer'
import './placeComposer.css'

interface PlaceComposerProps extends Omit<ComponentProps<typeof CommentComposer>, 'focusAsked'> {
  box: PlaceBox | undefined
  onClose: () => void
}

/** A comment beside a section of the request's page. The app owns the box where it is written. */
export function PlaceComposer({ box, onClose, ...props }: PlaceComposerProps) {
  const { t } = useI18n()
  const heading = props.draft.place === undefined ? undefined : printable(props.draft.place.heading)
  const quote = embeddedQuoteOf(props.draft.text, props.quotePrefix)
  const { signing } = props
  const position = box === undefined ? undefined : {
    '--section-inline': `${quote === undefined ? box.left + box.width - 24 : box.left + 8}px`,
    '--section-top': `${box.top + 32}px`,
  } as CSSProperties

  return (
    <div className="place-composer-layer">
      {box === undefined ? null : <span aria-hidden className="place-composer-outline" style={{ left: box.left, top: box.top, width: box.width, height: box.height }} />}
      <section
        id={props.id}
        className="place-composer"
        aria-label={heading === undefined ? t.pagePlaces.commentLabel : t.pagePlaces.commentAbout(heading)}
        style={position}
        onKeyDown={(event) => {
          if (event.defaultPrevented || event.key !== 'Escape' || event.nativeEvent.isComposing) return
          event.preventDefault()
          event.stopPropagation()
          onClose()
        }}
      >
        <header className="place-composer-head">
          <span title={heading}>{heading}</span>
          <Info label={t.pagePlaces.commentCustody}>
            {t.requestText.box.wordsCustody}
            {signing === 'not-added' || signing === 'unsupported' ? <CannotSign signing={signing} org={props.item.view.org} isInInfo /> : null}
          </Info>
          <IconButton icon="close" className="place-composer-close" label={t.pagePlaces.close} onClick={onClose} />
        </header>
        {quote === undefined ? null : <p className="place-composer-quote">{quote.prefix.trimEnd()}</p>}
        <CommentComposer {...props} id={`${props.id}-words`} focusAsked={1} isAtPlace />
      </section>
    </div>
  )
}
