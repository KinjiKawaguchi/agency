import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { createTestNode } from '@/test/testDevice'
import { renderApp } from '@/test/render'
import sample from '../../../../../../testdata/conversation.client.sample.json'

const PATH = '/talk/acme/app/lead'
const REASON = "the team's runtime refused the message: "

const NODE_WORDS = {
  misplaced: "the message's org and team differ from where it was sent",
  expired: 'the message expired, or its time is too far ahead',
  takesNone: 'this team takes no messages now',
  custody: 'this device cannot write to agents: its key is not kept as this team takes',
  ownerOnly: 'only the owner of this team writes to its agents',
  noAgent: 'no agent of this team takes messages at that target',
  runtime: "the team's runtime refused the message",
  node: "the team's node refused the message",
}

/** What each refusal says under the message, in each language, and the one next step it has. `next`: a word button, an icon link, or none. */
const CASES: ReadonlyArray<{ said: string; en: string; ja: string; next: { word?: string; icon?: string } }> = [
  { said: NODE_WORDS.custody, en: 'This browser’s key is not kept where this team takes it.', ja: 'このブラウザの鍵は、このチームが受け付ける場所にありません。', next: { word: 'How to fix' } },
  { said: NODE_WORDS.expired, en: 'It expired before the agent took it.', ja: 'エージェントが受け取る前に、期限が切れました。', next: { word: 'Write again' } },
  { said: NODE_WORDS.takesNone, en: 'This team is not taking messages now.', ja: 'このチームは、いま、メッセージを受け付けていません。', next: {} },
  { said: NODE_WORDS.ownerOnly, en: 'Only the team owner can write to this team’s agents.', ja: 'このチームのエージェントに書けるのは、既定の回答者だけです。', next: {} },
  { said: NODE_WORDS.noAgent, en: 'This agent is not taking messages now.', ja: 'このエージェントは、いま、メッセージを受け付けていません。', next: { icon: 'See the agents you can talk to' } },
  { said: NODE_WORDS.runtime, en: 'The team’s runtime did not take it.', ja: 'チームのランタイムが受け付けませんでした。', next: {} },
  { said: `${REASON}signature`, en: 'The team’s runtime did not take it (the signature does not match).', ja: 'チームのランタイムが受け付けませんでした（署名が合いません）。', next: {} },
  { said: `${REASON}device`, en: 'The team’s runtime did not take it (the browser or app that signs does not match its registration).', ja: 'チームのランタイムが受け付けませんでした（署名に使うブラウザとアプリが、登録と合いません）。', next: {} },
  { said: `${REASON}definition`, en: 'The team’s runtime did not take it (it does not match the team’s definition).', ja: 'チームのランタイムが受け付けませんでした（チームの定義と合いません）。', next: {} },
  { said: `${REASON}malformed`, en: 'The team’s runtime did not take it (the message is not in the right form).', ja: 'チームのランタイムが受け付けませんでした（メッセージの形が正しくありません）。', next: {} },
  { said: `${REASON}custody`, en: 'This browser’s key is not kept where this team takes it.', ja: 'このブラウザの鍵は、このチームが受け付ける場所にありません。', next: { word: 'How to fix' } },
  { said: `${REASON}owner`, en: 'Only the team owner can write to this team’s agents.', ja: 'このチームのエージェントに書けるのは、既定の回答者だけです。', next: {} },
  { said: `${REASON}expired`, en: 'It expired before the agent took it.', ja: 'エージェントが受け取る前に、期限が切れました。', next: { word: 'Write again' } },
  { said: NODE_WORDS.misplaced, en: 'The team’s node did not take it.', ja: 'チームのノードが受け付けませんでした。', next: {} },
  { said: NODE_WORDS.node, en: 'The team’s node did not take it.', ja: 'チームのノードが受け付けませんでした。', next: {} },
]

const json = (body: unknown): Response => new Response(JSON.stringify(body), { headers: { 'content-type': 'application/json' } })

function showRefused(said: string | undefined, locale: 'en' | 'ja', state: 'refused' | 'expired' = 'refused') {
  const entry = { kind: 'message', id: 'a0b1c2d3e4f5061728394a5b6c7d8e9f', at: '2026-11-29T08:00:00Z', text: 'Who is on call?', state, ...(said === undefined ? {} : { reason: said }) }
  const node = createTestNode({ conversations: true })
  const client = createApiClient(async (request) => (new URL(request.url, 'http://mock.local').pathname.endsWith('/conversations/lead') ? json({ ...sample, entries: [entry] }) : node.handle(request)))
  renderApp({ path: PATH, node, client, enrolled: true, locale })
}

