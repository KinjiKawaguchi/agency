import '@/i18n/areas/openRequest'
import { useEffect, useRef, useState, type RefObject } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { PlainButton } from '@/shared/ui/plain-button'
import { onOneLine } from './quotes'
import './chosenWords.css'

interface Chosen {
  words: string
  top: number
  left: number
}

/** The button's own height with its gap, which has to fit under the words, and its width. */
const HEIGHT = 48
const WIDTH = 200
/** How long the choosing has to rest: the handles of a touch screen move with no press that ends. */
const REST_MS = 150

/** The words chosen in the body now, and where the button about them stands: under them, or over them where the scrolled part ends. */
function chosenIn(body: HTMLElement): Chosen | undefined {
  const selection = window.getSelection()
  if (selection === null || selection.isCollapsed || selection.rangeCount === 0) return undefined
  const range = selection.getRangeAt(0)
  const words = onOneLine(selection.toString())
  if (words === '' || !body.contains(range.commonAncestorContainer)) return undefined
  const box = body.getBoundingClientRect()
  const at = range.getBoundingClientRect()
  const end = body.parentElement?.getBoundingClientRect().bottom ?? window.innerHeight
  return { words, top: at.bottom + HEIGHT > end ? at.top - box.top - HEIGHT + 4 : at.bottom - box.top + 6, left: Math.max(8, Math.min(at.left - box.left, body.clientWidth - WIDTH)) }
}

/** Beside words chosen in the request's text, the button that comments on them. It comes once the choosing has ended. */
export function ChosenWords({ body, onComment }: { body: RefObject<HTMLElement | null>; onComment: (words: string) => void }) {
  const { t } = useI18n()
  const [chosen, setChosen] = useState<Chosen>()
  // A tap on the button may take the choosing away before the button hears of it.
  const isPressed = useRef(false)
  useEffect(() => {
    let isDown = false
    let rest: ReturnType<typeof setTimeout> | undefined
    const read = (): void => {
      clearTimeout(rest)
      rest = setTimeout(() => {
        if (!isDown && !isPressed.current && body.current !== null) setChosen(chosenIn(body.current))
      }, REST_MS)
    }
    const onDown = (): void => {
      isDown = true
    }
    const onUp = (): void => {
      isDown = false
      isPressed.current = false
      read()
    }
    const heard = [['selectionchange', read], ['pointerdown', onDown], ['pointerup', onUp], ['pointercancel', onUp]] as const
    for (const [name, hear] of heard) document.addEventListener(name, hear)
    return () => {
      clearTimeout(rest)
      for (const [name, hear] of heard) document.removeEventListener(name, hear)
    }
  }, [body])
  if (chosen === undefined) return null
  const comment = (): void => {
    setChosen(undefined)
    window.getSelection()?.removeAllRanges()
    onComment(chosen.words)
  }
  return (
    <PlainButton
      look="outline"
      className="chosen-words"
      style={{ top: chosen.top, left: chosen.left }}
      onPointerDown={() => {
        isPressed.current = true
      }}
      // The press takes neither the focus nor the choosing.
      onMouseDown={(event) => event.preventDefault()}
      onClick={comment}
    >
      <Icon name="chat" />
      {t.openRequest.addComment(0)}
    </PlainButton>
  )
}
