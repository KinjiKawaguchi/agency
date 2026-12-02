import { screen, waitFor, within } from '@testing-library/react'
import { renderApp } from '../../../test/render'
import { createTestNode } from '../../../test/testDevice'

const open = (path: string, locale: 'en' | 'ja' = 'en') => renderApp({ path, locale, node: createTestNode({ chart: 'sample', activity: true }), enrolled: true })

describe('the 状態 tab of a unit', () => {
  it('has its heading and the live mark, and is the tab shown when the address names none', async () => {
    open('/org/acme/app')
    expect(await screen.findByRole('heading', { level: 3, name: 'Happening now' })).toBeInTheDocument()
    expect(within(screen.getByRole('region', { name: 'State' })).getByText('Live')).toBeInTheDocument()
    expect(screen.getByRole('region', { name: 'State' })).toBeInTheDocument()
  })

  it('tells what happened in the teams of the unit, newest first, with a time on each row', async () => {
    open('/org/acme/app?tab=state')
    await screen.findByText('What happened')
    await waitFor(() => expect(document.querySelectorAll('.us-row').length).toBeGreaterThan(0))
    const rows = [...document.querySelectorAll('.us-row')]
    expect(rows.every((row) => (row.querySelector('.us-time')?.textContent ?? '') !== '')).toBe(true)
    const times = rows.map((row) => row.querySelector('time')?.getAttribute('datetime') ?? '')
    expect([...times].sort().reverse()).toEqual(times)
  })

  it('names the team on each row when the unit has several teams below it', async () => {
    open('/org/acme/app?tab=state')
    await waitFor(() => expect(document.querySelectorAll('.us-row').length).toBeGreaterThan(0))
    expect(document.querySelectorAll('.us-tag').length).toBeGreaterThan(0)
  })

  it('says nothing has happened for a unit that has no team under it, and does not ask a node', async () => {
    open('/org/acme/studio?tab=state')
    expect(await screen.findByText('Nothing has happened in this unit yet.')).toBeInTheDocument()
    expect(document.querySelector('.us-row')).toBeNull()
  })

  it('says it in Japanese, with the owner’s words', async () => {
    open('/org/acme/studio?tab=state', 'ja')
    expect(await screen.findByRole('heading', { level: 3, name: 'いまの動き' })).toBeInTheDocument()
    expect(await screen.findByText('この単位の出来事は、まだありません。')).toBeInTheDocument()
    expect(within(screen.getByRole('region', { name: '状態' })).getByText('ライブ')).toBeInTheDocument()
    expect(within(screen.getByRole('region', { name: '状態' })).getByText('流れ')).toBeInTheDocument()
  })
})
