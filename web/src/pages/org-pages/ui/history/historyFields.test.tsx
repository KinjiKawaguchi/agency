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
const changesShown = () => [...document.querySelectorAll('.hs-change')].map((line) => line.textContent)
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
  it('says what was done to what, in the viewer’s language, and keeps the node’s sentences, which may say more, in the record of the entry', async () => {
    open([staffing], 'ja')
    const lines = [...(await entryOf('#1')).querySelectorAll<HTMLElement>('.hs-change')]
    expect(lines.map((line) => within(line).getByRole('img').getAttribute('aria-label'))).toEqual(['追加', '変更', '削除', '変更'])
    expect(lines.map((line) => line.querySelector('b')?.textContent)).toEqual(['Bob', 'App', 'scout', 'リカバリーキー'])
    expect(lines.map((line) => line.textContent)).toEqual(['Bobを追加組織のメンバーadd member bob (Bob) as answerer', 'Appの週次予算を変更', 'scoutを削除エージェント', 'リカバリーキーを変更'])
    const record = within(await entryOf('#1')).getByLabelText('ノードの記録', { selector: '[role="dialog"]' })
    expect([...record.querySelectorAll('[lang="en"]')].map((line) => line.textContent)).toEqual(staffing.changes)
  })

  it('says a recovery that starts, one that is cancelled and a new root key each in the node’s sentence, which its fields do not tell apart', async () => {
    const sentences = ['start a recovery', 'cancel the waiting recovery', 'move the root to a new key']
    open([{ version: 1, ...kept, changes: sentences, changeDetails: sentences.map(() => ({ kind: 'changed', about: 'root' })) }], 'ja')
    await entryOf('#1')
    expect(changesShown()).toEqual(sentences)
  })

  it('tells two units of one name apart by their ids', async () => {
    const changes = ['move agent scout to unit web', 'add agent writer (Writer) to unit web-2']
    const changeDetails = [
      { kind: 'changed', about: 'agent', id: 'scout', name: 'Scout', unit: 'web', became: { unit: 'Web' }, saysAll: true },
      { kind: 'added', about: 'agent', id: 'writer', name: 'Writer', place: 'Web', unit: 'web-2', saysAll: true },
    ]
    open([{ version: 1, ...kept, changes, changeDetails }], 'ja')
    await entryOf('#1')
    expect(changesShown()).toEqual(['Scoutを「Web (web)」に移動', 'Writerを追加Web (web-2)'])
  })

  it('says what became of a thing in the viewer’s language, with none of the node’s sentences beside it, which stand in the record', async () => {
    const team = { kind: 'changed', about: 'team', id: 'infra', name: 'Infra', became: { node: 'Lab' } }
    const changes = ['make carol an answerer', 'start a recovery', 'change team infra', 'move team infra to the node https://lab.example']
    const changeDetails = [{ kind: 'changed', about: 'member', id: 'carol', name: 'Carol', became: { role: 'answerer' } }, { kind: 'changed', about: 'root', became: { root: 'recoveryStarted' } }, team, team]
    open([{ version: 1, ...kept, changes, changeDetails }], 'ja')
    const entry = await entryOf('#1')
    expect(changesShown()).toEqual(['Carolを「回答のみ」に変更', '組織の鍵の復旧を開始', 'Infraをノード「Lab」に移動'])
    const record = within(entry).getByLabelText('ノードの記録', { selector: '[role="dialog"]' })
    expect([...record.querySelectorAll('[lang="en"]')].map((line) => line.textContent)).toEqual(changes)
  })

  it.each([
    ['ja', 'Builderを追加App', 'Docsの週次予算を50ドルに変更'],
    ['en', 'Builder addedApp', 'Docs: weekly budget changed to $50'],
  ] as const)('shows the added agent’s team and the new weekly amount once in %s', async (locale, agent, budget) => {
    const changes = ['add agent builder (Builder)', 'set a weekly budget of 50 USD for unit docs']
    const changeDetails = [
      { kind: 'added', about: 'agent', id: 'builder', name: 'Builder', place: 'App' },
      { kind: 'changed', about: 'weeklyBudget', id: 'docs', name: 'Docs', became: { weeklyBudgetUsd: 50 } },
    ]
    open([{ version: 1, ...kept, changes, changeDetails }], locale)
    await entryOf('#1')
    expect(changesShown()).toEqual([agent, budget])
  })

  it('keeps the node’s sentence where what became of a thing is a word that came after this app', async () => {
    open([{ version: 1, ...kept, changes: ['make carol an observer'], changeDetails: [{ kind: 'changed', about: 'member', id: 'carol', name: 'Carol', became: { role: 'observer' } }] }], 'ja')
    await entryOf('#1')
    expect(changesShown()).toEqual(['Carolを変更組織のメンバーmake carol an observer'])
  })

  it('does not say that the organization was made where the node keeps nothing from before the entry', async () => {
    open([{ version: 6, changes: [], isKept: false }, { version: 7, at: kept.at, signature: 'notChecked', changes: ['create the org Acme'], changeDetails: [{ kind: 'added', about: 'org', name: 'Acme' }], isKept: true }])
    const entry = await entryOf('#7')
    expect(within(entry).getByText('Nothing from before this is kept on this node, so what changed is not known.')).toBeInTheDocument()
    expect(entry).not.toHaveTextContent('Acme')
  })

  it('says a change of something it does not know in the node’s sentence alone: a name may be the one of what it is on', async () => {
    open([{ version: 1, ...kept, changes: ['add gadget g1'], changeDetails: [{ kind: 'added', about: 'toString', id: 'g1', name: 'Gadget' }] }])
    const line = (await entryOf('#1')).querySelector('.hs-change')
    expect(line?.textContent).toBe('add gadget g1')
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
      ['agent', 'Scout'],
      ['unit', 'Bob'],
      ['root', 'Alice'],
    ])
    expect(within(await entryOf('#4')).getByText('Signed with the recovery key')).toBeInTheDocument()
    expect(screen.getAllByText('Signed with the recovery key')).toHaveLength(1)
    expect(document.querySelectorAll('.hs-entry .face.agent')).toHaveLength(1)
    expect(within(await entryOf('#3')).getByText('Agent')).toHaveClass('sr-only')
    for (const line of [unit, agent, 'root key aaaa', 'recovery key 9a9a']) expect(screen.getByText(`by ${line}`)).toBeInTheDocument()
  })

  it.each(['invalid', 'notChecked'])('names no one where the signature is %s, even if the node gave their name', async (signature) => {
    open([{ ...staffing, signature }])
    const entry = await entryOf('#1')
    expect(within(entry).getByText('Who made the change is unknown')).toBeInTheDocument()
    expect(entry).not.toHaveTextContent('Alice')
    expect(entry).not.toHaveTextContent('root key')
  })

  it('shows what an agent was asked behind a mark at its name, and only of an agent whose signature is right', async () => {
    const note = 'Please add one more agent for the search.'
    const asked = { changes: [], changeDetails: [], signedBy: 'agent scout', unit: 'dev', agent: 'scout', note }
    open([
      { version: 1, ...kept, ...asked, signer: { key: 'agent', name: 'Scout' } },
      { version: 2, ...kept, ...asked, signer: { key: 'agent', name: 'Scout' }, signature: 'invalid' },
      { version: 3, ...kept, ...asked, signer: { key: 'unit', member: 'bob', name: 'Bob' } },
    ])
    const card = within(await entryOf('#1')).getByLabelText('What the agent was asked', { selector: '[role="dialog"]' })
    expect(card).toHaveTextContent(note)
    expect(screen.getAllByText(note)).toHaveLength(1)
  })

  it('names the person a browser is of as the history does, and not by a name that a version with a wrong signature gave them', async () => {
    const device = (version: number, member: string) => ({ version, ...kept, changes: ['add device'], changeDetails: [{ kind: 'added', about: 'device', id: 'd-1', name: 'Laptop', member }] })
    const member = (version: number, name: string, more: object = {}) => ({ version, ...kept, changes: ['add member'], changeDetails: [{ kind: 'added', about: 'member', id: 'bob', name }], ...more })
    open([member(1, 'Bob'), member(2, 'Alice', { signature: 'invalid' }), device(3, 'bob'), device(4, 'carol')])
    expect((await entryOf('#3')).querySelector('.hs-change')).toHaveTextContent('Laptop addedBob')
    expect((await entryOf('#4')).querySelector('.hs-change')).toHaveTextContent('Laptop addedcarol')
  })

  it('only takes a device holder’s name from a version the node verified', async () => {
    const device = (version: number, signature: string) => ({
      version, ...kept, signature, changes: ['add device'],
      changeDetails: [{ kind: 'added', about: 'device', id: 'd-1', name: 'Laptop', member: 'owner', place: 'Holder' }],
    })
    open([device(1, 'valid'), device(2, 'invalid'), { ...device(3, 'notChecked'), comparedWith: 1 }])
    await entryOf('#3')
    expect(changesShown()).toEqual(['Laptop addedowner', 'Laptop addedowner', 'Laptop addedHolder'])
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
    expect(changesShown()).toEqual(['scout removedAgent'])
    await userEvent.click(screen.getByRole('button', { name: '3 more' }))
    expect(changesShown()).toEqual([`Bob addedMember${staffing.changes[0]}`, 'App: weekly budget changed', 'scout removedAgent', 'Recovery key changed'])
    await userEvent.click(kinds.getByRole('button', { name: 'Added' }))
    expect(numbers()).toEqual(['#2', '#1'])
    expect(changesShown()).toEqual(['Carol addedMember', `Bob addedMember${staffing.changes[0]}`])
    await userEvent.click(kinds.getByRole('button', { name: 'All' }))
    expect(changesShown()).toContain('scout removedAgent')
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
