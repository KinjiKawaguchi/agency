import { render, screen } from '@testing-library/react'
import { I18nProvider } from '@/i18n'
import { Way, WhoFace, WhoName } from '..'

const draw = (part: React.ReactNode) => render(<I18nProvider initial="en">{part}</I18nProvider>).container

describe('the face of an agent or a person', () => {
  it('is the face alone where no state is given, with no mark and never the one for idle', () => {
    const drawn = draw(<WhoFace who={{ name: 'Lead', kind: 'agent' }} size="md" />)
    expect(drawn.firstElementChild).toHaveClass('face', 'agent', 'size-md')
    expect(drawn.children).toHaveLength(1)
    expect(screen.queryByRole('img')).toBeNull()
  })

  it('says neither agent nor human for one that is no person on the team', () => {
    const drawn = draw(<WhoFace who={{ name: 'Board', kind: undefined }} size="xs" />)
    expect(drawn.firstElementChild).toHaveClass('participant-face', 'size-xs')
    expect(drawn.querySelector('.face')).toBeNull()
  })

  it('has the mark of the state with its word, which the id names', () => {
    const drawn = draw(<WhoFace who={{ name: 'Lead', kind: 'agent' }} size="md" state="working" markId="mark" />)
    expect(drawn.querySelector('#mark')).toContainElement(screen.getByRole('img', { name: 'Working' }) as unknown as HTMLElement)
    expect(drawn.firstElementChild).not.toHaveClass('is-away')
  })

  it('is paler for one that is not running', () => {
    const drawn = draw(<WhoFace who={{ name: 'Lead', kind: 'agent' }} size="md" state="away" />)
    expect(drawn.firstElementChild).toHaveClass('is-away')
    expect(screen.getByRole('img', { name: 'Not running' })).toBeInTheDocument()
  })
})

describe('the name with the team', () => {
  it('has the team after the name', () => {
    expect(draw(<WhoName name="Lead" team="App" />)).toHaveTextContent('Lead App')
  })
})

describe('the place in the organization', () => {
  const textOf = (...way: string[]) => draw(<Way way={way} />).firstElementChild

  it('is the team alone where nothing is above it', () => {
    expect(textOf('App')?.textContent).toBe('App')
  })

  it('has up to three names whole', () => {
    expect(textOf('Product', 'Development', 'App')?.textContent).toBe('Product › Development›App')
  })

  it('leaves out the middle of a longer way, and keeps the whole of it in the title', () => {
    const way = textOf('Acme', 'Product', 'Development', 'App')
    expect(way?.textContent).toBe('Acme › … › Development›App')
    expect(way).toHaveAttribute('title', 'Acme › Product › Development › App')
  })
})
