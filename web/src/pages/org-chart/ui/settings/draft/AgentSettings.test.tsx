import { useState } from 'react'
import { fireEvent, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeAll, beforeEach, expect, it, vi } from 'vitest'
import { I18nProvider } from '@/i18n'
import type { OrgChange } from '../../../model/draft'
import { ToastProvider } from '@/shared/Toasts'
import { partInfo } from '@/shared/partInfo'
import { playPopovers } from '@/test/popovers'
import AgentSettings from './AgentSettings'
import { agentExample } from './AgentSettings.stories'
import { at } from './TeamSettings.stories'

beforeAll(() => partInfo.load())
beforeEach(playPopovers)

function show(agent = 'lead', incoming: readonly OrgChange[] = [], locale: 'en' | 'ja' = 'en', base = agentExample(locale)) {
  const changed = vi.fn()
  const original = structuredClone(base)
  function Page() {
    const [changes, setChanges] = useState(incoming)
    return (
      <I18nProvider initial={locale}>
        <ToastProvider>
          <AgentSettings agent={agent} base={base} at={at} changes={changes}
            onChange={(next) => { setChanges(next); changed(next) }} />
        </ToastProvider>
      </I18nProvider>
    )
  }
  render(<Page />)
  return { changed, base, original }
}

const button = (name: string) => screen.getByRole('button', { name })
const job = () => screen.getByRole('textbox', { name: 'Job' })

it('shows all four signed values with an approval explanation and offers only the job for editing', async () => {
  const { changed } = show()
  expect(screen.getByText('Claude Code')).toBeVisible()
  expect(screen.getByText('example-v2')).toBeVisible()
  expect(screen.getByText('High')).toBeVisible()
  expect(screen.getByText('Assign tasks to the team and review the changes.')).toBeVisible()
  for (const field of ['Product', 'Model', 'Reasoning effort', 'Instructions']) {
    const name = 'About “' + field + '”'
    fireEvent.click(button(name))
    const box = await screen.findByRole('dialog', { name })
    expect(box.textContent).toBe('Changes require approval in the app.')
  }
  expect(screen.getAllByRole('button')).toHaveLength(6)
  expect(screen.queryByRole('combobox')).toBeNull()
  expect(changed).not.toHaveBeenCalled()
})

it('says when a change takes effect and uses the app approval wording in Japanese', async () => {
  show('lead', [], 'ja')
  expect(screen.getByRole('region', { name: '設定' })).toBeVisible()
  expect(screen.getByText('Claude Code')).toBeVisible()
  expect(screen.getByText('高')).toBeVisible()
  fireEvent.click(button('「設定」について'))
  expect(await screen.findByRole('dialog', { name: '「設定」について' })).toHaveTextContent('変更は、承認したあと、エージェントが次に起動したときから使われます。')
  for (const field of ['製品', 'モデル', '推論の強さ', '指示書']) {
    fireEvent.click(button('「' + field + '」について'))
    expect(screen.getByRole('dialog', { name: '「' + field + '」について' }).textContent).toBe('変更には、アプリでの承認が必要です。')
  }
})

it('says the node chooses each omitted setting and offers no default product or instructions', () => {
  show('builder')
  expect(screen.getAllByText('Set by the team’s node')).toHaveLength(5)
  expect(screen.queryByText('Claude Code')).toBeNull()
})

for (const locale of ['en', 'ja'] as const) {
  it.each([
    ['codex', 'Codex', 'low', 'Low', '低'],
    ['claude-code', 'Claude Code', 'medium', 'Medium', '中'],
    ['codex', 'Codex', 'high', 'High', '高'],
    ['other-product', 'other-product', 'unrecognized', 'unrecognized', 'unrecognized'],
    ['constructor', 'constructor', 'unlisted', 'unlisted', 'unlisted'],
    ['other-product', 'other-product', 'constructor', 'constructor', 'constructor'],
  ])('shows %s as %s and effort %s in ' + locale, (product, name, effort, en, ja) => {
    const base = agentExample(locale)
    const runsOn = { product, effort }
    const agents = [{ id: 'lead', label: 'Lead', runsOn }]
    show('lead', [], locale, { ...base, definition: { ...base.definition, agents } })
    expect(screen.getByText(name)).toBeVisible()
    expect(screen.getByText(locale === 'ja' ? ja : en)).toBeVisible()
    expect(runsOn).toEqual({ product, effort })
  })
}

