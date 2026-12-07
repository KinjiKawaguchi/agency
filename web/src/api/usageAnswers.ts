// A team's token use (`GET /api/orgs/{org}/teams/{team}/usage`): the cost of each day by person, and each person's total. It is read once, here, before the costs page draws it.
import type { TokenUsage } from './clientApi'
import { count, dict, list, obj, reading, text } from './shape'

export const readTokenUsage = reading(
  obj<TokenUsage>({
    org: text,
    team: text,
    days: count,
    generatedAt: text,
    byDay: list(obj({ date: text, costUsd: dict(count) })),
    byPerson: list(obj({ person: text, costUsd: count, tokens: obj({ input: count, output: count, cacheRead: count, cacheWrite: count }) })),
  }),
  'token use',
)
