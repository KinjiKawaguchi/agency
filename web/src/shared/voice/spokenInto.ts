import type { VoiceLanguage } from '@/shared/voice-recognition'

/**
 * `text` with what was `spoken` put in at `cursor` as plain text, and where the cursor is after it. The browser gives the words of a pause without the space between
 * them; English gets one where the words before it do not end with one, and Japanese none. Words of only white space add nothing.
 */
export function spokenInto(text: string, cursor: number, spoken: string, language: VoiceLanguage): { text: string; cursor: number } {
  const words = spoken.trim()
  const at = Math.min(Math.max(cursor, 0), text.length)
  if (words === '') return { text, cursor: at }
  const before = text.slice(0, at)
  const gap = language === 'en-US' && before !== '' && !/\s$/.test(before) ? ' ' : ''
  const inserted = `${gap}${words}`
  return { text: `${before}${inserted}${text.slice(at)}`, cursor: at + inserted.length }
}
