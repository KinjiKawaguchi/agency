import { useCallback, useEffect, useLayoutEffect, useRef, type RefObject, type SyntheticEvent } from 'react'
import { spokenInto } from './spokenInto'
import type { VoiceLanguage } from '@/shared/voice-recognition'

export interface SpokenCursor {
  /** For the field: its element, so that the cursor is put after the words that were spoken. */
  ref: RefObject<HTMLTextAreaElement | null>
  /** For the field's `onSelect`: where the cursor is, which is where the words spoken next go. */
  onSelect: (event: SyntheticEvent<HTMLTextAreaElement>) => void
  /** For the field's `onChange`: where the cursor is after what was typed. */
  onTyped: (cursor: number) => void
  /** The field's text with `spoken` put in where the cursor is, as plain text; the cursor goes after it. */
  preview: (spoken: string, language: VoiceLanguage) => string
  put: (spoken: string, language: VoiceLanguage) => string
}

/**
 * Where words spoken into a field go: the cursor of `text`, followed as the member types and moves it. `place` names what the field is for (a conversation,
 * a request): when it changes, the cursor starts again at the end of the text shown. It holds no recognition, so a field that may never listen carries little.
 */
export function useSpokenCursor(text: string, place: string): SpokenCursor {
  const ref = useRef<HTMLTextAreaElement>(null)
  const textNow = useRef(text)
  textNow.current = text
  const cursor = useRef(text.length)
  const cursorAfterWords = useRef<number | undefined>(undefined)
  useEffect(() => {
    cursor.current = textNow.current.length
  }, [place])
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
  const put = useCallback((spoken: string, language: VoiceLanguage) => {
    const placed = spokenInto(textNow.current, cursor.current, spoken, language)
    textNow.current = placed.text
    cursor.current = placed.cursor
    cursorAfterWords.current = placed.cursor
    return placed.text
  }, [])
  const preview = (spoken: string, language: VoiceLanguage) => spokenInto(text, cursor.current, spoken, language).text
  return { ref, onSelect, onTyped, put, preview }
}
