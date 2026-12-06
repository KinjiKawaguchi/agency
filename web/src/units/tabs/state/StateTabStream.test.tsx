import { screen } from '@testing-library/react'
import type { StreamSnapshot } from '../../../activity/stream'
import { renderApp } from '../../../test/render'
import { createTestNode } from '../../../test/testDevice'

// The stream of the unit's teams is the live page's own; here its answer is changed, to see what the tab makes of each part of it.
let change: ((teams: readonly string[]) => Partial<StreamSnapshot>) | undefined
vi.mock('../../../activity/useActivityStream', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../../activity/useActivityStream')>()
  return {
    useActivityStream: (teams: Parameters<typeof actual.useActivityStream>[0]) => {
      const real = actual.useActivityStream(teams)
      return change === undefined ? real : { ...real, events: [], ...change(teams.map((team) => `${team.org}/${team.team}`)) }
    },
  }
})

const open = () => renderApp({ path: '/org/acme/app?tab=state', node: createTestNode({ chart: 'sample', activity: true }), enrolled: true })
const unreadNote = () => screen.findByText(/cannot be read yet\.$/)
afterEach(() => {
  change = undefined
})

describe('what the 状態 tab makes of the stream of its teams', () => {
  it('says which teams could not be read when a feed is failing', async () => {
    change = (teams) => ({ failing: teams.slice(0, 1), pending: [], unreported: [], neverRead: [] })
    open()
    expect(await unreadNote()).toBeInTheDocument()
    expect(screen.queryByText('Nothing has happened in this unit yet.')).not.toBeInTheDocument()
  })

  it('says which teams could not be read when a node reports no activity', async () => {
    change = (teams) => ({ unreported: teams.slice(0, 1), pending: [], failing: [], neverRead: [] })
    open()
    expect(await unreadNote()).toBeInTheDocument()
    expect(screen.queryByText('Nothing has happened in this unit yet.')).not.toBeInTheDocument()
  })

  it('says which teams could not be read when a feed was never read', async () => {
    change = (teams) => ({ neverRead: teams.slice(0, 1), pending: [], failing: [], unreported: [] })
    open()
    expect(await unreadNote()).toBeInTheDocument()
    expect(screen.queryByText('Nothing has happened in this unit yet.')).not.toBeInTheDocument()
  })

  it('does not say that nothing has happened while a feed has not been read yet', async () => {
    change = (teams) => ({ pending: teams, failing: [], unreported: [], neverRead: [] })
    open()
    await screen.findByText('What happened')
    expect(screen.queryByText('Nothing has happened in this unit yet.')).not.toBeInTheDocument()
  })
})
