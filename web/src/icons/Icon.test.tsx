import { act, render, screen } from '@testing-library/react'
import { I18nProvider } from '../i18n'
import { outsideTheRules } from '../test/drawingRules'
import type { Locale } from '../i18n/locale'
import { en } from '../i18n/en'
import { ja } from '../i18n/ja'
import { Icon } from './Icon'
import { IconButton } from './IconButton'
import { IconSprite } from './IconSprite'
import { fetchPageIcons } from './pageIcons'
import { ICON_NAMES, STATE_KINDS } from './registry'
import { ParticipantMark, StateMark } from './StateMark'

const draw = (node: React.ReactNode, locale: Locale = 'en') => render(<I18nProvider initial={locale}>{node}</I18nProvider>)

describe('an icon', () => {
  // The whole sprite: the drawings of the frame, and those that come with the pages.
  beforeAll(fetchPageIcons)

  it('is a picture of 20 px that points at its symbol and is hidden from a screen reader', () => {
    const { container } = draw(<Icon name="filter" />)
    const svg = container.querySelector('svg') as SVGElement
    expect(svg.getAttribute('aria-hidden')).toBe('true')
    expect(svg.getAttribute('focusable')).toBe('false')
    expect(svg.querySelector('use')?.getAttribute('href')).toBe('#i-filter')
    expect(svg).toHaveClass('icon')
  })

  it('has its symbols in the sprite, which the app draws once and which no screen reader reads', () => {
    const { container } = draw(<IconSprite />)
    const sprite = container.querySelector('svg.icon-sprite') as SVGElement
    expect(sprite.getAttribute('aria-hidden')).toBe('true')
    expect(sprite.querySelectorAll('symbol')).toHaveLength(ICON_NAMES.length + STATE_KINDS.length)
    expect(sprite.querySelector('symbol#i-search')).not.toBeNull()
    expect(sprite.querySelector('symbol#i-seal')).toBeNull()
  })

  it('is, as the page’s HTML parser makes it, only drawings: the rules that hold the file hold the sprite as it is in the page', () => {
    const { container } = draw(<IconSprite />)
    const sprite = container.querySelector('svg.icon-sprite') as SVGElement
    // The sprite's own element carries its class and its hiding; everything inside it is a symbol of a drawing, held to the rules.
    expect(outsideTheRules(sprite)).toEqual([])
    for (const child of Array.from(sprite.children)) expect(child.localName).toBe('symbol')
    expect(sprite.innerHTML).not.toMatch(/<script|<style|<title|<desc|<foreignObject|<image|<use\b|href=|\bon[a-z]+=|javascript:/i)
  })
})

describe('an icon button', () => {
  for (const locale of ['en', 'ja'] as const) {
    it(`carries the word of its icon as its title and its name, for every icon, in ${locale}`, () => {
      const words = (locale === 'en' ? en : ja).icons.words
      draw(
        <>
          {ICON_NAMES.map((name) => (
            <IconButton key={name} icon={name} data-testid={name} />
          ))}
        </>,
        locale,
      )
      for (const name of ICON_NAMES) {
        const button = screen.getByTestId(name)
        expect(button.getAttribute('title'), name).toBe(words[name])
        expect(button.getAttribute('aria-label'), name).toBe(words[name])
        expect(button.getAttribute('title')?.trim(), name).toBeTruthy()
        expect(button).toHaveAccessibleName(words[name])
        expect(button.getAttribute('type')).toBe('button')
      }
    })
  }

  it('takes a word of its own when the icon’s is not what the button does, and keeps title and name the same', () => {
    draw(<IconButton icon="close" label="Remove relay" />)
    const button = screen.getByRole('button', { name: 'Remove relay' })
    expect(button).toHaveAttribute('title', 'Remove relay')
    expect(button.querySelector('svg')).toHaveAttribute('aria-hidden', 'true')
  })

  it('is a button that submits nothing unless it is told it sends the form it is in', () => {
    const submitted = vi.fn((event: { preventDefault: () => void }) => event.preventDefault())
    draw(
      <form onSubmit={submitted}>
        <IconButton icon="close" label="Plain" />
        <IconButton icon="send" label="Send it" type="submit" />
      </form>,
    )
    expect(screen.getByRole('button', { name: 'Plain' })).toHaveAttribute('type', 'button')
    expect(screen.getByRole('button', { name: 'Send it' })).toHaveAttribute('type', 'submit')
    act(() => screen.getByRole('button', { name: 'Plain' }).click())
    expect(submitted).not.toHaveBeenCalled()
    act(() => screen.getByRole('button', { name: 'Send it' }).click())
    expect(submitted).toHaveBeenCalledTimes(1)
  })

  it('passes a handler and a disabled state to the button, and never lets a child in', () => {
    const clicked = vi.fn()
    draw(<IconButton icon="send" onClick={clicked} disabled />)
    expect(screen.getByRole('button', { name: 'Send' })).toBeDisabled()
    expect(screen.getByRole('button').children).toHaveLength(1)
  })
})

describe('a state mark', () => {
  it('is a mark for a screen reader with the word of its state, in the viewer’s language', () => {
    draw(<StateMark kind="working" />, 'ja')
    const mark = screen.getByRole('img', { name: '作業中' })
    expect(mark.querySelector('use')?.getAttribute('href')).toBe('#state-working')
    expect(mark).toHaveClass('is-working')
  })

  it('is drawn differently for each state, never by colour alone: a filled dot, a ring, a dashed ring', () => {
    draw(
      <>
        {STATE_KINDS.map((kind) => (
          <StateMark key={kind} kind={kind} />
        ))}
      </>,
    )
    expect(screen.getByRole('img', { name: 'Working' }).querySelector('use')?.getAttribute('href')).toBe('#state-working')
    expect(screen.getByRole('img', { name: 'Idle' }).querySelector('use')?.getAttribute('href')).toBe('#state-idle')
    expect(screen.getByRole('img', { name: 'Not running' }).querySelector('use')?.getAttribute('href')).toBe('#state-away')
  })

  it('is the same mark for a person and an agent, at the corner of their icon, which is at half strength when it is not running', () => {
    const { container } = draw(
      <>
        <ParticipantMark who="person" kind="working" />
        <ParticipantMark who="agent" kind="away" label="Dev" />
      </>,
    )
    const [person, agent] = Array.from(container.querySelectorAll('.participant-mark'))
    expect(person?.querySelector('.icon use')?.getAttribute('href')).toBe('#i-person')
    expect(person).not.toHaveClass('is-away')
    expect(agent?.querySelector('.icon use')?.getAttribute('href')).toBe('#i-agent')
    expect(agent).toHaveClass('is-away')
    expect(screen.getByRole('img', { name: 'Dev' })).toBeInTheDocument()
  })
})
