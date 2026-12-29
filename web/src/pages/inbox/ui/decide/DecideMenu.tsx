import { useCallback, useEffect, useRef, type ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { DraftMark } from './DraftMark'
import './decideMenu.css'

interface DecideMenuProps {
  id: string
  /** Whether the request asks a question: the button is Reply, not Decide. */
  isQuestion: boolean
  isOpen: boolean
  /** Whether something picked or written in the box waits to be sent: the button says it while the menu is closed. */
  hasDraft: boolean
  onOpenChange: (isOpen: boolean) => void
  /** Whether Escape is another's: while a place is picked in the page, Escape ends the pick and leaves the menu open. */
  isEscapeTaken: boolean
  /** The pointer or the focus came to the button: what the menu holds can be loaded before it is pressed. */
  onApproach: () => void
  /** What the menu holds: the box to decide. */
  children: ReactNode
}

/** Puts the focus in the menu as it is drawn, so that the keys and a screen reader go on from there. */
const takeFocus = (menu: HTMLElement | null): void => menu?.focus({ preventScroll: true })

/**
 * Decide in the head of the open request: a button with the check, and the menu it opens under it (at the foot of a phone's screen). The menu is the app's own; it holds the box to decide as it is
 * everywhere, so what is signed and how is the box's. A press outside the menu or Escape closes it (but an Escape that ends a pick in the page).
 */
export function DecideMenu({ id, isQuestion, isOpen, hasDraft, onOpenChange, isEscapeTaken, onApproach, children }: DecideMenuProps) {
  const { t } = useI18n()
  const words = t.desk.inbox.box
  const label = isQuestion ? words.reply : words.decide
  const wrap = useRef<HTMLDivElement>(null)
  const waitsId = hasDraft && !isOpen ? `${id}-draft` : undefined
  const giveFocusBack = useCallback(() => wrap.current?.querySelector('button')?.focus(), [])
  useEffect(() => {
    if (!isOpen) return
    const onPress = (event: PointerEvent): void => {
      if (event.target instanceof Node && wrap.current?.contains(event.target) !== true) onOpenChange(false)
    }
    const onKey = (event: KeyboardEvent): void => {
      // An Escape that was used already (it ended a pick) is not the menu's, though the pick is over by the time the key comes here.
      if (event.key !== 'Escape' || isEscapeTaken || event.defaultPrevented) return
      onOpenChange(false)
      giveFocusBack()
    }
    document.addEventListener('pointerdown', onPress)
    document.addEventListener('keydown', onKey)
    return () => {
      document.removeEventListener('pointerdown', onPress)
      document.removeEventListener('keydown', onKey)
    }
  }, [isOpen, onOpenChange, isEscapeTaken, giveFocusBack])
  return (
    <div className="inbox-decide" ref={wrap}>
      <IconButton icon="check" className="request-icon is-main" label={label} aria-haspopup="dialog" aria-expanded={isOpen} aria-controls={id} aria-describedby={waitsId} onPointerEnter={onApproach} onFocus={onApproach} onClick={() => onOpenChange(!isOpen)} />
      {waitsId === undefined ? null : <DraftMark id={waitsId} />}
      {isOpen ? (
        <section id={id} className="inbox-decide-menu" role="dialog" aria-label={label} tabIndex={-1} ref={takeFocus}>
          {children}
        </section>
      ) : null}
    </div>
  )
}
