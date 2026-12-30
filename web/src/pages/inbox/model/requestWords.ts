import type { TeamRequest } from '@/api/teamview'
import { asGiven } from '@/shared/printable'

/** The proposal the viewer read, including the words sent with an option and the target it answers. */
export const requestWords = (request: TeamRequest, showExplanation = true): string => JSON.stringify([
  request.kind,
  asGiven(request, 'title') ?? request.title,
  request.context,
  request.document,
  showExplanation ? request.explanation : undefined,
  request.answerWith,
  request.options.map((option) => [option.key, asGiven(option, 'text') ?? option.text, option.detail, option.isRecommended]),
])
