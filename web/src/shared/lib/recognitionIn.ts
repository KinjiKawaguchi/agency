import type { RecognitionClass } from '@/shared/voice-settings'

/** The browser's recognition, when it has one and the page is a secure context (the browser asks for the microphone only there); otherwise nothing, and the page draws no voice at all. */
export function recognitionIn(win: Window): RecognitionClass | undefined {
  if (!win.isSecureContext) return undefined
  const known = win as unknown as { SpeechRecognition?: RecognitionClass; webkitSpeechRecognition?: RecognitionClass }
  return known.SpeechRecognition ?? known.webkitSpeechRecognition
}
