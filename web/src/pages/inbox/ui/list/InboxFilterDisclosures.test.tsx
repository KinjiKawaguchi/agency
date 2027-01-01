import { useState } from 'react'
import { QueryClientProvider } from '@tanstack/react-query'
import { fireEvent, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import type { Me } from '@/api/clientApi'
import { ApiProvider } from '@/api/context'
import { createQueryClient } from '@/api/queryClient'
import { sampleTeamView } from '@/api/teamview'
import { openItems, type DeskItem, type FailedAnswer, type StoppedRequests } from '@/entities/request'
import { I18nProvider } from '@/i18n'
import { OutboxProvider } from '@/entities/outbox'
import { openMenu } from '@/test/inboxMenus'
import { teamOf } from '@/test/views'
import { NO_CONDITIONS, type Conditions } from '../../model/conditions'
import { controls } from './controls/controls'
import { InboxList } from './InboxList'
import { filterTree } from './narrow/menus'

beforeAll(() => Promise.all([controls.load(), filterTree.load()]))

const me: Me = {
  account: { id: 'viewer', label: 'Viewer', fingerprint: 'sample' },
  orgs: [{
    id: 'acme', label: 'Acme', isRoot: true,
    teams: [
      { id: 'kitchen', label: 'Kitchen', location: 'local', viewer: 'owner' },
      { id: 'garden', label: 'Garden', location: 'local', viewer: 'owner' },
      { id: 'workshop', label: 'Workshop', location: 'local', viewer: 'owner' },
    ],
  }],
  funding: [],
}

const requestTeam = (team: string, label: string, title: string) => {
  const request = { ...sampleTeamView.requests[0]!, id: `request-${team}`, title }
  return teamOf({ ...sampleTeamView, team, label, requests: [request] }, 'owner', [request.id])
}
const garden = requestTeam('garden', 'Garden', 'Plant the herb garden')
const kitchen = requestTeam('kitchen', 'Kitchen', 'Choose a new oven')
const workshop = requestTeam('workshop', 'Workshop', 'Repair the workbench')

function renderList(items: readonly DeskItem[], { stopped, initial = NO_CONDITIONS }: { stopped?: StoppedRequests; initial?: Conditions } = {}) {
  const queryClient = createQueryClient([0, 0])
  queryClient.setQueryData(['org-chart', 'acme'], {
    units: [{ id: 'kitchen' }, { id: 'garden', parent: 'kitchen' }, { id: 'workshop' }],
  })
  const api = createApiClient(async () => Response.json({ entries: [] }))
  const noop = () => undefined
  const changed = vi.fn<(next: Conditions) => void>()

  function List() {
    const [conditions, setConditions] = useState(initial)
    const choose = (next: Conditions) => {
      changed(next)
      setConditions(next)
    }
    return (
      <InboxList
        me={me} items={items} stopped={stopped} selected={undefined} onSelect={noop}
        conditions={conditions} onConditionsChange={choose} onOrder={noop}
        onStart={noop} isLoading={false} error={null} unreadTeams={[]} copies={[]}
        isSeen onRetry={noop}
      />
    )
  }

  render(
    <QueryClientProvider client={queryClient}>
      <ApiProvider client={api}>
        <I18nProvider initial="en">
          <OutboxProvider now={Date.now}>
            <List />
          </OutboxProvider>
        </I18nProvider>
      </ApiProvider>
    </QueryClientProvider>,
  )
  return changed
}

const failedAnswer = (itemTitle: string, itemKey = 'acme:garden:removed') => ({
  id: `failed-${itemTitle}`,
  itemKey,
  itemTitle,
  org: 'acme',
  team: 'garden',
  kind: 'answer',
  phase: 'failed',
  text: 'Use PostgreSQL',
  createdAt: '2026-11-27T01:00:00Z',
} as FailedAnswer)

it('removes a child team from the real Inbox list after the child is unchecked', () => {
  renderList(openItems([garden]))
  const filter = openMenu('Filter')
  fireEvent.click(filter.getByRole('checkbox', { name: 'Kitchen' }))
  expect(filter.getByRole('checkbox', { name: 'Garden' })).toBeChecked()
  expect(screen.getByRole('option', { name: /Plant the herb garden/ })).toBeInTheDocument()
  fireEvent.click(filter.getByRole('checkbox', { name: 'Garden' }))
  expect(filter.getByRole('checkbox', { name: 'Garden' })).not.toBeChecked()
  expect(screen.queryByRole('option', { name: /Plant the herb garden/ })).toBeNull()
})

it('checking only the parent stores its team and its child and shows both teams’ requests', () => {
  const changed = renderList(openItems([kitchen, garden, workshop]))
  expect(screen.getByRole('option', { name: /Repair the workbench/ })).toBeInTheDocument()
  const filter = openMenu('Filter')
  fireEvent.click(filter.getByRole('checkbox', { name: 'Kitchen' }))
  expect(changed.mock.calls).toEqual([[{ ...NO_CONDITIONS, places: ['acme/kitchen', 'acme/garden'] }]])
  expect(filter.getByRole('checkbox', { name: 'Kitchen' })).toBeChecked()
  expect(filter.getByRole('checkbox', { name: 'Garden' })).toBeChecked()
  expect(screen.getByRole('option', { name: /Choose a new oven/ })).toBeInTheDocument()
  expect(screen.getByRole('option', { name: /Plant the herb garden/ })).toBeInTheDocument()
  expect(screen.queryByRole('option', { name: /Repair the workbench/ })).toBeNull()
})

it('reads a legacy team key as the parent’s own team and shows the parent as partly checked', () => {
  const changed = renderList(openItems([kitchen, garden, workshop]), {
    initial: { ...NO_CONDITIONS, places: ['acme/kitchen'] },
  })
  const filter = openMenu('Filter (1)')
  expect(filter.getByRole('checkbox', { name: 'Kitchen' })).toBePartiallyChecked()
  expect(filter.getByRole('checkbox', { name: 'Garden' })).not.toBeChecked()
  expect(screen.getByRole('option', { name: /Choose a new oven/ })).toBeInTheDocument()
  expect(screen.queryByRole('option', { name: /Plant the herb garden/ })).toBeNull()
  expect(screen.queryByRole('option', { name: /Repair the workbench/ })).toBeNull()
  expect(changed).not.toHaveBeenCalled()
})

it('counts a visible failed answer when its title matches the Inbox search', async () => {
  const itemTitle = 'Database migration'
  const failed = failedAnswer(itemTitle)

  renderList([], { stopped: { rows: [], backed: new Map(), disclosures: [failed], isUnknown: false } })
  const user = userEvent.setup()
  await user.type(screen.getByRole('searchbox', { name: 'Search requests' }), itemTitle)
  expect(await screen.findByText(itemTitle)).toBeInTheDocument()
  expect(screen.getByRole('heading', { name: 'Inbox' })).toHaveAttribute('aria-description', '1 waiting for you')
  expect(document.querySelector('.inbox-results')).toHaveTextContent('1 of 1 requests match.')
})

it('counts every reply that could not be sent in one line, and leads from it to the first of them', async () => {
  const [item] = openItems([garden])
  const backed = new Map([[item!.key, failedAnswer('Plant the herb garden', item!.key)]])
  renderList(openItems([kitchen, garden]), { stopped: { rows: openItems([kitchen, garden]), backed, disclosures: [failedAnswer('Database migration'), failedAnswer('Old oven')], isUnknown: false } })
  expect(await screen.findByText('3 replies could not be sent')).toBeInTheDocument()
  await screen.findByText('Database migration')
  await userEvent.setup().click(screen.getByRole('button', { name: 'Show' }))
  expect(screen.getByRole('option', { name: /Plant the herb garden/ })).toHaveFocus()
})

it('leads to a reply whose request is gone, where it is the only one that could not be sent', async () => {
  renderList([], { stopped: { rows: [], backed: new Map(), disclosures: [failedAnswer('Database migration')], isUnknown: false } })
  const title = await screen.findByText('Database migration')
  await userEvent.setup().click(await screen.findByRole('button', { name: 'Show' }))
  expect(title.closest('summary')).toHaveFocus()
})
