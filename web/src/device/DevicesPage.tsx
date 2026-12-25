import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useId, useState } from 'react'
import { useApi } from '../api/context'
import type { DeviceList, DeviceRequest } from '../api/clientApi'
import { DEVICES_KEY, DEVICES_LIVE_MS, devicesQuery, meQuery } from '../api/queries'
import { writeFailureText } from '../api/writeFailure'
import { useI18n } from '../i18n'
import { useToast } from '../shared/Toasts'
import { Field, FieldError, FieldLabel } from '../shared/ui/field'
import { Input } from '../shared/ui/input'
import { SaveButton } from '../shared/ui/save-button'
import { approvalPlanOf, approveRequest } from './approve'
import { claimOf, custodyOf, holdFor, isCustody, THIS_BROWSER_CUSTODY } from './custody'
import { viaOf } from './via'
import { printable } from '../shared/printable'
import { Loading, Skeleton } from '../shared/Skeleton'
import { ApprovalSteps } from './ApprovalSteps'
import { deviceKeyCapabilities, type DeviceKey } from './deviceKey'
import { deviceWriteFailure } from './deviceWriteFailure'
import { enrollmentOf, requestsFromOthers } from './enrollment'
import { KeyKeepingNotes } from './KeyKeepingNotes'
import { useKeyKeeping, type KeyKeeping } from './keyKeeping'
import { completeOf } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { isHeldFor } from '../rootchange/held'
import { RemoveDevice } from './RemoveDevice'
import { RenameDevice } from './RenameDevice'
import { MISSING_ORGS_ID } from './missingOrgs'
import { useOrgLabel } from './orgLabel'
import { useDeviceKey, useReplaceDeviceKey } from './useDeviceKey'
import { ApiError } from '../api/errors'
import type { RefusalCode } from '../../../bindings/RefusalCode'
import './device.css'
import '../i18n/areas/deviceCustody'
import '../i18n/areas/devicesPage'
import { deviceChangeCalls } from '../api/calls/deviceChanges'


/** The node's code for a request whose key an org of the account has revoked: this browser was removed, and only a new key can be added. */
const KEY_REVOKED: RefusalCode = 'deviceKeyRevoked'

/** Whether a failed request was refused because this browser's key is revoked. */
export const isKeyRevoked = (error: unknown): boolean => error instanceof ApiError && error.code === KEY_REVOKED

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
    <div className="device-invalid" role="alert">
      <p>{words.lead}</p>
      <p>{words.everyOrg}</p>
      <button className="btn primary" type="button" disabled={renew.isPending} onClick={() => renew.mutate()}>
        {renew.isPending ? words.making : words.make}
      </button>
      {renew.error === null ? null : <p>{words.failed}</p>}
    </div>
  )
}

function AskToBeAdded({ deviceKey, onAsk, lead }: { deviceKey: DeviceKey; onAsk: () => void; lead: string }) {
  const { t } = useI18n()
  const api = useApi()
  const queryClient = useQueryClient()
  const id = useId()
  const [label, setLabel] = useState(t.devices.defaultLabel)
  const ask = useMutation({
    mutationFn: () => api.calls(deviceChangeCalls).requestDevice({ label: label.trim(), publicKey: deviceKey.publicKey, custody: THIS_BROWSER_CUSTODY }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: DEVICES_KEY }),
  })
  const isRevoked = isKeyRevoked(ask.error)
  return (
    <>
      <p className="device-lead">{lead}</p>
      <div className="device-form">
        <Field>
          <FieldLabel htmlFor={id}>{t.devicesPage.labelField}</FieldLabel>
          <Input id={id} value={label} maxLength={80} readOnly={ask.isPending} onChange={(event) => setLabel(event.target.value)} />
        </Field>
        <p className="muted">{t.deviceCustody.thisBrowserSays}</p>
        {ask.error === null || isRevoked ? null : <FieldError>{writeFailureText(t, t.devicesPage.askFailed, ask.error)}</FieldError>}
        <div>
          <SaveButton
            type="button"
            status={isRevoked ? 'idle' : ask.status}
            words={{ idle: t.devicesPage.ask, pending: t.devicesPage.asking, success: t.devicesPage.asked, error: t.devicesPage.askAgain }}
            disabled={isRevoked || label.trim() === ''}
            onClick={() => {
              // The click is what asks the browser to keep the key: some browsers show a prompt for it.
              onAsk()
              ask.mutate()
            }}
          />
        </div>
      </div>
      {isRevoked ? <RevokedKey onNewKey={() => ask.reset()} /> : null}
    </>
  )
}

