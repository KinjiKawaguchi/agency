import { useEffect, useRef, useState, type PointerEvent, type ReactNode } from 'react'
import { flushSync } from 'react-dom'
import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'
import { IconButton } from '../icons/IconButton'
import { useOnDemand, whenIdle } from './lib/loading'
import { partInfo } from './partInfo'
import { useToast } from './Toasts'
import { PlainButton } from './ui/plain-button'
import './laterInfo.css'

/** Says once that the file did not come. */
function SaysFailed() {
  const { t } = useI18n()
  const toast = useToast()
  useEffect(() => toast(t.app.pageLoad.partFailed, 'error'), [toast, t])
  return null
}

interface LaterInfoProps {
  /** The name of the mark, where it stands alone. */
  label: string
  /** The words that stand beside the mark and are pressed with it. */
  said?: string
  /** The words say that something does not work. */
  isTrouble?: boolean
  /** What it opens is a list with a height and edges of its own. */
  isList?: boolean
  children: ReactNode
}

/**
 * An ⓘ that stands there from the first draw, while the file of what opens at it is asked for once the page is idle. It is the same button until somebody turns to it, also once the file is
 * here: it may stand in a line that is read out as it changes. The mouse that comes to it puts the real one in its place, which opens as the mouse rests there; a press puts it there open and
 * with the focus. Where the file does not come, the press says so, and the next one asks again.
 */
export function LaterInfo({ label, said, isTrouble = false, isList = false, children }: LaterInfoProps) {
  const { part, failures, ask } = useOnDemand(partInfo)
  // Where the file is here at the first draw, the real one is drawn at once.
  const [isReal, setReal] = useState(part !== undefined)
  const [isPressed, setPressed] = useState(false)
  const place = useRef<HTMLSpanElement>(null)
  const Info = isReal || isPressed ? part?.Info : undefined
  useEffect(() => whenIdle(ask), [ask])
  const isOwed = isPressed && Info !== undefined
  useEffect(() => {
    // The button that was pressed is gone, and the focus with it, unless it has moved on meanwhile.
    if (!isOwed || document.activeElement !== document.body) return
    const mark = place.current?.querySelector('button')
    mark?.focus()
    mark?.click()
  }, [isOwed])
  const press = (): void => {
    setPressed(true)
    ask()
  }
  // At once, before the mouse can press: a button that is replaced between the two halves of a press is not pressed.
  const reach = (event: PointerEvent<HTMLButtonElement>): void => {
    if (event.pointerType !== 'mouse') return
    const standing = event.currentTarget
    const hadFocus = document.activeElement === standing
    flushSync(() => setReal(true))
    const real = place.current?.querySelector('button')
    if (!real || real === standing) return
    if (hadFocus) real.focus()
    // The mouse is on the real one without having come to it from outside, which React would not tell it.
    place.current?.dispatchEvent(new PointerEvent('pointerout', { bubbles: true, pointerType: 'mouse', relatedTarget: real }))
  }
  const standInProps = { 'data-slot': 'info', 'aria-expanded': false, onClick: press, onPointerEnter: reach, onPointerLeave: () => setReal(false) }
  const standIn = said === undefined ? (
    <IconButton icon="info" label={label} className="later-info" {...standInProps} />
  ) : (
    <PlainButton look="bare" className={`later-info is-said${isTrouble ? ' is-trouble' : ''}`} {...standInProps}>
      <Icon name="info" />
      <span>{said}</span>
    </PlainButton>
  )
  return (
    <span ref={place} className="later-info-place">
      {Info === undefined ? standIn : <Info label={label} isTrouble={isTrouble} isList={isList} {...(said === undefined ? {} : { said })}>{children}</Info>}
      {isPressed && failures > 0 ? <SaysFailed /> : null}
    </span>
  )
}
