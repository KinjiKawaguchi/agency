import { printable } from '../shared/printable'

/** The most characters of a message (the node's and the harness's rule, `testdata/conversation-text.json`). */
export const MAX_MESSAGE_CHARACTERS = 4000

export type MessageTextProblem = 'empty' | 'tooLong' | 'hidden'

/**
 * What is wrong with the text of a message, or nothing. The text is written once, trimmed, and signed as it is: a client refuses what the node and the harness
 * would, so that nothing it signs is refused later. A control character other than a line feed and a tab, and a character that hides or reorders text, is
 * refused (the text goes into an agent's session, where an escape sequence or a hidden character could change what it reads or what the terminal does).
 */
export function messageTextProblem(text: string): MessageTextProblem | null {
  const trimmed = text.trim()
  if (trimmed === '') return 'empty'
  if ([...trimmed].length > MAX_MESSAGE_CHARACTERS) return 'tooLong'
  const withoutBreaks = trimmed.replace(/[\t\n]/g, '')
  return printable(withoutBreaks) === withoutBreaks ? null : 'hidden'
}
