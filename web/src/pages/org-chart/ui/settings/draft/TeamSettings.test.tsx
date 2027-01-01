import { useState } from 'react'
import { act, fireEvent, render, screen, within } from '@testing-library/react'
import { beforeEach, expect, it, vi } from 'vitest'
import { I18nProvider } from '@/i18n'
import type { OrgChange } from '../../../model/draft'
import { ToastProvider } from '@/shared/Toasts'
import { playPopovers } from '@/test/popovers'
import { at, example } from './TeamSettings.stories'
import TeamSettings from './TeamSettings'
import { partInfo } from '@/shared/partInfo'

// What is behind the ⓘ is read here, and its file comes later than the page.
beforeAll(() => partInfo.load())

beforeEach(playPopovers)

function open(unit = 'app', incoming: readonly OrgChange[] = [], locale: 'en' | 'ja' = 'en') {
  const base = example(locale)
  const original = structuredClone(base)
  const onClose = vi.fn()
  const onMember = vi.fn()
  const onCheck = vi.fn()
  const changed = vi.fn()
  function Page() {
    const [changes, set] = useState(incoming)
    return <I18nProvider initial={locale}><ToastProvider>
      <TeamSettings base={base} at={at} unit={unit} changes={changes}
        onChange={(next) => { set(next); changed(next) }} onClose={onClose} onMember={onMember} onCheck={onCheck} />
    </ToastProvider></I18nProvider>
  }
  render(<Page />)
  return { base, original, onClose, onMember, onCheck, changed }
}

const button = (name: string) => screen.getByRole('button', { name })
const tab = (name: string) => screen.getByRole('tab', { name })

function pick(name: string) {
  const trigger = button(name)
  fireEvent.click(trigger)
  const box = document.getElementById(trigger.getAttribute('popovertarget')!)!
  act(() => box.showPopover())
  return within(box)
}

const type = (field: HTMLElement, value: string) => fireEvent.change(field, { target: { value } })

it('changes settings in one draft across both tabs, without changing the supplied base', () => {
  const { changed, base, original, onMember } = open()
  expect(screen.getAllByRole('tab')).toHaveLength(2)
  expect(button('Delete team')).toBeDisabled()
  const input = screen.getByRole('textbox', { name: 'Name' })
  type(input, ' ')
  expect(screen.getByRole('alert')).toBeVisible()
  expect(changed).not.toHaveBeenCalled()
  type(input, 'Tablet')
  type(input, 'Mobile')
  expect(screen.getByRole('heading', { name: 'App settings' })).toBeVisible()
  expect(screen.getByText('Changed')).toBeVisible()
  const delegates = within(screen.getByRole('region', { name: 'Who can change the organization' }))
  const lead = delegates.getByRole('button', { name: /Lead.*Up to/ })
  expect(within(lead).getByText('App', { exact: true })).toBeVisible()
  expect(within(lead).queryByText('Mobile', { exact: true })).toBeNull()
  fireEvent.click(pick('Lead').getByRole('button', { name: /Designer/ }))
  const parents = pick('Team above')
  expect(parents.queryByText('Mobile')).toBeNull()
  fireEvent.click(parents.getByText('Web'))
  fireEvent.click(pick('Node').getByText('Server'))
  fireEvent.click(delegates.getByRole('button', { name: /Lead.*Up to/ }))
  expect(onMember).toHaveBeenCalledWith('lead', 'app')
  fireEvent.click(button('End the delegation to Lead'))
  expect(fireEvent.keyDown(tab('Basics'), { key: 'End' })).toBe(false)
  expect(tab('Agents')).toHaveFocus()
  fireEvent.click(button('Take Builder out of the team'))
  expect(changed).toHaveBeenLastCalledWith([
    { kind: 'renameTeam', id: 'app', label: 'Mobile' }, { kind: 'setHead', id: 'app', head: 'designer' },
    { kind: 'moveTeam', id: 'app', parent: 'web' }, { kind: 'setTeamNode', id: 'app', node: 'https://server.example' },
    { kind: 'endDelegation', id: 'app', agent: 'lead' }, { kind: 'takeOut', id: 'builder' },
  ])
  fireEvent.keyDown(tab('Agents'), { key: 'ArrowLeft' })
  expect(screen.getByRole('textbox')).toHaveValue('Mobile')
  expect(button('Node')).toHaveTextContent('Server')
  expect(base).toEqual(original)
})

it('offers only removing browser access, and keeps the read-only values and their explanations', async () => {
  const { changed } = open('app', [], 'ja')
  expect(screen.queryByRole('button', { name: 'リクエストの宛先' })).toBeNull()
  expect(screen.getByText('Alice')).toBeVisible()
  fireEvent.click(pick('チャットの送信元').getByText('アプリだけ'))
  expect(changed).toHaveBeenLastCalledWith([{ kind: 'removeBrowserAccess', id: 'app' }])
  expect(screen.queryByRole('button', { name: 'チャットの送信元' })).toBeNull()
  expect(screen.getByText('アプリだけ')).toBeVisible()
  const about = '変更には、アプリでの承認が必要です。'
  await screen.findByText(about)
  fireEvent.click(button('「チャットの送信元」について'))
  expect(button('「チャットの送信元」について')).toHaveAttribute('aria-expanded', 'true')
  fireEvent.click(button('「リクエストの宛先」について'))
  expect(button('「リクエストの宛先」について')).toHaveAttribute('aria-expanded', 'true')
  expect(await screen.findByText((value) => value.endsWith(about) && value !== about)).toBeInTheDocument()
})