function PairingCode({ code, label, large = false }: { code: string; label: string; large?: boolean }) {
  return <p className={`pairing-code${large ? ' large' : ''}`} aria-label={label}>{code}</p>
}

/** The orgs that do not hold this browser's key yet, where it can neither decide nor send: asking to be added there (one request, approved from a device of those orgs), or the wait for it. */
function MissingOrgs({ deviceKey, list, orgs, isAsked, onAsk }: { deviceKey: DeviceKey; list: DeviceList; orgs: readonly string[]; isAsked: boolean; onAsk: () => void }) {
  const { t } = useI18n()
  const labelOf = useOrgLabel()
  const names = orgs.map(labelOf).join(', ')
  return (
    <div id={MISSING_ORGS_ID} className="device-missing">
      <h3 className="sub-head">{t.devicesPage.lacking.title}</h3>
      {isAsked ? (
        <>
          <p className="device-lead" role="status">{t.devicesPage.lacking.waiting(names)}</p>
          <ApprovalSteps list={list} publicKey={deviceKey.publicKey} />
        </>
      ) : (
        <AskToBeAdded deviceKey={deviceKey} onAsk={onAsk} lead={t.devicesPage.lacking.lead(names)} />
      )}
    </div>
  )
}

function ThisDevice({ deviceKey, list }: { deviceKey: DeviceKey; list: DeviceList }) {
  const { t } = useI18n()
  const enrollment = enrollmentOf(deviceKey.publicKey, list)
  const kept: KeyKeeping = useKeyKeeping({ isEnrolled: enrollment.status === 'enrolled' })
  return (
    <section className="device-card">
      <h2 className="sub-head">{t.devicesPage.thisDevice}</h2>
      <KeyKeepingNotes keeping={kept.keeping} isLost={kept.isLost} />
      <PairingCode code={deviceKey.pairingCode} label={t.devicesPage.codeLabel} large={enrollment.status === 'pending'} />
      {enrollment.status === 'none' ? <AskToBeAdded deviceKey={deviceKey} onAsk={kept.ask} lead={t.devicesPage.notAdded} /> : null}
      {enrollment.status === 'pending' ? (
        <>
          <p className="device-lead" role="status">{t.devicesPage.waitingLead}</p>
          <p className="muted">{t.deviceCustody.thisBrowserSays}</p>
          <ApprovalSteps list={list} publicKey={deviceKey.publicKey} />
        </>
      ) : null}
      {enrollment.status === 'enrolled' ? (
        <p className="device-lead" role="status">
          {t.devicesPage.added} {t.devicesPage.addedAs(enrollment.deviceId)}
        </p>
      ) : null}
      {enrollment.status === 'enrolled' && enrollment.lacking.length > 0 ? <MissingOrgs deviceKey={deviceKey} list={list} orgs={enrollment.lacking} isAsked={enrollment.request !== undefined} onAsk={kept.ask} /> : null}
    </section>
  )
}

/** What the new device says about where it keeps its key, as its word only, and what approving it from this device will meet. */
function CustodyClaim({ request, deviceKey, list }: { request: DeviceRequest; deviceKey: DeviceKey; list: DeviceList }) {
  const { t } = useI18n()
  const text = t.deviceCustody
  const claim = claimOf(request)
  const hold = holdFor(list, deviceKey.publicKey, request)
  const via = viaOf(request)
  return (
    <>
      <p className="device-claim">
        {claim.status === 'claims' ? text.claims(text.where[claim.custody]) : claim.status === 'unknown' ? text.claimsUnknown : text.claimsNothing}
      </p>
      <p className="device-claim">{via.kind === 'access' ? text.via.access(via.email) : via.kind === 'oidc' ? text.via.oidc(via.subject) : via.kind === 'local' ? text.via.local : via.kind === 'notRecorded' ? text.via.notRecorded : text.via.unknown}</p>
      {hold === undefined ? null : <p className="device-claim">{text.holdsHere(text.where[hold.signer], text.where[hold.added])}</p>}
    </>
  )
}

