import { render, waitFor } from '@testing-library/react'
import { I18nProvider } from '@/i18n'
import { LoadedPicture } from './LoadedPicture'

const failed = vi.hoisted(() => vi.fn())
vi.mock('./ApprovingPicture', () => {
  failed()
  throw new Error('the picture did not arrive')
})

it('leaves the picture out when it cannot be loaded, and takes away the place it held', async () => {
  const { container } = render(
    <I18nProvider initial="en">
      <p>Compare the codes</p>
      <LoadedPicture asks={{ shape: 'browser' }} agrees={{ name: 'Phone', shape: 'phone' }} />
    </I18nProvider>,
  )
  expect(container.querySelector('.signers-picture')).not.toBeNull()
  await waitFor(() => expect(container.querySelector('.signers-picture')).toBeNull())
  expect(failed).toHaveBeenCalled()
  expect(container).toHaveTextContent(/^Compare the codes$/)
})