it.each([
  ['en', 'About “Who can change the organization”', '“Permissions” on the page of each shows what needs approval.'],
  ['ja', '「組織変更が可能なメンバー」について', '何に承認が必要かは、その人やエージェントのページの「権限」で見られます。'],
] as const)('says where to see what the members with a delegation need approval for (%s)', async (locale, about, where) => {
  open('app', [], locale)
  // The mark that opens the words takes the place of the first one when its file is here, and the words come with it.
  await screen.findByText((words) => words.endsWith(where))
  fireEvent.click(button(about))
  expect(screen.getByRole('dialog', { name: about })).toHaveTextContent(where)
})

it('adds and undoes a subteam, and can delete an empty team and undo the deletion', () => {
  const { changed } = open('empty')
  expect(screen.queryByText('Node')).toBeNull()
  const add = pick('Add a team')
  type(add.getByRole('searchbox'), 'Web')
  expect(add.getByRole('button', { name: 'Add' })).toBeDisabled()
  type(add.getByRole('searchbox'), 'Tools')
  fireEvent.click(add.getByRole('button', { name: 'Add' }))
  expect(changed).toHaveBeenLastCalledWith([{ kind: 'addTeam', id: 'tools', label: 'Tools', parent: 'empty' }])
  expect(button('Delete team')).toBeDisabled()
  fireEvent.click(button('Undo adding Tools'))
  fireEvent.click(button('Delete team'))
  expect(changed).toHaveBeenLastCalledWith([{ kind: 'deleteEmptyTeam', id: 'empty' }])
  fireEvent.click(button('Undo deletion'))
  expect(changed).toHaveBeenLastCalledWith([])
})

it('checks a deletion even when the removed team had an invalid name', () => {
  const { onCheck } = open('empty')
  const field = screen.getByRole('textbox', { name: 'Name' })
  type(field, '')
  expect(field).toHaveAttribute('aria-invalid', 'true')
  fireEvent.click(button('Delete team'))
  fireEvent.click(button('Check'))
  expect(onCheck).toHaveBeenCalledOnce()
})

it('brings an agent, adds one and takes one out, each with its own undo', () => {
  const { changed } = open()
  fireEvent.click(tab('Agents'))
  fireEvent.click(pick('Add an agent').getByText('Writer'))
  const add = pick('Add an agent')
  const search = add.getByRole('searchbox', { name: 'Search by name or enter a new name' })
  expect(search).toHaveAttribute('placeholder', 'Search by name or enter a new name')
  type(search, 'Tester')
  fireEvent.click(add.getByText(/Tester/))
  fireEvent.click(button('Take Designer out of the team'))
  expect(changed).toHaveBeenLastCalledWith([
    { kind: 'moveAgent', id: 'writer', unit: 'app' },
    { kind: 'addAgent', id: 'tester', label: 'Tester', unit: 'app' },
    { kind: 'takeOut', id: 'designer' },
  ])
  fireEvent.click(button('Put Designer back'))
  fireEvent.click(button('Undo adding Writer'))
  fireEvent.click(button('Undo adding Tester'))
  expect(changed).toHaveBeenLastCalledWith([])
})

it('keeps edits on close and asks before discarding only edits made on this visit', async () => {
  const incoming: OrgChange[] = [{ kind: 'addSeat', id: 'tester', label: 'Tester', unit: 'web' }]
  const { changed, onClose } = open('app', incoming)
  type(screen.getByRole('textbox'), 'Tablet')
  expect(window.dispatchEvent(new Event('beforeunload', { cancelable: true }))).toBe(false)
  fireEvent.click(button('Close settings'))
  expect(onClose).toHaveBeenCalledOnce()
  expect(changed).toHaveBeenLastCalledWith([...incoming, { kind: 'renameTeam', id: 'app', label: 'Tablet' }])
  const list = pick('2 changes')
  const undo = list.getAllByRole('button', { name: 'Undo' })
  expect(undo).toHaveLength(2)
  fireEvent.click(undo[1]!)
  expect(changed).toHaveBeenLastCalledWith(incoming)
  type(screen.getByRole('textbox'), 'Tablet')
  fireEvent.click(list.getByRole('button', { name: 'Discard changes' }))
  fireEvent.click(await screen.findByRole('button', { name: 'Keep editing' }))
  expect(onClose).toHaveBeenCalledOnce()
  expect(screen.getByRole('textbox')).toHaveValue('Tablet')
  fireEvent.click(pick('2 changes').getByRole('button', { name: 'Discard changes' }))
  const discard = await screen.findByRole('alertdialog')
  fireEvent.click(within(discard).getByRole('button', { name: 'Discard changes' }))
  expect(changed).toHaveBeenLastCalledWith(incoming)
  expect(onClose).toHaveBeenCalledTimes(2)
})

it('removes a reverted field from the changes, with no prompt when nothing would be lost', () => {
  const { changed, onClose } = open()
  type(screen.getByRole('textbox'), 'Tablet')
  type(screen.getByRole('textbox'), 'App')
  expect(changed).toHaveBeenLastCalledWith([])
  expect(screen.queryByText('Changed')).toBeNull()
  fireEvent.click(button('Close settings'))
  expect(onClose).toHaveBeenCalledOnce()
})

it('keeps earlier chart edits in order when bringing back an agent that moved twice', () => {
  const incoming: OrgChange[] = [{ kind: 'moveAgent', id: 'writer', unit: 'empty' }, { kind: 'takeOut', id: 'writer' }]
  const { changed } = open('app', incoming)
  fireEvent.click(tab('Agents'))
  fireEvent.click(pick('Add an agent').getByText('Writer'))
  expect(changed).toHaveBeenLastCalledWith([...incoming, { kind: 'moveAgent', id: 'writer', unit: 'app' }])
  fireEvent.click(button('Undo adding Writer'))
  expect(changed).toHaveBeenLastCalledWith(incoming)
})