it('keeps the product when model and effort are omitted and displays instructions as text', () => {
  const base = agentExample('en')
  const agents = [{ id: 'lead', label: 'Lead', runsOn: { product: 'example' }, brief: '<b>Check</b>\nThen report.' }]
  show('lead', [], 'en', { ...base, definition: { ...base.definition, agents } })
  expect(screen.getByText('example')).toBeVisible()
  expect(screen.getAllByText('Set by the team’s node')).toHaveLength(3)
  expect(screen.getByText('<b>Check</b> Then report.')).toBeVisible()
})

it('replaces a job in the shared draft and restores the base on undo without changing another edit', async () => {
  const user = userEvent.setup()
  const rename: OrgChange = { kind: 'renameTeam', id: 'app', label: 'Mobile' }
  const { base, original, changed } = show('lead', [rename])
  await user.click(button('Change job'))
  await user.clear(job())
  await user.type(job(), 'Review{Enter}')
  expect(button('Change job')).toHaveFocus()
  expect(changed).toHaveBeenLastCalledWith([rename, { kind: 'setAgentJob', id: 'lead', job: 'Review' }])
  expect(screen.getByText('Changed')).toBeVisible()
  expect(window.dispatchEvent(new Event('beforeunload', { cancelable: true }))).toBe(false)
  await user.click(button('Change job'))
  await user.clear(job())
  await user.tab()
  expect(changed).toHaveBeenLastCalledWith([rename, { kind: 'setAgentJob', id: 'lead' }])
  await user.click(button('Undo'))
  expect(changed).toHaveBeenLastCalledWith([rename])
  expect(screen.getByText('Technical lead')).toBeVisible()
  expect(base).toEqual(original)
})

it('preserves a signed job with surrounding spaces when leaving the field without typing', async () => {
  const user = userEvent.setup()
  const base = agentExample('en')
  const agents = [{ id: 'lead', label: 'Lead', job: '  Review  ' }]
  const { changed } = show('lead', [], 'en', { ...base, definition: { ...base.definition, agents } })
  await user.click(button('Change job'))
  expect(job()).toHaveValue('  Review  ')
  await user.tab()
  expect(changed).not.toHaveBeenCalled()
  expect(screen.queryByText('Changed')).toBeNull()
})

it('keeps invalid input out of the draft and cancels with Escape', async () => {
  const user = userEvent.setup()
  const { changed } = show()
  await user.click(button('Change job'))
  for (const value of [' ', 'x'.repeat(81), 'a\u202eb']) {
    fireEvent.change(job(), { target: { value } })
    await user.keyboard('{Enter}')
    expect(screen.getByRole('alert')).toBeVisible()
    expect(window.dispatchEvent(new Event('beforeunload', { cancelable: true }))).toBe(false)
  }
  await user.keyboard('{Escape}')
  expect(window.dispatchEvent(new Event('beforeunload', { cancelable: true }))).toBe(true)
  expect(button('Change job')).toHaveFocus()
  expect(changed).not.toHaveBeenCalled()
})

it('keeps an added agent and takes back just its job when the original words are typed', async () => {
  const user = userEvent.setup()
  const added: OrgChange = { kind: 'addAgent', id: 'tester', unit: 'app', label: 'Tester', job: 'Test' }
  const { changed } = show('tester', [added, { kind: 'setAgentJob', id: 'tester', job: 'Check' }])
  await user.click(button('Change job'))
  await user.clear(job())
  await user.type(job(), 'Test{Enter}')
  expect(changed).toHaveBeenLastCalledWith([added])
  expect(screen.queryByText('Changed')).toBeNull()
})

it('does not offer settings for an entry outside this draft', () => {
  show('missing')
  expect(screen.queryByRole('region', { name: 'Settings' })).toBeNull()
})
