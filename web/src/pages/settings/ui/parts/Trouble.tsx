import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Info } from '@/shared/ui/info'
import './trouble.css'
import '@/i18n/areas/settingsNotices'

/** What went wrong with a setting, in one line. When there is more to say it is behind the ⓘ at the line's end, which is then the line's one mark. */
export function Trouble({ what, isWide = false, children }: { what: string; /** Whether what is behind it is a picture. */ isWide?: boolean; children?: ReactNode }) {
  const { t } = useI18n()
  return (
    <span className="settings-trouble" role="status">
      {what}
      {children === undefined ? null : (
        <Info label={t.settingsNotices.more(what)} isTrouble isWide={isWide}>
          {children}
        </Info>
      )}
    </span>
  )
}
