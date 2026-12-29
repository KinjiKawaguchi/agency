import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '../api/client'
import { createMockNode } from '../mock/node'
import { renderApp } from './render'

/** The page against a node that measured what the options say. */
export const open = (options: Parameters<typeof createMockNode>[0] = {}, extra: Parameters<typeof renderApp>[0] = {}) => renderApp({ path: '/latency', enrolled: true, node: createMockNode(options), ...extra })

type Answer = Record<string, unknown> & { series: Array<Record<string, unknown>> }

/** The page against a node whose answer is changed on its way. */
export function openChanged(options: Parameters<typeof createMockNode>[0], change: (answer: Answer) => unknown): void {
  const node = createMockNode(options)
  const client = createApiClient(async (request) => {
    const answer = await node.handle(request)
    if (new URL(request.url, 'http://mock.local').pathname !== '/api/metrics') return answer
    return new Response(JSON.stringify(change((await answer.json()) as Answer)), { status: 200, headers: { 'content-type': 'application/json' } })
  })
  renderApp({ path: '/latency', enrolled: true, node, client })
}

export const kind = async (name: string) => within(await screen.findByRole('region', { name }))
export const READS = 'Answers of the home node'

/** A group's line: a button that opens what is behind it. */
export const line = (scope: ReturnType<typeof within>, name: string): HTMLElement => scope.getByRole('button', { name: new RegExp(`^${name}`) })
/** Opens a group's line; the first of the page is open already. */
export async function openLine(scope: ReturnType<typeof within>, name: string): Promise<void> {
  if (line(scope, name).getAttribute('aria-expanded') !== 'true') await userEvent.click(line(scope, name))
}
export const linesIn = (scope: ReturnType<typeof within>): string[] => scope.getAllByRole('button').flatMap((one: HTMLElement) => one.querySelector('.latency-name > span')?.textContent ?? [])
