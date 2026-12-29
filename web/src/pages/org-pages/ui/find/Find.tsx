import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Input } from '@/shared/ui/input'
import '@/i18n/areas/orgPages'
import '@/shared/ui/theme.css'
import './find.css'

interface FindProps {
  /** What the search looks through, which its box says. */
  through: string
  words: string
  onWords: (words: string) => void
  /** The filters of the list, under the box. */
  children?: ReactNode
}

/** The search over a list of a page of the organization, and its filters: the same on every page with a list to look through. */
export function Find({ through, words, onWords, children }: FindProps) {
  const { t } = useI18n()
  return (
    <div className="find">
      <div className="find-box">
        <Icon name="search" />
        <Input type="search" value={words} aria-label={t.orgPages.find.by(through)} placeholder={through} onChange={(event) => onWords(event.target.value)} />
      </div>
      {children}
    </div>
  )
}

/** What stands in the place of a list in which nothing fits what was looked for. */
export function NotFound() {
  const { t } = useI18n()
  return (
    <p className="find-none" role="status">
      {t.orgPages.find.none}
    </p>
  )
}
