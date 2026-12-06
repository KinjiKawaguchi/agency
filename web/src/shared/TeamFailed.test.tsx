import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { QueryClientProvider } from '@tanstack/react-query'
import { I18nProvider } from '../i18n'
import { ApiError } from '../api/client'
import { createQueryClient } from '../app/queryClient'
import { TEAM_KEY } from '../api/queries'
import { TeamFailed } from './TeamFailed'

function renderFailed(status: number) {
  const client = createQueryClient([0])
  render(
    <I18nProvider initial="en">
      <QueryClientProvider client={client}>
        <TeamFailed org="acme" team="site" failure={{ error: new ApiError('no such team', status), at: Date.now() }} />
      </QueryClientProvider>
    </I18nProvider>,
  )
  return client
}

describe('a team that could not be read', () => {
  it('says when the poll reads it again, for a failure that may pass', () => {
    renderFailed(503)
    expect(screen.getByText(/^Trying again in \d+ s\./)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Try again' })).toBeInTheDocument()
  })

  it('promises no time for a team the node said is not there, since the poll does not read it, and still reads it from its button', async () => {
    const client = renderFailed(404)
    expect(screen.getByText('Could not load this team: The node did not give the answer.')).toBeInTheDocument()
    expect(screen.queryByText(/Trying again/)).not.toBeInTheDocument()
    const invalidated: unknown[] = []
    const invalidate = client.invalidateQueries.bind(client)
    client.invalidateQueries = (filters) => {
      invalidated.push(filters?.queryKey)
      return invalidate(filters)
    }
    await userEvent.setup().click(screen.getByRole('button', { name: 'Try again' }))
    expect(invalidated).toEqual([[...TEAM_KEY, 'acme', 'site']])
  })
})
