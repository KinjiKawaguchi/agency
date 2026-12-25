import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import '@/i18n/areas/settingsLook'
import './confirmPicture.css'

const Pointer = () => (
  <svg className="cp-pointer" viewBox="0 0 20 20">
    <path d="M4 2l12 9.5-5.5.7L8 17.5z" />
  </svg>
)

/** The inbox with one request open, as the app draws it: the request, its options by number, and the button. */
function Request() {
  const { t } = useI18n()
  const text = t.settingsLook
  return (
    <>
      <span className="cp-head">
        <Icon name="inbox" />
        {text.inbox}
      </span>
      <span className="cp-ask">
        <strong>{text.confirm.request}</strong>
        <small>{text.confirm.sender}</small>
        <span data-chosen="">
          <i>1</i>
          {text.confirm.first}
        </span>
        <span>
          <i>2</i>
          {text.confirm.second}
        </span>
        <b>{t.desk.inbox.box.decide}</b>
      </span>
    </>
  )
}

function Sent() {
  const { t } = useI18n()
  return (
    <span className="cp-sent">
      <i>
        <Icon name="check" />
      </i>
      {t.settingsLook.confirm.sent}
    </span>
  )
}

function Asked() {
  const { t } = useI18n()
  const { title, chose, send } = t.desk.inbox.confirm
  const text = t.settingsLook.confirm
  return (
    <span className="cp-veil">
      <span className="cp-dialog">
        <strong>{title}</strong>
        <small>{text.request}</small>
        <span>{chose(text.first)}</span>
        <b>{send}</b>
      </span>
    </span>
  )
}

/** The same press with the setting on and off, side by side: on, the confirmation comes first; off, the decision is sent at once. Below it, when it is asked although it is off. */
export function ConfirmPicture() {
  const { t } = useI18n()
  const text = t.settingsLook.confirm
  return (
    <>
      <span className="cp" role="img" aria-label={text.picture}>
        <span className="cp-side" data-on="">
          <span className="cp-name">{text.on}</span>
          <span className="cp-screen">
            <Request />
            <Asked />
            <Sent />
            <Pointer />
          </span>
        </span>
        <span className="cp-side">
          <span className="cp-name">{text.off}</span>
          <span className="cp-screen">
            <Request />
            <Sent />
            <Pointer />
          </span>
        </span>
      </span>
      <span className="cp-except">{text.except}</span>
    </>
  )
}
