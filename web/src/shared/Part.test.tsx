import { render, screen, within } from '@testing-library/react'
import { I18nProvider } from '../i18n'
import { Nothing, Part } from './Part'
import { partInfo } from './partInfo'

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

  it('tells what it means behind a mark that is named after it, and has no mark where nothing is told', async () => {
    await partInfo.load()
    render(
      <I18nProvider initial="en">
        <Part title="Targets" icon="target" about="A value to reach by a date.">x</Part>
        <Part title="Budget" icon="budget">x</Part>
      </I18nProvider>,
    )
    const targets = within(screen.getByRole('region', { name: 'Targets' }))
    const mark = targets.getByRole('button', { name: 'About “Targets”' })
    expect(document.getElementById(mark.getAttribute('aria-controls') ?? '')).toHaveTextContent('A value to reach by a date.')
    expect(targets.getByRole('heading', { level: 3 })).toHaveTextContent(/^Targets$/)
    expect(within(screen.getByRole('region', { name: 'Budget' })).queryByRole('button')).toBeNull()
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