/** Before the tap: the orgs this approval adds the device to, and the orgs where it will still wait for a device of theirs. */
function ApprovalPlan({ list, request, deviceKey }: { list: DeviceList; request: DeviceRequest; deviceKey: DeviceKey }) {
  const { t } = useI18n()
  const labelOf = useOrgLabel()
  const plan = approvalPlanOf(list, request, deviceKey.publicKey)
  const names = (orgs: readonly string[]): string => orgs.map(labelOf).join(', ')
  // One org holds no choice to tell: the plan is said when the account has several.
  if (list.orgs.length < 2) return null
  return (
    <div className="device-claim">
      {plan.adds.length === 0 ? null : <p>{t.devicesPage.plan.adds(names(plan.adds.map((one) => one.org)))}</p>}
      {plan.waits.length === 0 ? null : <p>{t.devicesPage.plan.waits(names(plan.waits))}</p>}
    </div>
  )
}

function RequestCard({ request, deviceKey, list }: { request: DeviceRequest; deviceKey: DeviceKey; list: DeviceList }) {
  const { t, fmt } = useI18n()
  const api = useApi()
  const queryClient = useQueryClient()
  const toast = useToast()
  const me = useRead(meQuery(api))
  // The node's account and what it holds, once read; an approval waits for it.
  const viewer = completeOf(me)
  const pendingWords = `${t.devicesPage.pendingRoot[0]}agency root-sign${t.devicesPage.pendingRoot[1]}`
  const [heldHere, setHeld] = useState<readonly string[]>([]) /* stand-in-ok(device): what this click was told by the node, kept in this card; the node's own answer is read from `Me` below */
  // What this click was told, or else what the node says it holds: so that a reload does not offer the same approval again.
  const held = heldHere.length > 0 ? heldHere : viewer !== undefined && isHeldFor(viewer, request) ? [pendingWords] : []
  const confirm = useMutation({
    mutationFn: () =>
      approveRequest({
        api: api.calls(deviceChangeCalls),
        request,
        deviceKey,
        list,
        // Stryker disable next-line OptionalChaining: the button is disabled until the account is read, so a click cannot come without it; the chain only types the value.
        account: viewer?.account.id,
        words: { accountUnknown: t.devicesPage.accountUnknown, claimsUnknown: t.deviceCustody.claimsUnknown, nowhereToAdd: t.devicesPage.nowhereToAdd, pending: pendingWords },
        onWaiting: setHeld,
      }),
    // A change the root key's node holds for its owner is neither added nor refused: it is said as it is, not as a success.
    onSuccess: (waiting) => {
      if (waiting.length === 0) toast(t.devicesPage.confirmed(request.label))
    },
    onError: (failure) => toast(deviceWriteFailure(t, t.devicesPage.confirmFailed, failure), 'error'),
    onSettled: () => queryClient.invalidateQueries({ queryKey: DEVICES_KEY }),
  })
  return (
    <li className="device-request">
      <p className="device-request-head">
        <b>{request.label}</b> <span className="muted">{t.devicesPage.requestedAt(fmt.relative(request.requestedAt, t.time.justNow))}</span>
      </p>
      <PairingCode code={request.pairingCode} label={t.devicesPage.codeOf(request.label)} />
      <CustodyClaim request={request} deviceKey={deviceKey} list={list} />
      <p className="device-compare-note">{t.devicesPage.compare}</p>
      <p className="device-claim">{t.deviceCustody.codeIsTheCheck}</p>
      <ApprovalPlan list={list} request={request} deviceKey={deviceKey} />
      {held.length === 0 ? null : (
        <div className="device-lead" role="status">
          {[...new Set(held)].map((message) => (
            <p key={message}>{message}</p>
          ))}
        </div>
      )}
      <button className="btn primary" type="button" disabled={confirm.isPending || viewer === undefined || held.length > 0 || claimOf(request).status === 'unknown'} onClick={() => confirm.mutate()}>
        {confirm.isPending ? t.devicesPage.confirming : t.devicesPage.confirm}
      </button>
    </li>
  )
}

