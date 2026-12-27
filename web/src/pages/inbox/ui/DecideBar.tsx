import { useRef } from 'react'
import { useI18n } from '@/i18n'
import { useReserveBottom } from '@/shared/reservedBottom'
import type { Draft } from '@/features/draft'
import type { DeskItem } from '@/entities/request'
import { actionsOf } from './DecideBox'

interface DecideBarProps {
  item: DeskItem
  draft: Draft
  onSend: (asComment: boolean) => void
  /** The explanation is not the one the owner was shown: the bar's buttons wait until they have read it. */
  isHeld?: boolean
  /** Opens the box to decide over what is being read. */
  onOpen: () => void
}

/**
 * The bar that keeps deciding in reach however far down the posts are read, drawn while the box is out of view. Before an option is picked it is one button that opens the
 * box; once what is asked for is picked, it decides with it at once, and a second button opens the box to comment.
 */
export function DecideBar({ item, draft, onSend, onOpen, isHeld = false }: DecideBarProps) {
  const { t } = useI18n()
  const text = t.desk.inbox
  const box = text.box
  const actions = actionsOf(item, draft)
  const chosen = item.request.options.find((option) => option.key === draft.choice)
  const verb = actions.primary === 'reply' ? box.reply : box.decide
  // What floats over the page (the talk window) keeps above this bar, and says so by its height.
  const bar = useRef<HTMLDivElement>(null)
  useReserveBottom(bar)
  return (
    <div className="inbox-bar" ref={bar} role="group" aria-label={text.bar.label}>
      {actions.isPrimaryReady ? (
        <>
          <button type="button" className="btn primary" disabled={isHeld} onClick={() => onSend(false)}>
            {chosen === undefined ? verb : actions.primary === 'reply' ? box.replyWith(chosen.text) : box.decideWith(chosen.text)}
          </button>
          {actions.hasComment ? (
            <button type="button" className="btn" disabled={isHeld} onClick={onOpen}>
              {text.bar.comment}
            </button>
          ) : null}
        </>
      ) : (
        <button type="button" className="btn primary" disabled={isHeld} onClick={onOpen}>
          {actions.primary === 'reply' ? box.reply : actions.hasComment ? text.bar.decideOrComment : box.decide}
        </button>
      )}
    </div>
  )
}
