import { render, screen } from '@testing-library/react'
import type { Me } from '../../api/clientApi'
import { I18nProvider } from '../../i18n'
import type { Locale } from '../../i18n/locale'
import { NO_CONDITIONS, type Conditions } from './conditions'
import { InboxTop } from './InboxTop'

const me = { account: { id: 'alice' }, orgs: [{ id: 'lab', label: 'Lab', teams: [{ id: 'notebook', label: 'Notebook' }] }], funding: [] } as unknown as Me

const draw = (conditions: Conditions, options: { locale?: Locale } = {}) =>
  render(
    <I18nProvider initial={options.locale ?? 'en'}>
      <InboxTop me={me} froms={[]} conditions={conditions} onChange={() => undefined} shownCount={0} allCount={0} isOpen />
    </I18nProvider>,
  )

describe('the filter button of the inbox band', () => {
  it('is named by its word alone while nothing narrows the list, and is not darker', () => {
    draw(NO_CONDITIONS)
    const button = screen.getByRole('button', { name: 'Filter' })
    expect(button).not.toHaveClass('is-on')
    expect(button).toHaveAttribute('title', 'Filter')
  })

  it('says how many conditions narrow the list in its name and its title', () => {
    draw({ ...NO_CONDITIONS, places: ['lab/notebook'], froms: ['Lead'], sort: 'waiting' })
    const button = screen.getByRole('button', { name: 'Filter (3)' })
    expect(button).toHaveClass('is-on')
    expect(button).toHaveAttribute('title', 'Filter (3)')
    expect(button).toHaveTextContent('')
  })

  it('counts a team alone as one', () => {
    draw({ ...NO_CONDITIONS, places: ['lab/notebook'] })
    expect(screen.getByRole('button', { name: 'Filter (1)' })).toHaveClass('is-on')
  })

  it('says it in Japanese with the glossary word and full-width brackets', () => {
    draw({ ...NO_CONDITIONS, froms: ['Lead', 'Backend'] }, { locale: 'ja' })
    expect(screen.getByRole('button', { name: '絞り込み（2）' })).toHaveAttribute('title', '絞り込み（2）')
  })
})
