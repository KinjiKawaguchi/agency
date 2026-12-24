import { act, waitFor } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { renderApp } from '../test/render'

const ITEM = 'acme:app:kept'
const addressOf = (history: { location: { search: string } }) => new URLSearchParams(history.location.search)

describe('an old address that narrows the desk to one team', () => {
  it('drops the team from the address and keeps the rest, in the same history entry', async () => {
    const { history } = renderApp({ path: `/desk?team=acme%2Fapp&item=${ITEM}` })

    await waitFor(() => expect(addressOf(history).has('team')).toBe(false))

    expect(history.location.pathname).toBe('/desk')
    expect(history.location.search).toContain('item=')
    expect(history.length).toBe(1)
  })

  it('is dropped also when it is named while the desk is open', async () => {
    const { history, findByRole } = renderApp({ path: `/desk?item=${ITEM}` })
    await findByRole('navigation')

    act(() => history.push(`/desk?team=acme%2Fapp&item=${ITEM}`))

    await waitFor(() => expect(addressOf(history).has('team')).toBe(false))
    expect(history.location.search).toContain('item=')
  })

  it('leaves the entry of a desk that names no team as it was, with what the entry carries', async () => {
    const { history, findByRole, findByText } = renderApp({ path: '/org' })
    await findByRole('navigation')

    act(() => history.push(`/desk?item=${ITEM}`, { kept: 'by the entry' }))
    await findByText('Add a second frontend agent')

    expect((history.location.state as unknown as Record<string, unknown>).kept).toBe('by the entry')
  })
})
