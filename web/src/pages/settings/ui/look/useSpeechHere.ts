import { useCallback, useEffect, useState } from 'react'
import { isOnDevice, type RecognitionClass, type VoiceLanguage } from '@/shared/voice-settings'

type Answers = Partial<Record<VoiceLanguage, boolean>>

/** Whether this browser turns the speech of a language into text itself. Until it has said so, nothing is taken for granted: `isHere` is undefined. */
export function useSpeechHere(recognition: RecognitionClass | undefined, language: VoiceLanguage) {
  const [answers, setAnswers] = useState<Answers>({}) // stand-in-ok(device): what this browser said of itself, for each language that was asked about
  const look = useCallback(
    async (one: VoiceLanguage): Promise<boolean> => {
      const isHere = recognition !== undefined && (await isOnDevice(recognition, one))
      setAnswers((now) => (now[one] === isHere ? now : { ...now, [one]: isHere }))
      return isHere
    },
    [recognition],
  )
  useEffect(() => {
    if (recognition !== undefined) void look(language)
  }, [recognition, language, look])
  return { isHere: answers[language], look }
}
