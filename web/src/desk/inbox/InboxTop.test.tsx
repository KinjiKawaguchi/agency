import { render, screen } from '@testing-library/react'
import type { Me } from '../../api/clientApi'
import { I18nProvider } from '../../i18n'
import type { Locale } from '../../i18n/locale'
import { NO_CONDITIONS, type Conditions } from './conditions'
import { InboxTop } from './InboxTop'

const me = { account: { id: 'alice' }, orgs: [{ id: 'lab', label: 'Lab', teams: [{ id: 'notebook', label: 'Notebook' }] }], funding: [] } as unknown as Me
const scope = { label: 'Notebook', onDrop: () => undefined }

const draw = (conditions: Conditions, options: { locale?: Locale; withScope?: boolean } = {}) =>
  render(
    <I18nProvider initial={options.locale ?? 'en'}>
      <InboxTop me={me} froms={[]} conditions={conditions} onChange={() => undefined} shownCount={0} allCount={0} scope={options.withScope === true ? scope : undefined} isOpen />
    </I18nProvider>,
  )

describe('the filter button of the inbox band', () => {
  it('is named by its word alone while nothing narrows the list, and is not darker', () => {
    draw(NO_CONDITIONS)
    const button = screen.getByRole('button', { name: 'Filter' })
    expect(button).not.toHaveClass('is-on')
    expect(button).toHaveAttribute('title', 'Filter')
  })

  it('says how many conditions narrow the list in its name and its title, the team it is narrowed to counted with the others', () => {
    draw({ ...NO_CONDITIONS, places: ['lab/notebook'], froms: ['Lead'], sort: 'waiting' }, { withScope: true })
    const button = screen.getByRole('button', { name: 'Filter (4)' })
    expect(button).toHaveClass('is-on')
    expect(button).toHaveAttribute('title', 'Filter (4)')
    expect(button).toHaveTextContent('')
  })

  it('counts the team alone as one', () => {
    draw(NO_CONDITIONS, { withScope: true })
    expect(screen.getByRole('button', { name: 'Filter (1)' })).toHaveClass('is-on')
  })

  it('says it in Japanese with the glossary word and full-width brackets', () => {
    draw({ ...NO_CONDITIONS, froms: ['Lead', 'Backend'] }, { locale: 'ja' })
    expect(screen.getByRole('button', { name: '絞り込み（2）' })).toHaveAttribute('title', '絞り込み（2）')
  })
})
