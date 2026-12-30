import { useState } from 'react'
import { QueryClientProvider } from '@tanstack/react-query'
import { fireEvent, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createApiClient } from '@/api/client'
import type { Me } from '@/api/clientApi'
import { ApiProvider } from '@/api/context'
import { createQueryClient } from '@/api/queryClient'
import type { Team } from '@/api/teams'
import { sampleTeamView } from '@/api/teamview'
import { openItems, type DeskItem, type FailedAnswer, type StoppedRequests } from '@/entities/request'
import { I18nProvider } from '@/i18n'
import { OutboxProvider } from '@/outbox/OutboxProvider'
import { openMenu } from '@/test/inboxMenus'
import { NO_CONDITIONS } from '../../model/conditions'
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
    ],
  }],
  funding: [],
}

const title = 'Plant the herb garden'
const gardenRequest = { ...sampleTeamView.requests[0]!, title }
const garden: Team = {
  view: { ...sampleTeamView, team: 'garden', label: 'Garden', requests: [gardenRequest] },
  viewer: 'owner',
  source: { kind: 'local' },
  mine: new Set([gardenRequest.id]),
  waitingOnViewer: new Set(),
  relayedFor: new Map(),
  agentParties: new Map(),
  personParties: new Map(),
}

function renderList(items: readonly DeskItem[], stopped?: StoppedRequests) {
  const queryClient = createQueryClient([0, 0])
  queryClient.setQueryData(['org-chart', 'acme'], {
    units: [{ id: 'kitchen' }, { id: 'garden', parent: 'kitchen' }],
  })
  const api = createApiClient(async () => Response.json({ entries: [] }))
  const noop = () => undefined

  function List() {
    const [conditions, setConditions] = useState(NO_CONDITIONS)
    return (
      <InboxList
        me={me} items={items} stopped={stopped} selected={undefined} onSelect={noop}
        conditions={conditions} onConditionsChange={setConditions} onOrder={noop}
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
}

it('removes a child team from the real Inbox list after the child is unchecked', () => {
  renderList(openItems([garden]))
  const filter = openMenu('Filter')
  fireEvent.click(filter.getByRole('checkbox', { name: 'Kitchen' }))
  expect(filter.getByRole('checkbox', { name: 'Garden' })).toBeChecked()
  expect(screen.getByRole('option', { name: new RegExp(title) })).toBeInTheDocument()
  fireEvent.click(filter.getByRole('checkbox', { name: 'Garden' }))
  expect(filter.getByRole('checkbox', { name: 'Garden' })).not.toBeChecked()
  expect(screen.queryByRole('option', { name: new RegExp(title) })).toBeNull()
})

it('counts a visible failed answer when its title matches the Inbox search', async () => {
  const itemTitle = 'Database migration'
  const failed = {
    id: 'failed-answer-probe',
    itemKey: 'acme:garden:removed',
    itemTitle,
    org: 'acme',
    team: 'garden',
    kind: 'answer',
    phase: 'failed',
    text: 'Use PostgreSQL',
    createdAt: '2026-11-27T01:00:00Z',
  } as FailedAnswer

  renderList([], { rows: [], backed: new Map(), disclosures: [failed], isUnknown: false })
  const user = userEvent.setup()
  await user.type(screen.getByRole('searchbox', { name: 'Search requests' }), itemTitle)
  expect(await screen.findByText(itemTitle)).toBeInTheDocument()
  expect(screen.getByRole('heading', { name: 'Inbox' })).toHaveAttribute('aria-description', '1 waiting for you')
  expect(document.querySelector('.inbox-results')).toHaveTextContent('1 of 1 requests match.')
})