function Requests({ deviceKey, list }: { deviceKey: DeviceKey; list: DeviceList }) {
  const { t } = useI18n()
  const requests = requestsFromOthers(list, deviceKey.publicKey)
  return (
    <section className="device-card">
      <h2 className="sub-head">{t.devicesPage.requests}</h2>
      {requests.length === 0 ? (
        <p className="muted">{t.devicesPage.noRequests}</p>
      ) : (
        <ul className="device-requests">
          {requests.map((request) => (
            <RequestCard key={request.publicKey} request={request} deviceKey={deviceKey} list={list} />
          ))}
        </ul>
      )}
    </section>
  )
}

function YourDevices({ deviceKey, list }: { deviceKey: DeviceKey; list: DeviceList }) {
  const { t, fmt } = useI18n()
  const seen = new Map(list.orgs.flatMap((org) => org.devices).map((device) => [device.id, device]))
  return (
    <section className="device-card">
      <h2 className="sub-head">{t.devicesPage.yourDevices}</h2>
      <ul className="device-list">
        {[...seen.values()].map((device) => (
          <li key={device.id}>
            <b>{device.label}</b>
            {device.publicKey === deviceKey.publicKey ? <span className="device-here">{t.devicesPage.thisOne}</span> : null}
            <span className="muted">{t.devicesPage.addedOn(fmt.dateTime(device.addedAt))}</span>
            <span className="muted">{device.custody === undefined ? t.deviceCustody.keptInUnstated(t.deviceCustody.where[custodyOf(device)]) : t.deviceCustody.keptIn(isCustody(device.custody) ? t.deviceCustody.where[device.custody] : printable(String(device.custody)))}</span>
            <RenameDevice device={device} list={list} ownKey={deviceKey} />
            <RemoveDevice device={device} list={list} ownKey={deviceKey} />
          </li>
        ))}
      </ul>
    </section>
  )
}

function WithDeviceKey({ deviceKey }: { deviceKey: DeviceKey }) {
  const { t } = useI18n()
  const api = useApi()
  // While this screen is open the list is read every few seconds (not in a hidden tab), so a device that asks to be added, or that was approved, shows up by itself.
  const devices = useRead(devicesQuery(api, DEVICES_LIVE_MS))
  // Until the node has given the list, the card of the devices is drawn with a bar for each: the heading is a fixed word. A failed read is the row's (pages/settings/ui/rows/browsers.tsx).
  if (devices.status !== 'complete') {
    return (
      <section className="device-card">
        <h2 className="sub-head">{t.devicesPage.yourDevices}</h2>
        <Loading>
          <Skeleton kind="line" />
          <Skeleton kind="line" />
        </Loading>
      </section>
    )
  }
  const enrollment = enrollmentOf(deviceKey.publicKey, devices.value)
  return (
    <>
      <ThisDevice deviceKey={deviceKey} list={devices.value} />
      {enrollment.status === 'enrolled' ? (
        <>
          <YourDevices deviceKey={deviceKey} list={devices.value} />
          <Requests deviceKey={deviceKey} list={devices.value} />
        </>
      ) : null}
    </>
  )
}

function Unsupported() {
  const { t } = useI18n()
  const found = deviceKeyCapabilities()
  const word = (has: boolean): string => (has ? t.devicesPage.yes : t.devicesPage.no)
  return (
    <>
      <p className="empty" role="alert">{t.devicesPage.unsupported}</p>
      <p className="muted">{t.devicesPage.capabilities(word(found.secureContext), word(found.webCrypto), word(found.indexedDb))}</p>
    </>
  )
}

/** This device's key and pairing code, asking to be added, and confirming other devices that ask. */
/** The browsers and apps that sign, as the settings row of them shows it: this one (asking to be added, or added), the ones that are, and the ones that ask. */
export function BrowsersSettings() {
  const { t } = useI18n()
  const key = useDeviceKey()
  return (
    <>
      {key.status === 'loading' ? <p className="muted">{t.devicesPage.loading}</p> : null}
      {key.status === 'unsupported' ? <Unsupported /> : null}
      {key.status === 'failed' ? <p className="empty" role="alert">{t.devicesPage.failed(key.reason)}</p> : null}
      {key.status === 'ready' ? <WithDeviceKey deviceKey={key.key} /> : null}
    </>
  )
}
