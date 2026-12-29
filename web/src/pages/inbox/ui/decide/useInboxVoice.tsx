import { lazy, Suspense, useState, type ReactNode } from 'react'
import { useSpokenCursor, type SpokenCursor } from '@/shared/voice'
import { askAgain } from '@/shared/lib/loading'

const FieldMic = lazy(() => askAgain(() => import('@/entities/voice-field')))

export interface InboxVoice extends SpokenCursor {
  /** Talk's microphone, loaded with the box; nothing where the browser has no speech recognition. */
  mic: ReactNode
  /** What the browser still guesses at, shown apart from the field: never in the draft and never sent. */
  interim: ReactNode
}

/**
 * Talk's voice for a field of the inbox: what the browser finished hearing goes into `text` where the cursor is, through `write`, for the owner to read and send.
 * The recognition and its words load with the microphone, apart from the script every page loads.
 */
export function useInboxVoice(text: string, place: string, write: (text: string) => void): InboxVoice {
  const cursor = useSpokenCursor(text, place)
  const [heard, setHeard] = useState('') // stand-in-ok(device): what this browser's recognizer still guesses at, nothing before it listens
  const mic = (
    <Suspense fallback={null}>
      <FieldMic place={place} onWords={(spoken, language) => write(cursor.put(spoken, language))} onInterim={setHeard} />
    </Suspense>
  )
  const interim =
    heard === '' ? null : (
      <p className="talk-interim" aria-live="polite">
        {heard}
      </p>
    )
  return { ...cursor, mic, interim }
}