const rowOf = async (): Promise<HTMLElement> => (await screen.findByText('Who is on call?')).closest('li') as HTMLElement

/** The buttons that do something: not the ⓘ, which only shows the rest of its line. */
const actionsOf = (row: HTMLElement): Array<string | null> => within(row).queryAllByRole('button').filter((button) => button.dataset.slot !== 'info').map((button) => button.textContent)

describe('the line under a message the team’s node refused', () => {
  it.each(CASES)('says $said in plain words in English, with its one next step', async ({ said, en, next }) => {
    showRefused(said, 'en')
    const row = await rowOf()
    expect(row.querySelector('.talk-status')).toHaveTextContent(`Not delivered. ${en}`)
    expect(within(row).getByText('Not delivered.').tagName).toBe('STRONG')
    expect(row).not.toHaveTextContent(said)
    expect(actionsOf(row)).toEqual(next.word === undefined ? [] : [next.word])
    if (next.icon !== undefined) expect(within(row).getByRole('link', { name: next.icon })).toHaveAttribute('href', '/talk')
    else expect(within(row).queryByRole('link')).not.toBeInTheDocument()
  })

  it.each(CASES)('says $said in Japanese, and none of it in the node’s English', async ({ said, ja }) => {
    showRefused(said, 'ja')
    const row = await rowOf()
    expect(row.querySelector('.talk-status')).toHaveTextContent(`届きませんでした。${ja}`)
    expect(row).not.toHaveTextContent(/the (team|message|node)|this (team|device)|only the owner|no agent/i)
  })

  it.each([undefined, NODE_WORDS.node, NODE_WORDS.ownerOnly])('says that a message the node holds as expired expired, whatever reason it carries (%#)', async (said) => {
    showRefused(said, 'en', 'expired')
    const row = await rowOf()
    expect(row.querySelector('.talk-status')).toHaveTextContent('Not delivered. It expired before the agent took it.')
    expect(row.querySelector('.talk-status')).toHaveClass('is-expired')
    expect(actionsOf(row)).toEqual(['Write again'])
  })

  it('says in its line only that it did not arrive, and why behind the line’s one ⓘ', async () => {
    showRefused(NODE_WORDS.ownerOnly, 'en')
    const row = await rowOf()
    expect(row.querySelector('.talk-status.is-refused')).not.toBeNull()
    const marks = within(row).getAllByRole('button', { name: /Details$/ })
    expect(marks.map((mark) => mark.getAttribute('aria-label'))).toEqual(['Not delivered. Details'])
    const why = document.getElementById(marks[0]?.getAttribute('aria-controls') ?? '')
    expect(why?.textContent).toBe('Only the team owner can write to this team’s agents.')
  })
})

describe('"How to fix", for a key this team does not take', () => {
  const SHEET = 'This browser cannot write to agents'

  it('opens the sheet that says why, and never offers to remove the browser, and closes by its icon or Escape', async () => {
    const user = userEvent.setup()
    showRefused(NODE_WORDS.custody, 'en')
    const row = await rowOf()
    await user.click(within(row).getByRole('button', { name: 'How to fix' }))
    const sheet = await screen.findByRole('dialog', { name: SHEET })
    expect(sheet).toHaveTextContent('This team takes messages only from an iPhone or Mac app that keeps its key in hardware. This team’s setting does not take a browser’s key.')
    expect(sheet).toHaveTextContent('There is no need to remove this browser.')
    expect(within(sheet).getAllByRole('button').map((button) => button.getAttribute('aria-label'))).toEqual(['Close'])
    await user.click(within(sheet).getByRole('button', { name: 'Close' }))
    expect(screen.queryByRole('dialog', { name: SHEET })).not.toBeInTheDocument()
    await user.click(within(row).getByRole('button', { name: 'How to fix' }))
    await screen.findByRole('dialog', { name: SHEET })
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('dialog', { name: SHEET })).not.toBeInTheDocument()
  })

  it('says it in Japanese', async () => {
    const user = userEvent.setup()
    showRefused(NODE_WORDS.custody, 'ja')
    const row = await rowOf()
    await user.click(within(row).getByRole('button', { name: '直し方' }))
    const sheet = await screen.findByRole('dialog', { name: 'このブラウザでは、エージェントに書けません' })
    expect(sheet).toHaveTextContent('ブラウザの鍵は、このチームの設定では受け付けません。')
    expect(sheet).toHaveTextContent('このブラウザの登録を解除する必要はありません。ほかの操作は、これまでどおりです。')
    expect(sheet).not.toHaveTextContent('「登録を解除」')
  })
})
