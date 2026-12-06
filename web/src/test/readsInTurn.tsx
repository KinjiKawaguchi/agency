import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import type { ReactNode } from 'react'
import { createApiClient } from '../api/client'
import { ApiProvider } from '../api/context'
import { createTestNode } from './testDevice'

export type Answer = () => Promise<Response> | Response

/** An answer that never comes: the read is still being made. */
export const held: Answer = () => new Promise<Response>(() => undefined)
/** The node failing with a status. */
export const fails = (status = 503): Answer => () => Response.json({ error: 'The node could not answer.' }, { status })

/** What the node says of the viewer, as JSON, with `change` worked on it (a field added, the funding changed). */
export async function meAnswer(change: (me: Record<string, unknown>) => Record<string, unknown> = (me) => me, options: Parameters<typeof createTestNode>[0] = {}): Promise<Answer> {
  const answer = await createTestNode(options).handle(new Request('http://mock.local/api/me'))
  const me = (await answer.json()) as Record<string, unknown>
  return () => Response.json(change(me))
}

/**
 * Reads answered in turn: the first read gets the first answer, the next the second, and the last answer is given again after that. The wrapper holds a client of them and a
 * query client that does not retry (the failure is then at once, and a read asked again is `queries.refetchQueries()`).
 */
export function readsInTurn(answers: readonly Answer[]): { wrapper: (props: { children: ReactNode }) => ReactNode; queries: QueryClient; asked: () => number } {
  let asked = 0
  const client = createApiClient(async () => {
    const answer = answers[Math.min(asked, answers.length - 1)] as Answer
    asked += 1
    return answer()
  })
  const queries = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const wrapper = ({ children }: { children: ReactNode }): ReactNode => (
    <ApiProvider client={client}>
      <QueryClientProvider client={queries}>{children}</QueryClientProvider>
    </ApiProvider>
  )
  return { wrapper, queries, asked: () => asked }
}
