import { readChangeDetails } from '@/api/changeFields'
import type { HistoryChange } from '@/api/clientApi'
import { MalformedAnswer } from '@/api/malformedAnswer'

/** One thing that a version changes: the node's sentence, and the same in fields where the node gives them. */
export interface ChangeLine {
  said: string
  fields: HistoryChange | undefined
}

function fieldsOf(details: unknown, sentences: number): readonly HistoryChange[] | undefined {
  if (details === undefined) return undefined
  try {
    return readChangeDetails(details, sentences)
  } catch (error) {
    if (error instanceof MalformedAnswer) return undefined
    throw error
  }
}

/**
 * The lines of a change that waits for a signature, in the node's order. Fields that cannot be read are left out of every line, never of some: the sentences, which are what is signed on, stand
 * there then, and none is missing.
 */
export function linesOf({ changes, changeDetails }: { changes: readonly string[]; changeDetails?: unknown }): readonly ChangeLine[] {
  const fields = fieldsOf(changeDetails, changes.length)
  return changes.map((said, index) => ({ said, fields: fields?.[index] }))
}
