import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useId, useState, type ReactNode } from 'react'
import { deviceChangeCalls } from '@/api/calls/deviceChanges'
import type { DeviceList } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { DEVICES_KEY } from '@/api/queries'
import { writeFailureText } from '@/api/writeFailure'
import { THIS_BROWSER_CUSTODY } from '@/device/custody'
import type { DeviceKey } from '@/device/deviceKey'
import { enrollmentOf } from '@/device/enrollment'
import { useKeyKeeping, type Keeping } from '@/device/keyKeeping'
import { MISSING_ORGS_ID } from '@/shared/missingOrgs'
import { isKeyRevoked } from '../../model/signers/revokedKey'
import { useReplaceDeviceKey } from '@/device/useDeviceKey'
import { useI18n } from '@/i18n'
import { Button } from '@/shared/ui/button'
import { Field, FieldError, FieldLabel } from '@/shared/ui/field'
import { Info } from '@/shared/ui/info'
import { Input } from '@/shared/ui/input'
import { SaveButton } from '@/shared/ui/save-button'
import { Section } from '../parts/Section'
import { Trouble } from '../parts/Trouble'
import { ApprovalSteps } from './ApprovalSteps'
import { useOrgNames } from './orgNames'
import { PairingCode } from './PairingCode'
import '@/i18n/areas/deviceCustody'
import '@/i18n/areas/devicesPage'
import '@/i18n/areas/settingsSigners'

/**
 * The key of this browser was removed from an org of the account: it says so, warns that the new key has to be added again in every org, and makes the new key in place of the old one
 * (the request is then asked again with the new key, as for any browser not added yet).
 */
function RevokedKey({ onNewKey }: { onNewKey: () => void }) {
  const { t } = useI18n()
  const replaceKey = useReplaceDeviceKey()
  const renew = useMutation({ mutationFn: replaceKey, onSuccess: onNewKey })
  const words = t.devicesPage.revokedKey
  return (
    <div className="signers-part" role="alert">
      <div>
        <p className="signers-head">
          <Trouble what={t.settingsSigners.removed}>{words.lead}</Trouble>
        </p>
        <p className="signers-why">{words.everyOrg}</p>
      </div>
      <Button type="button" disabled={renew.isPending} onClick={() => renew.mutate()}>
        {renew.isPending ? words.making : words.make}
      </Button>
      {renew.error === null ? null : <FieldError>{words.failed}</FieldError>}
    </div>
  )
}

/** The name this browser asks to be added under, and the button that asks. */
function AskToBeAdded({ deviceKey, onAsk, children, word }: { deviceKey: DeviceKey; onAsk: () => void; children: ReactNode; word: string }) {
  const { t } = useI18n()
  const api = useApi()
  const queryClient = useQueryClient()
  const id = useId()
  const [label, setLabel] = useState(t.devices.defaultLabel)
  const ask = useMutation({
    mutationFn: () => api.calls(deviceChangeCalls).requestDevice({ label: label.trim(), publicKey: deviceKey.publicKey, custody: THIS_BROWSER_CUSTODY }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: DEVICES_KEY }),
  })
  if (isKeyRevoked(ask.error)) return <RevokedKey onNewKey={() => ask.reset()} />
  return (
    <>
      {children}
      <div className="signers-form">
        <Field>
          <FieldLabel htmlFor={id}>{t.devicesPage.labelField}</FieldLabel>
          <Input id={id} value={label} maxLength={80} readOnly={ask.isPending} onChange={(event) => setLabel(event.target.value)} />
        </Field>
        {ask.error === null ? null : <FieldError>{writeFailureText(t, t.devicesPage.askFailed, ask.error)}</FieldError>}
        <div>
          <SaveButton
            type="button"
            status={ask.status}
            words={{ idle: word, pending: t.devicesPage.asking, success: t.devicesPage.asked, error: t.devicesPage.askAgain }}
            disabled={label.trim() === ''}
            onClick={() => {
              // The click is what asks the browser to keep the key: some browsers show a prompt for it.
              onAsk()
              ask.mutate()
            }}
          />
        </div>
      </div>
    </>
  )
}

