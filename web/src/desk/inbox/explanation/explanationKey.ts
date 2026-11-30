import type { Explanation } from '../../../api/teamview'

/** What an explanation is, as one string: the same text when it is the same explanation, so that a replaced one is told from the one that was read. */
export const explanationKey = (explanation: Explanation | undefined): string => JSON.stringify(explanation ?? null)
