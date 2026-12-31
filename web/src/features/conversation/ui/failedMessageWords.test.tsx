import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const PATH = '/talk/acme/app/lead'
const PROBE = 'Only the owner of this team writes here.'
const json = (body: unknown, status: number) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })
const isSend = (request: Request) => request.method === 'POST' && new URL(request.url, 'http://mock.local').pathname.endsWith('/messages')

/** Everything a person could read or hear on the page: its text, and the names and titles that are not text. */
const everythingSaid = (): string =>
  [document.body.textContent ?? '', ...Array.from(document.querySelectorAll('[aria-label],[title]')).flatMap((element) => [element.getAttribute('aria-label') ?? '', element.getAttribute('title') ?? ''])].join('\n')

/** A message written to the agent and answered by the node with `status` and a sentence of its own: the row of the message in the conversation, once it has stopped. */
async function stoppedWith(status: number, locale: 'en' | 'ja', text: string, code?: string): Promise<HTMLElement> {
  const user = userEvent.setup()
  const node = createTestNode({ conversations: true })
  const client = createApiClient(async (request) => (isSend(request) ? json({ error: PROBE, code }, status) : node.handle(request)))
  renderApp({ path: PATH, node, client, enrolled: true, locale })
  await user.type(await screen.findByRole('textbox', { name: locale === 'ja' ? 'Leadへのメッセージ' : 'Message to Lead' }), text)
  const sendName = locale === 'ja' ? /^送る/ : /^Send \(/
  await waitFor(() => expect(screen.getByRole('button', { name: sendName })).toBeEnabled())
  await user.click(screen.getByRole('button', { name: sendName }))
  const list = await screen.findByRole('list', { name: locale === 'ja' ? 'Leadとのチャット' : 'Conversation with Lead' })
  return (await within(list).findByText(text)).closest('li') as HTMLElement
}

describe('what a message that did not go says of why', () => {
  it.each([
    ['en', 'Not sent', 'Send again', 'Discard'],
    ['ja', '送れませんでした', 'もう一度送る', '破棄'],
  ] as const)('uses a short label without a full stop when a message can be retried in %s', async (locale, what, again, discard) => {
    const row = await stoppedWith(403, locale, 'Please look at #12')
    expect(await within(row).findByRole('button', { name: what })).toBeEnabled()
    expect(within(row).getByRole('button', { name: again })).toBeEnabled()
    expect(within(row).getByRole('button', { name: discard })).toBeEnabled()
  })

  it.each([
    [403, 'messageNotAllowed', 'This home node does not allow this message.'],
    [404, 'agentGone', 'This agent is no longer in the organization.'],
    [404, 'teamGone', 'This team is no longer in the organization.'],
  ] as const)('offers only discard after %s %s', async (status, code, reason) => {
    const row = await stoppedWith(status, 'en', 'Please look at #12', code)
    await waitFor(() => expect(row).toHaveTextContent(reason))
    expect(within(row).queryByRole('button', { name: 'Send again' })).toBeNull()
    await userEvent.click(within(row).getByRole('button', { name: 'Discard' }))
    await waitFor(() => expect(row).not.toBeInTheDocument())
  })

  it.each([
    [403, undefined], [404, undefined], [404, 'later'], [404, 'messageNotAllowed'], [403, 'teamGone'], [409, 'agentGone'],
  ] as const)('keeps both options after %s without a matching code (%s)', async (status, code) => {
    const row = await stoppedWith(status, 'en', 'Please look at #12', code)
    expect(await within(row).findByRole('button', { name: 'Send again' })).toBeEnabled()
    expect(within(row).getByRole('button', { name: 'Discard' })).toBeEnabled()
  })

  it.each([
    [403, 'The node does not allow this.'],
    [404, 'It is no longer there. Open the page again to check.'],
    [413, 'This is too large for the node to take. Make it smaller.'],
    [422, 'The home node did not accept it.'],
  ])('says it in our words for a %s, with no sentence of the node', async (status, words) => {
    const row = await stoppedWith(status, 'en', 'Please look at #12')
    expect(await within(row).findByRole('button', { name: 'Not sent' })).toBeInTheDocument()
    expect(row.querySelector('[data-slot="info-content"]')).toHaveTextContent(words)
    expect(everythingSaid()).not.toContain(PROBE)
  })

  it.each([400, 409])('keeps the node’s own reason after our words for a %s', async (status) => {
    const row = await stoppedWith(status, 'en', 'Please look at #12')
    expect(await within(row).findByRole('button', { name: 'Not sent' })).toBeInTheDocument()
    expect(row.querySelector('[data-slot="info-content"]')).toHaveTextContent(`The home node did not accept it: “${PROBE}”`)
  })

  it.each([
    [403, 'このノードでは、この操作は許されていません。'],
    [413, '大きすぎて、ノードが受け取れません。小さくしてください。'],
    [409, `ホームノードが受け付けませんでした: 「${PROBE}」`],
    [422, 'ホームノードが受け付けませんでした。'],
  ])('says it in Japanese for a %s, and the node’s English only as the reason of a refusal', async (status, words) => {
    const row = await stoppedWith(status, 'ja', 'お願いします')
    expect(await within(row).findByRole('button', { name: '送れませんでした' })).toBeInTheDocument()
    expect(row.querySelector('[data-slot="info-content"]')).toHaveTextContent(words)
    if (status !== 409) expect(everythingSaid()).not.toContain(PROBE)
  })
})
