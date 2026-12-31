import { render, screen, waitFor } from '@testing-library/react'
import { I18nProvider } from '@/i18n'
import { InboxSection } from './InboxSection'

const failed = vi.hoisted(() => vi.fn())
vi.mock('./ConfirmPicture', () => {
  failed()
  throw new Error('the picture did not arrive')
})

it('says in words what the picture of the confirmation shows when it cannot be loaded, and still when it is asked although it is off', async () => {
  render(
    <I18nProvider initial="en">
      <InboxSection />
    </I18nProvider>,
  )
  await waitFor(() => expect(failed).toHaveBeenCalled())
  const about = await screen.findByRole('dialog', { hidden: true })
  await waitFor(() => expect(about).toHaveTextContent(/^When it is on, pressing Decide shows a confirmation, .* After you have read a changed explanation, it is asked even when this is off\.$/))
})
