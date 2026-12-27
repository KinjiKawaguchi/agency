import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { browserHere } from '@/shared/lib/browserHere'
import './howToAllow.css'
import '@/i18n/areas/settingsNotices'

/** How to let this site send notifications again. Only the person can, in the browser itself: a page can neither ask again nor open that place, so it shows where to press. */
export function HowToAllow() {
  const { t } = useI18n()
  const text = t.settingsNotices
  const browser = browserHere()
  if (browser === 'safari') return text.allow.safari
  if (browser === 'other') return text.allow.other
  return (
    <span className="allow">
      <span className="allow-picture" role="img" aria-label={text.allow.picture}>
        <span className="allow-bar">
          <i>
            <Icon name="settings" />
          </i>
          <span>{window.location.host}</span>
        </span>
        <span className="allow-panel">
          <strong>{window.location.host}</strong>
          <span>
            <Icon name="bell" />
            {text.title}
            <em />
          </span>
        </span>
        <svg className="allow-pointer" viewBox="0 0 20 20">
          <path d="M4 2l12 9.5-5.5.7L8 17.5z" />
        </svg>
      </span>
      <span className="allow-steps" role="list">
        <span role="listitem">{text.allow.press}</span>
        <span role="listitem">{text.allow.turnOn}</span>
      </span>
    </span>
  )
}
