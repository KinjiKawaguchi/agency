import { useState, type ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Part } from '@/shared/Part'
import { Command } from '@/shared/ui/command'
import { Fold } from '@/shared/ui/fold'
import { Info } from '@/shared/ui/info'
import { PlainBadge } from '@/shared/ui/plain-badge'
import { PlainButton } from '@/shared/ui/plain-button'
import type { Recovery } from '../model/recoveries'
import { commandOf, dayMade, finishCommandOf, type OrgKey } from '../model/recoveryKeys'
import { RecoveryPicture } from './RecoveryPicture'
import { StartedRecovery } from './StartedRecovery'
import '@/i18n/areas/recoveryPage'
import '@/i18n/areas/settingsScreen'
import './recoveryKey.css'

/** Whether the key is there, and since when where the node gave a time. */
function StateOf({ orgKey }: { orgKey: OrgKey }) {
  const { t, fmt, locale } = useI18n()
  if (orgKey.state === 'notMade')
    return (
      <PlainBadge variant="outline" className="rk-to-do">
        {t.recoveryPage.notMade}
      </PlainBadge>
    )
  return (
    <>
      <PlainBadge variant="secondary" className="rk-made">
        <Icon name="check" />
        {t.recoveryPage.made}
      </PlainBadge>
      {orgKey.madeAt === undefined || !fmt.isTime(orgKey.madeAt) ? null : <small>{dayMade(orgKey.madeAt, locale, new Date())}</small>}
    </>
  )
}

const Steps = ({ children }: { children: ReactNode }) => <ol className="rk-steps">{children}</ol>

function Keeping() {
  const { keeping } = useI18n().t.recoveryPage
  return <Info label={keeping.label}>{keeping.text}</Info>
}

/** How the words are made: at the machine, never here, so there is no button that makes them. */
function HowToMake({ orgKey }: { orgKey: OrgKey }) {
  const { make } = useI18n().t.recoveryPage
  return (
    <Part title={make.title} icon="code">
      <Steps>
        <li>{make.open}</li>
        <li>
          {make.run}
          <Command>{commandOf(orgKey)}</Command>
        </li>
        <li>{make.write}</li>
        <li>{make.check}</li>
        <li>
          {make.keep}
          <Keeping />
        </li>
      </Steps>
    </Part>
  )
}

/** New words in place of those there are, folded away: it is seldom needed. The old words are asked for, and hold until the change is finished. */
function MakeAgain({ orgKey }: { orgKey: OrgKey }) {
  const { again } = useI18n().t.recoveryPage
  const [isOpen, setOpen] = useState(false)
  return (
    <Part
      title={again.title}
      icon="refresh"
      beside={<Info label={again.aboutLabel}>{again.about}</Info>}
      end={
        <PlainButton look="outline" aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}>
          {isOpen ? again.hide : again.show}
        </PlainButton>
      }
    >
      <Fold isOpen={isOpen}>
        <Steps>
          <li>{again.open}</li>
          <li>
            {again.run}
            <Command>{commandOf(orgKey)}</Command>
          </li>
          <li>{again.write}</li>
          <li>{again.check}</li>
          <li>
            {again.finish}
            <Command>{finishCommandOf(orgKey)}</Command>
          </li>
          <li>
            {again.keep}
            <Keeping />
          </li>
        </Steps>
      </Fold>
    </Part>
  )
}

/** What the node says of one org's key, what its words are for, and how they are made. Where the node did not say, neither is there: no command would be the right one. */
function KeyOfOrg({ orgKey, hasPicture }: { orgKey: OrgKey; hasPicture: boolean }) {
  const { t } = useI18n()
  const text = t.recoveryPage
  const { label } = orgKey.org
  if (orgKey.state === 'notKnown')
    return (
      <Part title={text.title(label)} icon="key">
        <p className="muted">{t.settingsScreen.recoveryKey.notKnown(label)}</p>
      </Part>
    )
  return (
    <>
      <Part title={text.title(label)} icon="key" end={<StateOf orgKey={orgKey} />}>
        {hasPicture ? <RecoveryPicture /> : null}
        <p className="rk-why">
          {text.why(label)}
          <Info label={text.moving.label}>{text.moving.text}</Info>
        </p>
      </Part>
      {orgKey.state === 'made' ? <MakeAgain orgKey={orgKey} /> : <HowToMake orgKey={orgKey} />}
    </>
  )
}

/** The page of the recovery key: a recovery that was started first, then each org whose root key this node holds. The picture stands once, with the first org it is true of. */
export function RecoveryKeyPane({ keys, started }: { keys: readonly OrgKey[]; started: readonly Recovery[] }) {
  const first = keys.find((one) => one.state !== 'notKnown')
  return (
    <div className="rk">
      {started.map((one) => (
        <StartedRecovery key={one.org.id} recovery={one} />
      ))}
      {keys.map((one) => (
        <KeyOfOrg key={one.org.id} orgKey={one} hasPicture={one === first} />
      ))}
    </div>
  )
}
