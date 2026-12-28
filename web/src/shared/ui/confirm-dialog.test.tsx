import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { ComponentProps } from 'react'
import { buttonVariants } from './button'
import { ConfirmDialog } from './confirm-dialog'

type Asked = Partial<Pick<ComponentProps<typeof ConfirmDialog>, 'isPending' | 'canConfirm' | 'problem' | 'choice' | 'look' | 'isConfirmFirst' | 'isLeftOutside'>>

const show = ({ isPending = false, ...asked }: Asked = {}) => {
  const onClose = vi.fn()
  const onConfirm = vi.fn()
  const dialog = (isOpen: boolean) => (
    <ConfirmDialog isOpen={isOpen} onClose={onClose} title="Remove this phone?" words={{ confirm: 'Remove', cancel: 'Cancel', pending: 'Removing' }} onConfirm={onConfirm} isPending={isPending} {...asked}>
      It can no longer sign.
    </ConfirmDialog>
  )
  const { rerender } = render(dialog(true))
  return { onClose, onConfirm, close: () => rerender(dialog(false)) }
}

describe('the confirmation', () => {
  it('says what it asks and what happens then, and starts on the button that changes nothing', async () => {
    show()
    const dialog = await screen.findByRole('alertdialog', { name: 'Remove this phone?' })
    expect(dialog).toHaveAccessibleDescription('It can no longer sign.')
    await waitFor(() => expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus())
  })

  it('confirms, and closes on Cancel and on Escape', async () => {
    const { onClose, onConfirm } = show()
    await userEvent.click(await screen.findByRole('button', { name: 'Remove' }))
    expect(onConfirm).toHaveBeenCalledOnce()
    expect(onClose).not.toHaveBeenCalled()
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    await userEvent.keyboard('{Escape}')
    expect(onClose).toHaveBeenCalledTimes(2)
  })

  it('cannot be confirmed twice or closed while it is carried out', async () => {
    const { onClose, onConfirm } = show({ isPending: true })
    const confirm = await screen.findByRole('button', { name: 'Remove' })
    expect(confirm).toHaveAttribute('aria-busy', 'true')
    expect(screen.getByRole('status')).toHaveTextContent('Removing')
    await userEvent.click(confirm)
    await userEvent.keyboard('{Escape}')
    expect(onConfirm).not.toHaveBeenCalled()
    expect(onClose).not.toHaveBeenCalled()
  })

  it('can be left, not confirmed, until all it says has been read', async () => {
    const { onClose, onConfirm } = show({ canConfirm: false })
    expect(await screen.findByRole('button', { name: 'Remove' })).toBeDisabled()
    await userEvent.click(screen.getByRole('button', { name: 'Remove' }))
    expect(onConfirm).not.toHaveBeenCalled()
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(onClose).toHaveBeenCalledOnce()
  })

  it('says why it failed, and can be confirmed again', async () => {
    const { onConfirm } = show({ problem: 'The node did not answer.' })
    expect(await screen.findByRole('alert')).toHaveTextContent('The node did not answer.')
    await userEvent.click(screen.getByRole('button', { name: 'Remove' }))
    expect(onConfirm).toHaveBeenCalledOnce()
  })

  it('starts on the button that confirms where the caller says so, and shows what can be chosen with it', async () => {
    const { onConfirm } = show({ isConfirmFirst: true, choice: <label><input type="checkbox" />Do not ask again</label> })
    await waitFor(() => expect(screen.getByRole('button', { name: 'Remove' })).toHaveFocus())
    expect(screen.getByRole('checkbox', { name: 'Do not ask again' })).toBeInTheDocument()
    await userEvent.keyboard('{Enter}')
    expect(onConfirm).toHaveBeenCalledOnce()
  })

  it('confirms with a red button, unless the caller asks about something that takes nothing away', async () => {
    show()
    expect(await screen.findByRole('button', { name: 'Remove' })).toHaveClass('bg-destructive')
    cleanup()
    show({ look: 'default' })
    expect(await screen.findByRole('button', { name: 'Remove' })).not.toHaveClass('bg-destructive')
  })

  it.each([
    ['Cancel', 'default', 'ghost'],
    ['Remove', 'default', 'default'],
    ['Remove', 'destructive', 'destructive'],
  ] as const)('draws %s (%s) as the button of the other pages is drawn', async (name, look, variant) => {
    show({ look })
    const classes = (await screen.findByRole('button', { name })).className.split(' ')
    expect(classes.toSorted()).toEqual(buttonVariants({ variant }).split(' ').toSorted())
  })

  it('stays at a press outside it, unless the caller says that such a press leaves it', async () => {
    const stays = show()
    await screen.findByRole('alertdialog')
    fireEvent.mouseDown(document.body)
    expect(stays.onClose).not.toHaveBeenCalled()
    cleanup()
    const leaves = show({ isLeftOutside: true })
    fireEvent.mouseDown(await screen.findByText('It can no longer sign.'))
    expect(leaves.onClose).not.toHaveBeenCalled()
    fireEvent.mouseDown(document.body)
    expect(leaves.onClose).toHaveBeenCalledOnce()
  })

  it('is gone when it is closed', async () => {
    const { close } = show()
    await screen.findByRole('alertdialog')
    close()
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull())
  })
})
