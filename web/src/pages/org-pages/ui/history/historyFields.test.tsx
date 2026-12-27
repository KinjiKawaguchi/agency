import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const isHistory = (request: Request): boolean => new URL(request.url, 'http://mock.local').pathname.endsWith('/history')
const kept = { at: '2026-11-24T12:00:00Z', signature: 'valid', signedBy: 'root key aaaa', follows: true, isKept: true }

/** The page of a node whose history is these entries. */
const open = (entries: readonly object[], locale: 'en' | 'ja' = 'en') => {
  const node = createTestNode({ history: 3 })
  const client = createApiClient(async (request) => (isHistory(request) ? Response.json({ entries }) : node.handle(request)))
  return renderApp({ path: '/org?page=history', node, client, enrolled: true, locale })
}
const entryOf = async (number: string) => (await screen.findByText(number)).closest<HTMLElement>('.hs-entry') as HTMLElement
const numbers = () => screen.queryAllByText(/^#\d+$/).map((one) => one.textContent)

const staffing = {
  version: 1,
  ...kept,
  signer: { key: 'root', member: 'alice', name: 'Alice' },
  changes: ['add member bob (Bob) as answerer', 'set a weekly budget of 50 USD for unit app', 'remove agent scout', 'replace the recovery key'],
  changeDetails: [
    { kind: 'added', about: 'member', id: 'bob', name: 'Bob' },
    { kind: 'changed', about: 'weeklyBudget', id: 'app', name: 'App' },
    { kind: 'removed', about: 'agent', id: 'scout', name: '' },
    { kind: 'changed', about: 'recoveryKey' },
  ],
}

describe('the history of a node that gives its words as fields', () => {
  it('says what was done to what, in the viewer’s language, and keeps the node’s sentence, which may say more', async () => {
    open([staffing], 'ja')
    const lines = [...(await entryOf('#1')).querySelectorAll<HTMLElement>('.hs-change')]
    expect(lines.map((line) => within(line).getByRole('img').getAttribute('aria-label'))).toEqual(['追加', '変更', '削除', '変更'])
    expect(lines.map((line) => line.querySelector('b')?.textContent)).toEqual(['Bob', 'App', 'scout', 'リカバリーキー'])
    expect(lines[0]).toHaveTextContent('Bob 組織のメンバー add member bob (Bob) as answerer')
    expect(lines.map((line) => line.querySelector('small')?.textContent)).toEqual(staffing.changes)
  })

  it('draws a change of something it does not know by its name and the node’s sentence', async () => {
    open([{ version: 1, ...kept, changes: ['add gadget g1'], changeDetails: [{ kind: 'added', about: 'toString', id: 'g1', name: 'Gadget' }] }])
    const line = (await entryOf('#1')).querySelector('.hs-change')
    expect(line?.textContent?.replace(/\s+/g, ' ').trim()).toBe('Gadget add gadget g1')
  })

  it('names who signed, keeps the node’s line on the key behind the mark, and says that it was the recovery key', async () => {
    const unit = 'bob, with key 77d0 of unit dev, marked by the root’s node'
    const agent = 'agent scout, with key 3f9c of unit dev, marked by the root’s node'
    const nothing = { changes: [], changeDetails: [] }
    open([
      { version: 1, ...kept, ...nothing, signer: { key: 'root', member: 'alice', name: 'Alice' } },
      { version: 2, ...kept, ...nothing, signedBy: unit, unit: 'dev', signer: { key: 'unit', member: 'bob', name: 'Bob' } },
      { version: 3, ...kept, ...nothing, signedBy: agent, unit: 'dev', agent: 'scout', signer: { key: 'agent', name: 'Scout' } },
      { version: 4, ...kept, ...nothing, signedBy: 'recovery key 9a9a', signer: { key: 'recovery' } },
    ])
    await entryOf('#4')
    expect([...document.querySelectorAll('[data-signer]')].map((one) => [one.getAttribute('data-signer'), one.textContent])).toEqual([
      ['recovery', 'Signed with the recovery key'],
      ['agent', 'ScoutAgent'],
      ['unit', 'Bob'],
      ['root', 'Alice'],
    ])
    expect(document.querySelectorAll('.hs-entry .face.agent')).toHaveLength(1)
    for (const line of [unit, agent, 'root key aaaa', 'recovery key 9a9a']) expect(screen.getByText(`by ${line}`)).toBeInTheDocument()
  })

  it.each(['invalid', 'notChecked'])('names no one where the signature is %s, even if the node gave their name', async (signature) => {
    open([{ ...staffing, signature }])
    const entry = await entryOf('#1')
    expect(within(entry).getByText('Who made the change is unknown')).toBeInTheDocument()
    expect(entry).not.toHaveTextContent('Alice')
    expect(entry).not.toHaveTextContent('root key')
  })

  it('draws a name without a character that reorders the line', async () => {
    const bad = `Al${String.fromCodePoint(0x202e)}ice`
    const { container } = open([{ ...staffing, signer: { key: 'root', member: 'alice', name: bad }, changeDetails: [{ ...staffing.changeDetails[0], name: bad }, ...staffing.changeDetails.slice(1)] }])
    await entryOf('#1')
    expect(screen.getAllByText('Al?ice')).toHaveLength(2)
    expect(container.textContent).not.toContain(String.fromCodePoint(0x202e))
  })

  it('shows the changes of the kind that is pressed, with the rest of an entry a press away', async () => {
    open([staffing, { version: 2, ...kept, changes: ['add member carol (Carol)'], changeDetails: [{ kind: 'added', about: 'member', id: 'carol', name: 'Carol' }] }])
    const kinds = within(await screen.findByRole('group', { name: 'Kind of change' }))
    await userEvent.click(kinds.getByRole('button', { name: 'Removed' }))
    expect(numbers()).toEqual(['#1'])
    expect(screen.getByText('remove agent scout')).toBeInTheDocument()
    expect(screen.queryByText(/add member bob/)).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: '3 more' }))
    expect(screen.getByText(/add member bob/)).toBeInTheDocument()
    await userEvent.click(kinds.getByRole('button', { name: 'Added' }))
    expect(numbers()).toEqual(['#2', '#1'])
    expect(screen.queryByText('remove agent scout')).not.toBeInTheDocument()
    await userEvent.click(kinds.getByRole('button', { name: 'All' }))
    expect(screen.getByText('remove agent scout')).toBeInTheDocument()
  })
})

describe('the history of a node that gives only its words', () => {
  it('draws the sentences alone and the line on the key, and offers no kind to choose', async () => {
    const { signer: _signer, changeDetails: _details, ...old } = staffing
    open([old])
    const entry = await entryOf('#1')
    expect([...entry.querySelectorAll('.hs-changes > li')].map((line) => line.textContent)).toEqual(staffing.changes)
    expect(entry.querySelector('[data-signer]')).toHaveTextContent('by root key aaaa')
    expect(within(entry).queryByRole('img')).not.toBeInTheDocument()
    expect(screen.queryByRole('group', { name: 'Kind of change' })).not.toBeInTheDocument()
  })
})
