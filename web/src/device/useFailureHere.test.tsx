import { act, render, screen } from '@testing-library/react'
import { ToastProvider } from '../shared/Toasts'
import { useFailureHere } from './useFailureHere'

let say: (failure: string | undefined) => void

function Row() {
  const [failure, sayFailure] = useFailureHere()
  say = sayFailure
  return failure === undefined ? null : <p role="alert">{failure}</p>
}

const show = () => {
  const page = (isListed: boolean) => <ToastProvider>{isListed ? <Row /> : null}</ToastProvider>
  const { rerender } = render(page(true))
  return { unlist: () => rerender(page(false)) }
}

describe('useFailureHere', () => {
  it('says the failure in its place, and nowhere else', () => {
    show()
    act(() => say('It was refused.'))
    expect(screen.getByRole('alert')).toHaveTextContent('It was refused.')
    expect(screen.getAllByText('It was refused.')).toHaveLength(1)
  })

  it('says it as a notice when its place goes while it stands there', () => {
    const { unlist } = show()
    act(() => say('It was refused.'))
    unlist()
    expect(screen.getByText('It was refused.')).toHaveClass('toast', 'error')
  })

  it('says it as a notice when its place was gone before', () => {
    const { unlist } = show()
    unlist()
    act(() => say('It was refused.'))
    expect(screen.getByText('It was refused.')).toHaveClass('toast', 'error')
  })

  it('says nothing more of a failure that was left behind', () => {
    const { unlist } = show()
    act(() => say('It was refused.'))
    act(() => say(undefined))
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    unlist()
    act(() => say(undefined))
    expect(screen.getByRole('status')).toBeEmptyDOMElement()
  })
})
