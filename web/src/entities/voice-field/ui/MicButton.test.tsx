import { fireEvent, render, screen } from '@testing-library/react'
import { MicButton } from './MicButton'

describe('the microphone of a field', () => {
  it('is the same button when it listens and when it does not, and says which', () => {
    const onPress = vi.fn()
    const { rerender } = render(<MicButton state="idle" label="Voice input" onPress={onPress} />)
    const button = screen.getByRole('button', { name: 'Voice input' })
    button.focus()
    expect(button).toHaveAttribute('aria-pressed', 'false')
    expect(document.querySelector('.voice-bars')).toBeNull()
    fireEvent.click(button)
    expect(onPress).toHaveBeenCalledTimes(1)
    rerender(<MicButton state="listening" label="Stop" onPress={onPress} />)
    expect(screen.getByRole('button', { name: 'Stop' })).toBe(button)
    expect(button).toHaveFocus()
    expect(button).toHaveAttribute('aria-pressed', 'true')
    expect(button).toHaveClass('is-listening')
    expect(document.querySelector('.voice-bars')).toHaveAttribute('aria-hidden', 'true')
  })

  it('takes no press while the browser is still starting, says so, and keeps the focus', () => {
    const onPress = vi.fn()
    const { rerender } = render(<MicButton state="idle" label="Voice input" onPress={onPress} />)
    const button = screen.getByRole('button', { name: 'Voice input' })
    expect(button).toHaveAttribute('aria-disabled', 'false')
    button.focus()
    rerender(<MicButton state="starting" label="Voice input" onPress={onPress} />)
    expect(button).toHaveAttribute('aria-disabled', 'true')
    // A browser takes the focus off a button that is `disabled`, at its next drawing.
    expect(button).toBeEnabled()
    expect(button).toHaveFocus()
    fireEvent.click(button)
    expect(onPress).not.toHaveBeenCalled()
  })
})
