import { screen, waitFor, within } from '@testing-library/react'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

const attachment = (unit: string, changes: Record<string, unknown>) => ({ unit, plugin: 'uptime', state: 'ok', broken: 0, unknown: 0, ...changes })
const open = (options: Parameters<typeof createTestNode>[0], locale: 'en' | 'ja' = 'en') => renderApp({ path: '/org', locale, node: createTestNode({ chart: 'sample', ...options }), enrolled: true })

/** The units whose row carries the mark, once the tree is drawn. */
async function markedUnits(label: string): Promise<string[]> {
  const tree = await screen.findByRole('group', { name: label })
  return [...tree.querySelectorAll<HTMLElement>('[data-unit]')].filter((row) => within(row).queryByRole('img', { name: /./ }) !== null && row.querySelector('.unit-mark') !== null).map((row) => row.dataset.unit ?? '')
}

describe('the mark of the units tree', () => {
  it('is on the units the node says are marked, and on no other', async () => {
    open({ plugins: 'sample', orgAttachments: 'sample' })
    await waitFor(async () => expect(await markedUnits('Tree of units')).toEqual(['app']))
    expect(screen.getByRole('img', { name: 'A rule is not kept' })).toHaveAttribute('title', 'A rule of a plugin is not kept')
  })

  it('is not drawn for broken rules the node did not mark, however many there are', async () => {
    open({ plugins: 'sample', orgAttachments: [attachment('app', { broken: 4 }), attachment('dev', { broken: 1, marked: false })] })
    await screen.findByRole('group', { name: 'Tree of units' })
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(await markedUnits('Tree of units')).toEqual([])
  })

  it('is drawn where the node says marked, whatever the counts say', async () => {
    open({ plugins: 'sample', orgAttachments: [attachment('web', { broken: 0, marked: true })] })
    await waitFor(async () => expect(await markedUnits('Tree of units')).toEqual(['web']))
  })

  it('is not drawn by a node that does not list the capability', async () => {
    open({ orgAttachments: 'sample' })
    await screen.findByRole('group', { name: 'Tree of units' })
    await new Promise((resolve) => setTimeout(resolve, 300))
    expect(await markedUnits('Tree of units')).toEqual([])
  })

  it('says its words in Japanese', async () => {
    open({ plugins: 'sample', orgAttachments: 'sample' }, 'ja')
    expect(await screen.findByRole('img', { name: '決まりを守れていません' })).toHaveAttribute('title', 'プラグインの決まりを守れていません')
  })
})
