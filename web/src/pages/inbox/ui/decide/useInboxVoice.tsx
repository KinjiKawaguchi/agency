import { lazy, Suspense, useCallback, useState } from 'react'
import { useSpokenCursor } from '@/shared/voice'
import type { VoiceLanguage } from '@/shared/voice-recognition'
import { askAgain } from '@/shared/lib/loading'

const FieldMic = lazy(() => askAgain(() => import('@/entities/voice-field')))

/** The recognized words load with the microphone. A blurred field previews the current guess at the cursor. */
export function useInboxVoice(text: string, place: string, write: (text: string) => void) {
  const cursor = useSpokenCursor(text, place)
  const [heard, setHeard] = useState<{ text: string; language: VoiceLanguage }>()
  const [editing, setEditing] = useState(false)
  const onInterim = useCallback((text: string, language: VoiceLanguage) => {
    setHeard(text === '' ? undefined : { text, language })
  }, [])
  const mic = (
    <Suspense fallback={null}>
      <FieldMic place={place} onWords={(spoken, language) => write(cursor.put(spoken, language))} onInterim={onInterim} />
    </Suspense>
  )
  const shown = editing || heard === undefined ? text : cursor.preview(heard.text, heard.language)
  return {
    ...cursor, mic, shown,
    onFocus: () => setEditing(true),
    onBlur: () => setEditing(false),
    interim: heard === undefined ? null : <p className="sr-only" aria-live="polite">{heard.text}</p>,
  }
}
