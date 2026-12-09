import { screen, waitFor, within } from '@testing-library/react'
import sample from '../../../../../testdata/plugins.sample.json' with { type: 'json' }
import { createApiClient } from '../../../api/client'
import { renderApp } from '../../../test/render'
import { createTestNode } from '../../../test/testDevice'

const NOW = new Date('2026-11-24T12:00:00Z')
const open = (unit: string, options: Parameters<typeof createTestNode>[0] = {}, locale: 'en' | 'ja' = 'en') => {
  // The sample chart lists no KPI, so a unit has no target and what it keeps to is the rules of its plugins.
  const node = createTestNode({ chart: 'sample', now: NOW, plugins: 'sample', unitPanels: 'sample', ...options })
  return renderApp({ path: `/org/acme/${unit}?tab=goal`, locale, node, client: createApiClient((request) => node.handle(request)), enrolled: true })
}
const rules = async (name = 'Rules to keep') => within(await screen.findByRole('region', { name }, { timeout: 5000 }))

describe('the rules of a unit’s plugins on its 目標 tab', () => {
  it('draw a unit with a plugin and no KPI as rules to keep, not as an empty tab', async () => {
    open('app')
    const section = await rules()
    expect(section.getByText('This unit’s goal is not to raise a number but to keep the rules of its plugins.')).toBeInTheDocument()
    expect(screen.queryByText('This unit has no targets yet')).not.toBeInTheDocument()
  })

  it('say where a broken rule stands with the figures the node gave', async () => {
    open('app')
    const rule = within((await (await rules()).findAllByText('Answers within'))[0]?.closest('li') as HTMLElement)
    expect(rule.getByText('Not kept')).toBeInTheDocument()
    expect(rule.getByText(/^Now 2\.4 s/)).toBeInTheDocument()
    expect(rule.getByText(/^Limit 2 s/)).toBeInTheDocument()
  })

  describe('the items that break a rule', () => {
    const [own] = sample.unit.panels
    const withBeyond = (state: string, beyond: unknown) => [{ ...own, rules: [{ ...own?.rules[0], state, beyond }] }]
    const names = { count: 12, items: ['repo-a', 'repo-b'] }

    it('are named under a broken rule, in the order the plugin gave them, and how many there are in all stands at the right end in place of the state word', async () => {
      open('app', { unitPanels: withBeyond('broken', names) })
      const rule = within((await (await rules()).findAllByText('Answers within'))[0]?.closest('li') as HTMLElement)
      expect(rule.getByText('Not kept: repo-a, repo-b')).toBeInTheDocument()
      expect(rule.getByText('12 in all')).toHaveClass('plugin-figure')
      expect(rule.getByText('12 in all').closest('.plugin-rule-state')).not.toBeNull()
      expect(rule.queryByText('Not kept')).not.toBeInTheDocument()
    })

    it('are told in Japanese with the Japanese comma', async () => {
      open('app', { unitPanels: withBeyond('broken', names) }, 'ja')
      const rule = within((await (await rules('守る決まり')).findAllByText('Answers within'))[0]?.closest('li') as HTMLElement)
      expect(rule.getByText('守れていない: repo-a、repo-b')).toBeInTheDocument()
      expect(rule.getByText('12 つ').closest('.plugin-rule-state')).not.toBeNull()
    })

    it('are not drawn for a rule the node does not say is broken, or when the plugin named none', async () => {
      open('app', { unitPanels: withBeyond('ok', names) })
      const kept = within((await (await rules()).findAllByText('Answers within'))[0]?.closest('li') as HTMLElement)
      expect(kept.queryByText(/repo-a/)).not.toBeInTheDocument()
    })

    it('are not drawn when there are no names, however many the count says', async () => {
      open('app', { unitPanels: withBeyond('broken', { count: 3, items: [] }) })
      const rule = within((await (await rules()).findAllByText('Answers within'))[0]?.closest('li') as HTMLElement)
      expect(rule.getByText('Not kept')).toBeInTheDocument()
      expect(rule.queryByText(/in all/)).not.toBeInTheDocument()
    })
  })

  it('never draw a rule that was not read as kept, and make up no measure for it', async () => {
    open('app')
    const section = await rules()
    const rule = within(section.getAllByText('Answers within')[1]?.closest('li') as HTMLElement)
    expect(rule.getByText('Not read')).toBeInTheDocument()
    expect(rule.queryByText('Kept')).not.toBeInTheDocument()
    expect(rule.queryByText(/Now/)).not.toBeInTheDocument()
    expect(rule.getByText(/Limit 5 s/)).toBeInTheDocument()
  })

  it('keep a number with its unit: each figure is one piece that the line does not break inside', async () => {
    open('app')
    const section = await rules()
    for (const figure of [/^Now 2\.4 s/, /^Limit 2 s/, /^Limit 5 s/]) expect(section.getByText(figure)).toHaveClass('plugin-figure')
  })

  it('name the unit a plugin of an upper unit is attached to', async () => {
    open('app')
    expect((await rules()).getByText(/Attached to Product/)).toBeInTheDocument()
  })

  it('draw nothing of them for a node that does not list the capability, and keep the empty tab’s words', async () => {
    open('app', { plugins: undefined })
    expect(await screen.findByText('This unit has no targets yet', {}, { timeout: 5000 })).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Rules to keep' })).not.toBeInTheDocument()
  })

  it('draw a unit whose plugins have no rule as the empty tab it is', async () => {
    const withoutRules = sample.unit.panels.map((panel) => ({ ...panel, rules: [] }))
    open('app', { unitPanels: withoutRules })
    expect(await screen.findByText('This unit has no targets yet', {}, { timeout: 5000 })).toBeInTheDocument()
    await waitFor(() => expect(screen.queryByRole('region', { name: 'Rules to keep' })).not.toBeInTheDocument())
  })

  it('say the four states in Japanese as the proposal has them', async () => {
    const states = ['ok', 'broken', 'off', 'unknown'].map((state, index) => ({ ...sample.unit.panels[0], rules: [{ rule: `r${index}`, label: `Rule ${index}`, kind: 'atMost', unit: 'count', state }] }))
    open('app', { unitPanels: states }, 'ja')
    const section = within(await screen.findByRole('region', { name: '守る決まり' }, { timeout: 5000 }))
    for (const word of ['守れています', '守れていません', '決めていません', '読めていません']) expect(section.getByText(word)).toBeInTheDocument()
  })
})
