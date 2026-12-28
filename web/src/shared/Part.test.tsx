import { render, screen, within } from '@testing-library/react'
import { Nothing, Part } from './Part'

describe('a part of a page', () => {
  it('is a region named by its title, whose heading is the title alone', () => {
    render(
      <Part title="Permissions" icon="shield" beside={<span>3</span>} end={<button type="button">Change</button>}>
        <p>Decides: None</p>
      </Part>,
    )
    const part = screen.getByRole('region', { name: 'Permissions' })
    expect(within(part).getByRole('heading', { level: 3, name: 'Permissions' })).toBeInTheDocument()
    expect(within(part).getByRole('button', { name: 'Change' }).closest('.part-end')).not.toBeNull()
    expect(within(part).getByText('Decides: None')).toBeInTheDocument()
  })

  it('draws no end of the line where nothing is given for it', () => {
    const { container } = render(<Part title="Permissions" icon="shield">x</Part>)
    expect(container.querySelector('.part-end')).toBeNull()
  })

  it('says in words that there is nothing, beside an icon that is hidden from a screen reader', () => {
    const { container } = render(<Nothing icon="tasks">No tasks.</Nothing>)
    expect(screen.getByText('No tasks.')).toBeInTheDocument()
    expect(container.querySelector('.icon')).toHaveAttribute('aria-hidden', 'true')
  })
})
