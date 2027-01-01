import { render, screen } from '@testing-library/react'
import { QueryClientProvider } from '@tanstack/react-query'
import { createQueryClient } from '@/api/queryClient'
import { I18nProvider } from '@/i18n'
import type { ReplicaSource } from './replicaNotice'
import type { TroubledTeam } from './useTeamsUnread'
import { WorkUnread } from './WorkUnread'

const TRIED = '2026-12-06T09:00:00Z'
const READ = '2026-12-06T08:00:00Z'

const place = (team: string, label: string) => ({ org: 'acme', team, label })
const failed = (team: string, label: string, error = new Error('down')): TroubledTeam => ({ ...place(team, label), error })
const copy = (team: string, label: string, source: Partial<ReplicaSource> = {}): TroubledTeam => ({ ...place(team, label), source: { kind: 'replica', fetchedAt: READ, triedAt: TRIED, errorCode: 'couldNotReach', ...source } })

function show(teams: readonly TroubledTeam[]) {
  render(
    <QueryClientProvider client={createQueryClient([0, 0])}>
      <I18nProvider initial="en">
        <WorkUnread teams={teams} />
      </I18nProvider>
    </QueryClientProvider>,
  )
}

/** What stands behind the mark. */
const behind = () => document.querySelector('[data-slot="info-content"]')?.textContent ?? ''

describe('the one line about the teams whose work could not be read', () => {
  it('says of the work of a team that failed that it is not here, once, and not of a copy', () => {
    show([failed('app', 'App'), failed('web', 'Web')])
    expect(screen.getByRole('status').querySelector('[data-slot="info"]')?.textContent).toBe('2 teams could not be read')
    expect(behind().match(/The blocked work of a team that could not be read is not here\./g)).toHaveLength(1)
  })

  it('has nothing to say of missing work when every team is shown as a copy', () => {
    show([copy('app', 'App')])
    expect(screen.getByRole('status').querySelector('[data-slot="info"]')?.textContent).toBe('App could not be read')
    expect(behind()).not.toContain('is not here')
  })
})
