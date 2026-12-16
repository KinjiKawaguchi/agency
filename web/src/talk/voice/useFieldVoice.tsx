import { useCallback, useEffect, useLayoutEffect, useRef, type ReactNode, type RefObject, type SyntheticEvent } from 'react'
import { useI18n } from '../../i18n'
import { IconButton } from '../../icons/IconButton'
import { useToast } from '../../shared/Toasts'
import { spokenInto } from './spokenInto'
import { useComposerVoice } from './useComposerVoice'
import '../talk.css'
import '../../i18n/areas/talk'

export interface FieldVoice {
  /** For the field: its element, so that the cursor is put after the words that were spoken. */
  ref: RefObject<HTMLTextAreaElement | null>
  /** For the field's `onSelect`: where the cursor is, which is where the words spoken next go. */
  onSelect: (event: SyntheticEvent<HTMLTextAreaElement>) => void
  /** For the field's `onChange`: where the cursor is after what was typed. */
  onTyped: (cursor: number) => void
  /** The microphone, as talk draws it; nothing where the browser has no speech recognition. */
  mic: ReactNode
  /** What the browser still guesses at, shown apart from the field: never in the draft and never sent. */
  interim: ReactNode
  /** Stops at once and drops what is not finished: before the field's words are sent. */
  abort: () => void
}

/**
 * Talk's voice for a field the member writes into: what the browser finished hearing goes into `text` where the cursor is, as plain text, through `write`, and
 * nowhere else. Nothing here signs or sends: the member reads the words in the field and sends them as typed ones. `place` names what the field is for (a
 * conversation, a request): when it changes, listening stops and the cursor starts again at the end of the text shown.
 */
export function useFieldVoice(text: string, place: string, write: (text: string) => void): FieldVoice {
  const { t } = useI18n()
  const toast = useToast()
  const ref = useRef<HTMLTextAreaElement>(null)
  const textNow = useRef(text)
  textNow.current = text
  const cursor = useRef(text.length)
  const cursorAfterWords = useRef<number | undefined>(undefined)
  const { recognition, choices, voice, press } = useComposerVoice((spoken, language) => {
    const placed = spokenInto(textNow.current, cursor.current, spoken, language)
    textNow.current = placed.text
    cursor.current = placed.cursor
    cursorAfterWords.current = placed.cursor
    write(placed.text)
  })
  useEffect(() => {
    voice.abort()
    cursor.current = textNow.current.length
  }, [place, voice.abort])
  // Why voice did not work is told as a notice, not under the field: typing goes on as it was.
  useEffect(() => {
    if (voice.problem !== undefined) toast(t.talk.voice.problems[voice.problem], 'error')
  }, [voice.problem, toast, t])
  useLayoutEffect(() => {
    if (cursorAfterWords.current === undefined) return
    ref.current?.setSelectionRange(cursorAfterWords.current, cursorAfterWords.current)
    cursorAfterWords.current = undefined
  })
  const onSelect = useCallback((event: SyntheticEvent<HTMLTextAreaElement>) => {
    cursor.current = event.currentTarget.selectionStart
  }, [])
  const onTyped = useCallback((at: number) => {
    cursor.current = at
  }, [])
  const mic =
    recognition === undefined ? null : (
      <IconButton icon="mic" {...(choices.settings.isOff ? { label: t.talk.voice.offTitle } : {})} className={voice.state === 'listening' ? 'is-listening' : ''} aria-pressed={voice.state === 'listening'} disabled={voice.state === 'starting'} onClick={press} />
    )
  const interim =
    voice.interim === '' ? null : (
      <p className="talk-interim" aria-live="polite">
        {voice.interim}
      </p>
    )
  return { ref, onSelect, onTyped, mic, interim, abort: voice.abort }
}
