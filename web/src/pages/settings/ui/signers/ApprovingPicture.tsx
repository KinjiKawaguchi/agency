import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import '@/i18n/areas/settingsSigners'
import './approvingPicture.css'

/** A browser or an app that signs, in the shape it is drawn in: one that keeps its key in hardware is an app on a phone. Its name is left out for this browser. */
export interface Signer {
  name?: string
  shape: 'browser' | 'phone'
}

/** Plainly an example, and never the code of the request: whoever compares with the picture finds a code that differs. */
const EXAMPLE = '1234-5678-90ab'
const Code = () => <span className="ap-code">{EXAMPLE}</span>

function Screen({ shape, caption, children }: { shape: Signer['shape']; caption: string; children: ReactNode }) {
  return (
    <span className="ap-side" data-shape={shape}>
      <span className="ap-frame">
        {shape === 'browser' ? (
          <span className="ap-bar">
            <i />
            <i />
            <i />
            <em>agency.example.com</em>
          </span>
        ) : null}
        <span className="ap-screen">{children}</span>
      </span>
      <span className="ap-name">{caption}</span>
    </span>
  )
}

function Head({ icon, children }: { icon: 'devices' | 'inbox'; children: string }) {
  return (
    <span className="ap-head">
      <Icon name={icon} />
      <span>{children}</span>
    </span>
  )
}

/** The one that asks: it shows its code and waits, then says that it is added. An app waits over its inbox, a browser on this page. */
function Asking({ shape }: { shape: Signer['shape'] }) {
  const words = useI18n().t.settingsSigners.picture
  const waits = (
    <span className="ap-card ap-turns">
      <span data-turn="before">
        <strong>{words.waits}</strong>
        <Code />
      </span>
      <span data-turn="after">
        <Icon name="check" />
        <strong>{words.isAdded}</strong>
      </span>
    </span>
  )
  if (shape === 'browser') {
    return (
      <>
        <Head icon="devices">{words.settings}</Head>
        {waits}
      </>
    )
  }
  return (
    <>
      {waits}
      <Head icon="inbox">{words.inbox}</Head>
      <span className="ap-rows">
        {words.requests.map((request) => (
          <span key={request}>{request}</span>
        ))}
      </span>
    </>
  )
}

/** How one is added, on the two screens as they look: the same code on both, the press, and what the other shows then. */
export function ApprovingPicture({ asks, agrees }: { asks: Signer; agrees: Signer }) {
  const text = useI18n().t.settingsSigners
  const words = text.picture
  const [asking, agreeing] = [asks.name ?? words.here, agrees.name ?? words.here]
  return (
    <span className="ap-box">
      <span className="ap" role="img" aria-label={words.says(asking, agreeing)}>
        <Screen shape={asks.shape} caption={asking}>
          <Asking shape={asks.shape} />
        </Screen>
        <span className="ap-between">
          <small>{words.example}</small>
          <i>=</i>
        </span>
        <Screen shape={agrees.shape} caption={agreeing}>
          <Head icon="devices">{words.settings}</Head>
          <span className="ap-card">
            <strong>{text.asks(asking)}</strong>
            <Code />
            <b className="ap-turns">
              <span data-turn="before">{words.approve}</span>
              <span data-turn="after">
                <Icon name="check" />
                {words.approved}
              </span>
              <svg className="ap-pointer" viewBox="0 0 20 20" aria-hidden="true">
                <path d="M4 2l12 9.5-5.5.7L8 17.5z" />
              </svg>
            </b>
          </span>
        </Screen>
      </span>
    </span>
  )
}