/** Whether this browser will keep its key. */
function KeepingWords({ keeping }: { keeping: Keeping }) {
  const { t } = useI18n()
  return <span>{keeping === 'kept' ? t.devicesPage.keyKeeping.kept : t.devicesPage.keyKeeping.atRisk}</span>
}

/** What is told of this browser's key before it is added: where it says that it keeps it, whether it will, and, until it has asked, the code it will show. */
function KeyDetails({ keeping, code }: { keeping: Keeping; code?: string }) {
  const { t } = useI18n()
  return (
    <span className="signers-said">
      {code === undefined ? null : <PairingCode code={code} label={t.devicesPage.codeLabel} />}
      <span>{t.deviceCustody.thisBrowserSays}</span>
      <KeepingWords keeping={keeping} />
    </span>
  )
}

/** This browser until it is added: what it lacks, and the one thing to do next. */
export function OwnBrowser({ deviceKey, list }: { deviceKey: DeviceKey; list: DeviceList }) {
  const { t } = useI18n()
  const text = t.settingsSigners
  const isAsked = enrollmentOf(deviceKey.publicKey, list).status === 'pending'
  const kept = useKeyKeeping({ isEnrolled: false })
  const details = <KeyDetails keeping={kept.keeping} code={isAsked ? undefined : deviceKey.pairingCode} />
  const lost = <Trouble what={text.keyGone}><span className="signers-said"><span>{t.devicesPage.keyKeeping.lost}</span>{details}</span></Trouble>
  const heading = (
    <div>
      <h4 className="signers-head">
        {kept.isLost && !isAsked ? (
          <span role="alert">{lost}</span>
        ) : <span role={isAsked ? 'status' : undefined}>{isAsked ? text.asked : text.notAdded}</span>}
        {kept.isLost ? null : <Info label={text.aboutKey}>{details}</Info>}
      </h4>
      <p className="signers-why">{isAsked ? text.updates : kept.isLost ? text.keyReady : text.whyAdd}</p>
    </div>
  )
  return (
    <Section title={t.devicesPage.thisDevice} icon="browser">
      <div className="signers-card">
        {isAsked ? (
          <>
            {kept.isLost ? <p role="alert">{lost}</p> : null}
            {heading}
            <ApprovalSteps list={list} publicKey={deviceKey.publicKey} code={deviceKey.pairingCode} />
          </>
        ) : <AskToBeAdded deviceKey={deviceKey} word={t.devicesPage.ask} onAsk={kept.ask}>{heading}</AskToBeAdded>}
      </div>
    </Section>
  )
}

/** The orgs that do not hold this browser's key yet, where it can neither decide nor send: asking to be added there (one request, approved from a device of those orgs), or the wait for it. */
export function MissingOrgs({ deviceKey, list, orgs, isAsked, onAsk }: { deviceKey: DeviceKey; list: DeviceList; orgs: readonly string[]; isAsked: boolean; onAsk: () => void }) {
  const { t } = useI18n()
  const names = useOrgNames().names(orgs)
  const heading = (
    <div>
      <h4 className="signers-head">
        <span role={isAsked ? 'status' : undefined}>{isAsked ? t.settingsSigners.askedIn(names) : t.devicesPage.lacking.title(names)}</span>
      </h4>
      <p className="signers-why">{isAsked ? t.settingsSigners.updates : t.devicesPage.lacking.lead(names)}</p>
    </div>
  )
  return (
    <div id={MISSING_ORGS_ID} className="signers-card">
      {isAsked ? (
        <>
          {heading}
          <ApprovalSteps list={list} publicKey={deviceKey.publicKey} code={deviceKey.pairingCode} />
        </>
      ) : <AskToBeAdded deviceKey={deviceKey} word={t.devicesPage.lacking.ask(names)} onAsk={onAsk}>{heading}</AskToBeAdded>}
    </div>
  )
}
