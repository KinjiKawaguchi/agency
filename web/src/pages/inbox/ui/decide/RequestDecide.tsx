import { useEffect, useEffectEvent, useRef } from 'react'
import type { SigningState } from '@/entities/device-key'
import { useI18n } from '@/i18n'
import type { Draft } from '@/entities/draft'
import type { DeskItem } from '@/entities/request'
import { OnDemandPart } from '@/shared/lib/loading'
import { CannotSignMeanwhile } from './CannotSignLine'
import { DecideMenu } from './DecideMenu'
import { draftPlaceOf, type SendRequest } from './actions'
import { confirmSend, decideBox } from './parts'
import { isRepliedTo } from '../../model/kinds'
import type { PageLinks } from '../../model/pageLinks'

/** A load that fails ahead of time is not told: the part's own place asks again, and says it. */
const warm = ({ load }: Pick<typeof decideBox, 'load'>): void => void load().catch(() => undefined)
const warmBox = (): void => warm(decideBox)

interface RequestDecideProps {
  /** The id of the menu, by which it is seen whether the box is in view. */
  id: string
  item: DeskItem
  draft: Draft
  signing: SigningState
  /** The explanation is not the one the owner was shown: nothing sends until they have read it. */
  isHeld: boolean
  isOpen: boolean
  onOpenChange: (isOpen: boolean) => void
  /** The request's page, when it has one: the words may be about a place of it, and it may recommend an option. */
  links: PageLinks | undefined
  onChange: (change: Partial<Draft>) => void
  onSend: SendRequest
}

/** To decide the open request, from its head: the button and its menu, which holds the box to decide. It closes as it sends, and when the explanation is replaced under it. */
export function RequestDecide({ id, item, draft, signing, isHeld, isOpen, onOpenChange, links, onChange, onSend }: RequestDecideProps) {
  const { t } = useI18n()
  const closeHeldMenu = useEffectEvent(() => onOpenChange(false))
  useEffect(() => {
    if (isHeld) closeHeldMenu()
  }, [isHeld])
  // What is decided here is asked back before it is signed: that question's files come while the box is read.
  useEffect(() => {
    if (isOpen) warm(confirmSend)
  }, [isOpen])
  // An option picked with its number is seen: the menu opens on it.
  const picked = useRef(draft.choice)
  useEffect(() => {
    if (draft.choice !== picked.current && draft.choice !== null) onOpenChange(true)
    picked.current = draft.choice
  }, [draft.choice, onOpenChange])
  return (
    <DecideMenu id={id} label={isRepliedTo(item.request.kind) ? t.desk.inbox.box.reply : t.desk.inbox.box.decide} isOpen={isOpen} hasDraft={draftPlaceOf(item, draft) === 'menu'} onOpenChange={onOpenChange} isEscapeTaken={links?.isPicking === true} onApproach={warmBox}>
      <OnDemandPart
        source={decideBox}
        shape={<p className="muted" role="status">{t.app.loading}</p>}
        around={(standing) => (
          <>
            {standing}
            <CannotSignMeanwhile item={item} draft={draft} signing={signing} place="menu" />
          </>
        )}
      >
        {(DecideBox) => (
          <DecideBox
            item={item}
            draft={draft}
            signing={signing}
            isHeld={isHeld}
            links={links}
            onChange={onChange}
            onSend={(asComment, shownText) => {
              onOpenChange(false)
              if (shownText === undefined) onSend(asComment)
              else onSend(asComment, shownText)
            }}
          />
        )}
      </OnDemandPart>
    </DecideMenu>
  )
}
