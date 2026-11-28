import { screen, waitFor, within } from '@testing-library/react'
import { sampleTeamView, type TeamView } from '../api/teamview'
import { createApiClient } from '../api/client'
import { NOT_IN_IMAGE } from '../org/exportImage'
import { renderApp } from '../test/render'
import { createTestNode } from '../test/testDevice'

/** A list the node gives, with no team it could not read. */
const listOf = (agents: readonly object[]) => ({ agents, unavailable: [] })
const agent = (fields: { org?: string; team: string; talkWith: string; label: string; orgAgent?: string }) => ({ org: 'acme', teamLabel: fields.team, isAwaitingReply: false, ...fields })

/** The app team's view, with a `talkWith` on the participants named. */
const viewWith = (talkWith: Readonly<Record<string, string>>): TeamView => ({
  ...sampleTeamView,
  people: sampleTeamView.people.map((person) => (talkWith[person.id] === undefined ? person : { ...person, talkWith: talkWith[person.id] })),
})

beforeEach(() => window.localStorage.clear())

describe('"Talk to" on the org chart', () => {
  const chartNode = (list: object) => createTestNode({ chart: 'sample', conversations: true, conversationAnswers: { list } })
  const card = async (label: string): Promise<HTMLElement> => (await screen.findAllByText(label))[0]?.closest('li') as HTMLElement

  it('is on the card of an org agent the node lists, opens its conversation, and is left out of a downloaded chart', async () => {
    renderApp({ path: '/org', node: chartNode(listOf([agent({ team: 'app', talkWith: 'lead', label: 'App lead', orgAgent: 'app-lead' })])), enrolled: true })
    const link = await within(await card('App lead')).findByRole('link', { name: 'Talk to App lead' })
    expect(link).toHaveAttribute('href', '/talk/acme/app/lead')
    expect(link).toHaveTextContent('Talk to')
    expect(link).toHaveAttribute(NOT_IN_IMAGE)
  })

  it('is on no card the node does not list: another agent, a person, an agent of another org, and never as a disabled button', async () => {
    const list = listOf([agent({ team: 'app', talkWith: 'lead', label: 'App lead', orgAgent: 'app-lead' }), agent({ org: 'zed', team: 'ops', talkWith: 'dev', label: 'Dev', orgAgent: 'dev-lead' })])
    renderApp({ path: '/org', node: chartNode(list), enrolled: true })
    await within(await card('App lead')).findByRole('link', { name: 'Talk to App lead' })
    expect(within(await card('Development lead')).queryByText('Talk to')).not.toBeInTheDocument()
    expect(within(await card('Carol')).queryByText('Talk to')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Talk to/ })).not.toBeInTheDocument()
  })

  it('is on no card toward a node that does not offer conversations, which is not asked for the list', async () => {
    const node = createTestNode({ chart: 'sample' })
    const asked: string[] = []
    const client = createApiClient((request) => {
      asked.push(new URL(request.url, 'http://mock.local').pathname)
      return node.handle(request)
    })
    renderApp({ path: '/org', node, client, enrolled: true })
    await card('App lead')
    expect(screen.queryByText('Talk to')).not.toBeInTheDocument()
    expect(asked).not.toContain('/api/conversations')
  })
})

describe('"Talk to" on the people page', () => {
  const peopleNode = (view: TeamView, list: object) => createTestNode({ view, conversations: true, conversationAnswers: { list } })
  const card = async (label: string): Promise<HTMLElement> => (await screen.findByText(label, { selector: '.mate-name' })).closest('article') as HTMLElement

  it('is on a participant whose team gives it a talkWith the node lists, and opens its conversation', async () => {
    renderApp({ path: '/people', node: peopleNode(viewWith({ backend: 'swe-1' }), listOf([agent({ team: 'app', talkWith: 'swe-1', label: 'Backend' })])), enrolled: true })
    const link = await within(await card('Backend')).findByRole('link', { name: 'Talk to Backend' })
    expect(link).toHaveAttribute('href', '/talk/acme/app/swe-1')
  })

  it('is on none the node does not list, none whose view gives no talkWith, and none of a same talkWith in another team', async () => {
    const list = listOf([agent({ team: 'app', talkWith: 'swe-1', label: 'Backend' }), agent({ team: 'app', talkWith: 'docs-1', label: 'Docs' }), agent({ team: 'site', talkWith: 'fe', label: 'Frontend' })])
    renderApp({ path: '/people', node: peopleNode(viewWith({ backend: 'swe-1', frontend: 'fe' }), list), enrolled: true })
    await within(await card('Backend')).findByRole('link', { name: 'Talk to Backend' })
    expect(within(await card('Docs')).queryByText('Talk to')).not.toBeInTheDocument()
    expect(within(await card('Frontend')).queryByText('Talk to')).not.toBeInTheDocument()
    expect(within(await card('Lead')).queryByText('Talk to')).not.toBeInTheDocument()
  })

  it('says it in Japanese, by the glossary’s word', async () => {
    renderApp({ path: '/people', node: peopleNode(viewWith({ backend: 'swe-1' }), listOf([agent({ team: 'app', talkWith: 'swe-1', label: 'Backend' })])), enrolled: true, locale: 'ja' })
    const link = await within(await card('Backend')).findByRole('link', { name: 'Backendに話しかける' })
    await waitFor(() => expect(link).toHaveTextContent('話しかける'))
  })
})
