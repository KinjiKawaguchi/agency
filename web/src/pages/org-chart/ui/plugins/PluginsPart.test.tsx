import { cleanup, screen, waitFor, within } from '@testing-library/react'
import sample from '../../../../../../testdata/plugins.sample.json' with { type: 'json' }
import { createApiClient } from '@/api/client'
import { renderApp } from '@/test/render'
import { createTestNode } from '@/test/testDevice'

const [own] = sample.unit.panels
const open = (unit: string, options: Parameters<typeof createTestNode>[0] = {}, locale: 'en' | 'ja' = 'en') => {
  const node = createTestNode({ chart: 'sample', now: new Date('2026-11-24T12:00:00Z'), plugins: 'sample', unitPanels: 'sample', ...options })
  return renderApp({ path: `/org/acme/${unit}?tab=goal`, locale, node, client: createApiClient((request) => node.handle(request)), enrolled: true })
}
const panel = async (name: string, index = 0) => within((await screen.findAllByRole('region', { name }, { timeout: 5000 }))[index] as HTMLElement)
const withState = (changes: Record<string, unknown>) => [{ ...own, ...changes }]

describe('a unit’s plugins on its page', () => {
  it('draw a plugin attached to the unit: its name, what it reads and how often, and the parts of its answer', async () => {
    open('app', { unitPanels: [own] })
    const uptime = await panel('Uptime')
    expect(uptime.getByRole('heading', { name: 'Uptime' })).toBeInTheDocument()
    expect(uptime.getByText('Plugin · Whether an address answers, and how fast · every hour')).toBeInTheDocument()
    expect(uptime.getByText('Answered 200 in 2.4 s')).toBeInTheDocument()
    expect(uptime.getByText('Rules to keep: Answers within.')).toBeInTheDocument()
  })

  it('say where a plugin of an upper unit is attached, and why its answer cannot be read when the node has none', async () => {
    open('app')
    const reference = await panel('Uptime', 1)
    expect(reference.getByText(/Attached to Product/)).toBeInTheDocument()
    expect(reference.getByText('Cannot be read: the plugin’s settings changed, so attach it again.')).toBeInTheDocument()
  })

  it('bar the body alone while the first read has not ended, and draw no figure of its own', async () => {
    open('app', { unitPanels: withState({ state: 'waiting', readAt: undefined, parts: undefined }) })
    const uptime = await panel('Uptime')
    expect(uptime.getByRole('heading', { name: 'Uptime' })).toBeInTheDocument()
    expect(uptime.queryByText(/Cannot be read/)).not.toBeInTheDocument()
    expect(uptime.queryByText('Answered 200 in 2.4 s')).not.toBeInTheDocument()
    await waitFor(() => expect(document.querySelector('.plugin-panel [aria-busy="true"]')).not.toBeNull())
  })

  it('draw the last good answer under the time it was read, and say it cannot be read now', async () => {
    open('app', { unitPanels: withState({ state: 'stale', readAt: '2026-11-24T09:30:00Z' }) })
    const uptime = await panel('Uptime')
    expect(uptime.getByText(/^This was read .+\. It cannot be read now\.$/)).toBeInTheDocument()
    expect(uptime.getByText(/Nov 24/)).toBeInTheDocument()
    expect(uptime.getByText('Answered 200 in 2.4 s')).toBeInTheDocument()
  })

  it('say a stale answer is not current when the node gave no time for it, and make none up', async () => {
    open('app', { unitPanels: withState({ state: 'stale', readAt: undefined }) })
    const uptime = await panel('Uptime')
    expect(uptime.getByText('This is the last answer that was read. It cannot be read now.')).toBeInTheDocument()
    expect(uptime.getByText('Answered 200 in 2.4 s')).toBeInTheDocument()
  })

  it.each([
    ['timedOut', 'Cannot be read: the plugin did not answer in time.'],
    ['failed', 'Cannot be read: the plugin could not read it.'],
    ['badAnswer', 'Cannot be read: the node did not take the plugin’s answer.'],
    ['keyMissing', 'Cannot be read: a key the plugin uses is not set on the node.'],
    ['settingsChanged', 'Cannot be read: the plugin’s settings changed, so attach it again.'],
  ])('say why a panel whose read ended as %s cannot be read, with no part of it', async (reason, words) => {
    open('app', { unitPanels: withState({ state: 'unreadable', reason, readAt: undefined }) })
    const uptime = await panel('Uptime')
    expect(uptime.getByText(words)).toBeInTheDocument()
    expect(uptime.queryByText('Answered 200 in 2.4 s')).not.toBeInTheDocument()
  })

  it('say only that it cannot be read for a reason the page does not know, or none', async () => {
    open('app', { unitPanels: [{ ...own, state: 'unreadable', reason: 'melted', parts: undefined }] })
    expect((await panel('Uptime')).getByText('Cannot be read')).toBeInTheDocument()
  })

  it('draw a state it does not know as one that cannot be read, never as current', async () => {
    open('app', { unitPanels: withState({ state: 'paused' }) })
    const uptime = await panel('Uptime')
    expect(uptime.getByText('Cannot be read')).toBeInTheDocument()
    expect(uptime.queryByText('Answered 200 in 2.4 s')).not.toBeInTheDocument()
  })

  it('draw an address in a plugin’s text as text, never as a link, and no mock', async () => {
    const parts = [
      { type: 'text', title: 'Status page', text: 'See https://status.example.com for more' },
      { type: 'mock', title: 'A page', html: '<p>hello</p>', fallback: 'A fallback' },
    ]
    open('app', { unitPanels: withState({ parts }) })
    const uptime = await panel('Uptime')
    expect(uptime.getByText('See https://status.example.com for more')).toBeInTheDocument()
    expect(uptime.queryByRole('link')).not.toBeInTheDocument()
    expect(uptime.queryByText('A page')).not.toBeInTheDocument()
  })

  it('give each cell of a table the header it answers to, so that a narrow screen can read "header: value"', async () => {
    const parts = [{ type: 'table', columns: ['Repository', 'Alerts', 'Updates'], rows: [['acme-py', 'off', '5 open']] }]
    open('app', { unitPanels: withState({ parts }) })
    const uptime = await panel('Uptime')
    expect(uptime.getByText('off')).toHaveAttribute('data-label', 'Alerts')
    expect(uptime.getByText('5 open')).toHaveAttribute('data-label', 'Updates')
  })

  it('draw the tone the node gave a text and a cell, and none where it gave none', async () => {
    const parts = [
      { type: 'text', text: '3 break a rule.', tone: 'warn' },
      { type: 'text', text: 'All is read.' },
      { type: 'table', columns: ['Repository', 'Alerts'], rows: [['acme-py', 'off'], ['acme-js', 'none']], tones: [{ row: 0, column: 1, tone: 'warn' }, { row: 1, column: 1, tone: 'good' }] },
    ]
    open('app', { unitPanels: withState({ parts }) })
    const uptime = await panel('Uptime')
    expect(uptime.getByText('3 break a rule.')).toHaveClass('is-warn')
    expect(uptime.getByText('All is read.')).not.toHaveClass('is-warn', 'is-good')
    expect(uptime.getByText('off')).toHaveClass('is-warn')
    expect(uptime.getByText('none')).toHaveClass('is-good')
    expect(uptime.getByText('acme-py').closest('th')).not.toHaveClass('is-warn')
  })

  it('offer 外す on a plugin attached to the unit and not on one of a unit above, and the add where a plugin can be attached', async () => {
    const attachable = { id: 'plain', label: 'Plain', reads: 'Reads plain', provider: 'node', isOn: true, keys: [], settings: [], rules: [], attachedTo: [] }
    open('app', { plugins: [attachable], unitPanels: sample.unit.panels })
    const [own, reference] = await Promise.all([panel('Uptime', 0), panel('Uptime', 1)])
    expect(own.getByRole('button', { name: 'Detach' })).toBeInTheDocument()
    expect(reference.queryByRole('button', { name: 'Detach' })).not.toBeInTheDocument()
    expect(await screen.findByRole('button', { name: 'Add a plugin' })).toBeInTheDocument()
  })

  it('offer 設定 on the unit’s own panel that gave its attachment back, and on no other', async () => {
    open('app', { unitPanels: sample.unit.panels })
    const [mine, reference] = await Promise.all([panel('Uptime', 0), panel('Uptime', 1)])
    expect(mine.getByRole('button', { name: 'Settings' })).toBeInTheDocument()
    expect(reference.queryByRole('button', { name: 'Settings' })).not.toBeInTheDocument()
  })

  it.each(['onBroken', 'limits'])('offer no 設定 on a panel that left out %s: a save would drop what it holds', async (member) => {
    open('app', { unitPanels: [{ ...own, [member]: undefined }] })
    const uptime = await panel('Uptime')
    expect(uptime.getByRole('button', { name: 'Detach' })).toBeInTheDocument()
    expect(uptime.queryByRole('button', { name: 'Settings' })).not.toBeInTheDocument()
  })

  it('stand under the targets, and before them when a rule is not kept', async () => {
    const order = () => [...document.querySelectorAll('.unit-goal > section')].map((part) => part.getAttribute('aria-label'))
    open('app', { unitPanels: withState({ rules: [] }) })
    await panel('Uptime')
    expect(order()).toEqual(['Targets', 'Plugins'])
    cleanup()
    open('app', { chart: 'goals', unitPanels: withState({ rules: [{ ...own?.rules[0], state: 'broken' }] }) })
    await panel('Uptime')
    await waitFor(() => expect(order()).toEqual(['Rules to keep', 'Plugins', 'Targets']))
  })

  it('offer no add where no plugin can be attached', async () => {
    open('app', { unitPanels: [own] })
    await panel('Uptime')
    expect(screen.queryByRole('button', { name: 'Add a plugin' })).not.toBeInTheDocument()
  })

  it('say it in Japanese', async () => {
    open('app', { unitPanels: [own] }, 'ja')
    const uptime = await panel('Uptime')
    expect(uptime.getByText('プラグイン · Whether an address answers, and how fast · 1 時間ごと')).toBeInTheDocument()
    expect(uptime.getByText('守る決まり: Answers within。')).toBeInTheDocument()
  })

  it('are not drawn by a node that does not list the capability', async () => {
    open('app', { plugins: undefined })
    expect(await screen.findByRole('heading', { name: 'This unit has no targets yet' }, { timeout: 5000 })).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Uptime' })).not.toBeInTheDocument()
  })

  it('are not drawn for a unit that has none', async () => {
    open('app', { unitPanels: [] })
    expect(await screen.findByRole('heading', { name: 'This unit has no targets yet' }, { timeout: 5000 })).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Uptime' })).not.toBeInTheDocument()
  })
})
