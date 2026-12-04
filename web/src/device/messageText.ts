import { printable } from '../shared/printable'

/** The most characters of a message (the node's and the harness's rule, `testdata/conversation-text.json`). */
export const MAX_MESSAGE_CHARACTERS = 4000

/** How many characters the trimmed text is past the limit, 0 within it: the count the node makes (Unicode scalar values), so the screen and the node agree at the edge. */
export const charactersOver = (text: string): number => Math.max(0, [...text.trim()].length - MAX_MESSAGE_CHARACTERS)

const UNPAIRED_SURROGATE = /\p{Cs}/u

export type MessageTextProblem = 'empty' | 'tooLong' | 'hidden'

/**
 * What is wrong with the text of a message, or nothing. The text is written once, trimmed, and signed as it is: a client refuses what the node and the harness
 * would, so that nothing it signs is refused later. A control character other than a line feed and a tab, and a character that hides or reorders text, is
 * refused, and so is a surrogate that is not half of a pair (the text goes into an agent's session, where an escape sequence or a hidden character could change what it reads or what the terminal does).
 */
export function messageTextProblem(text: string): MessageTextProblem | null {
  const trimmed = text.trim()
  if (trimmed === '') return 'empty'
  if (charactersOver(trimmed) > 0) return 'tooLong'
  // A node reads Unicode scalar values only: a surrogate that is not half of a pair (`\p{Cs}` matches only such a one with the `u` flag) is a broken character, said as a hidden one.
  if (UNPAIRED_SURROGATE.test(trimmed)) return 'hidden'
  const withoutBreaks = trimmed.replace(/[\t\n]/g, '')
  return printable(withoutBreaks) === withoutBreaks ? null : 'hidden'
}
