import { QueryClient, QueryClientProvider, useQuery } from '@tanstack/react-query'
import { render, screen, waitFor } from '@testing-library/react'
import { failureText } from './failure'
import { I18nProvider, useI18n } from '../i18n'

function Read() {
  const { t } = useI18n()
  const read = useQuery({
    queryKey: ['cancelled-read'],
    queryFn: ({ signal }) => new Promise<string>((_, reject) => signal.addEventListener('abort', () => reject(new DOMException('The operation was aborted.', 'AbortError')))),
    retry: false,
  })
  return read.error === null ? <p>{read.fetchStatus}</p> : <p role="alert">{failureText(t, read.error)}</p>
}

describe('a call the page cancelled itself', () => {
  it('is not drawn as a failure: no sentence about the node is shown for it', async () => {
    const client = new QueryClient()
    render(<I18nProvider initial="en"><QueryClientProvider client={client}><Read /></QueryClientProvider></I18nProvider>)
    expect(await screen.findByText('fetching')).toBeInTheDocument()
    await client.cancelQueries({ queryKey: ['cancelled-read'] })
    await waitFor(() => expect(screen.queryByText('fetching')).not.toBeInTheDocument())
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(document.body.textContent).not.toMatch(/node/)
  })
})
