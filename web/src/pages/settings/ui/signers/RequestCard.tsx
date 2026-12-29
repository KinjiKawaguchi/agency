import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'
import { deviceChangeCalls } from '@/api/calls/deviceChanges'
import type { DeviceList, DeviceRequest } from '@/api/clientApi'
import { useApi } from '@/api/context'
import { DEVICES_KEY, meQuery } from '@/api/queries'
import { approvalPlanOf, approveRequest } from '@/device/approve'
import { claimOf, holdFor } from '@/device/custody'
import type { DeviceKey } from '@/device/deviceKey'
import { deviceWriteFailure } from '@/device/deviceWriteFailure'
import { useOrgLabel } from '@/device/orgLabel'
import { viaOf } from '@/device/via'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { completeOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { isHeldFor } from '@/rootchange/held'
import { useToast } from '@/shared/Toasts'
import { Alert, AlertDescription } from '@/shared/ui/alert'
import { Command } from '@/shared/ui/command'
import { SaveButton } from '@/shared/ui/save-button'
import { Info } from '@/shared/ui/info'
import { Trouble } from '../parts/Trouble'
import { LoadedPicture } from './LoadedPicture'
import { PairingCode } from './PairingCode'
import '@/i18n/areas/deviceCustody'
import '@/i18n/areas/devicesPage'
import '@/i18n/areas/settingsSigners'

/** The sign-in a request came with. It stays in view: it is the one thing told of a request that the new device does not say of itself. */
function CameFrom({ request }: { request: DeviceRequest }) {
  const text = useI18n().t.deviceCustody.via
  const via = viaOf(request)
  return <p className="signers-why">{via.kind === 'access' ? text.access(via.email) : via.kind === 'oidc' ? text.oidc(via.subject) : via.kind === 'local' ? text.local : via.kind === 'notRecorded' ? text.notRecorded : text.unknown}</p>
}

/** What else is told of a request: when it came, and what the new device says about where it keeps its key, as its word only. */
function AboutRequest({ request }: { request: DeviceRequest }) {
  const { t, fmt } = useI18n()
  const text = t.deviceCustody
  const claim = claimOf(request)
  return (
    <Info label={t.settingsSigners.aboutRequest(request.label)}>
      <span className="signers-said">
        <span>{t.devicesPage.requestedAt(fmt.relative(request.requestedAt, t.time.justNow))}</span>
        {claim.status === 'unknown' ? null : <span>{claim.status === 'claims' ? text.claims(text.where[claim.custody]) : text.claimsNothing}</span>}
      </span>
    </Info>
  )
}

/** Before the press: that this device's key does not reach for it alone, or that this screen cannot approve it at all. */
function Beforehand({ request, deviceKey, list }: { request: DeviceRequest; deviceKey: DeviceKey; list: DeviceList }) {
  const { t } = useI18n()
  const text = t.deviceCustody
  const hold = holdFor(list, deviceKey.publicKey, request)
  if (claimOf(request).status === 'unknown') return <p><Trouble what={t.settingsSigners.cannotApprove}>{text.claimsUnknown}</Trouble></p>
  if (hold === undefined) return null
  return (
    <p>
      {t.settingsSigners.rootToo} <Info label={t.settingsSigners.whyRootToo}>{text.holdsHere(text.where[hold.signer], text.where[hold.added])}</Info>
    </p>
  )
}

/** Before the tap: the orgs this approval adds the device to, and the orgs where it will still wait for a device of theirs. */
function ApprovalPlan({ list, request, deviceKey }: { list: DeviceList; request: DeviceRequest; deviceKey: DeviceKey }) {
  const { t } = useI18n()
  const labelOf = useOrgLabel()
  const plan = approvalPlanOf(list, request, deviceKey.publicKey)
  const names = (orgs: readonly string[]): string => orgs.map(labelOf).join(', ')
  const added = names(plan.adds.map((one) => one.org))
  return (
    <>
      {plan.adds.length === 0 ? null : <p className="signers-why">{plan.waits.length > 0 ? t.devicesPage.plan.adds(added) : t.settingsSigners.effect(added, request.label)}</p>}
      {plan.waits.length === 0 ? null : <p className="signers-why">{t.devicesPage.plan.waits(names(plan.waits))}</p>}
    </>
  )
}

interface Props {
  request: DeviceRequest
  deviceKey: DeviceKey
  list: DeviceList
}

function useApproval({ request, deviceKey, list }: Props) {
  const { t } = useI18n()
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
  return { confirm, held, viewer, pendingWords }
}

function Held({ request, messages, pendingWords }: { request: DeviceRequest; messages: readonly string[]; pendingWords: string }) {
  const { t } = useI18n()
  const waits = messages.includes(pendingWords)
  return (
    <>
      <div>
        <h4 className="signers-head">
          <span>{waits ? t.settingsSigners.waitingRoot(request.label) : t.settingsSigners.asks(request.label)}</span>
          <AboutRequest request={request} />
        </h4>
        <CameFrom request={request} />
      </div>
      <div role="status">
        {[...new Set(messages)].map((message) => (
          <p key={message}>{message === pendingWords ? t.settingsSigners.finish : message}</p>
        ))}
      </div>
      {waits ? <Command>agency root-sign</Command> : null}
    </>
  )
}

/** A code stays with its warning and confirmation until the request has been approved. */
export function RequestCard({ request, deviceKey, list }: Props) {
  const { t } = useI18n()
  const { confirm, held, viewer, pendingWords } = useApproval({ request, deviceKey, list })
  const claim = claimOf(request)
  return (
    <li className="signers-card">
      {held.length > 0 ? <Held request={request} messages={held} pendingWords={pendingWords} /> : (
        <>
          <div>
            <h4 className="signers-head">
              <span>{t.settingsSigners.asks(request.label)}</span>
              <AboutRequest request={request} />
            </h4>
            <CameFrom request={request} />
            <ApprovalPlan list={list} request={request} deviceKey={deviceKey} />
          </div>
          <LoadedPicture asks={{ name: request.label, shape: claim.status === 'claims' && claim.custody === 'hardware' ? 'phone' : 'browser' }} agrees={{ shape: 'browser' }} />
          <div>
            <p>{t.settingsSigners.compare(request.label)}</p>
            <PairingCode code={request.pairingCode} label={t.devicesPage.codeOf(request.label)} />
          </div>
          <Alert>
            <Icon name="info" />
            <AlertDescription><p>{t.devicesPage.compare}</p><p>{t.deviceCustody.codeIsTheCheck}</p></AlertDescription>
          </Alert>
          <Beforehand request={request} deviceKey={deviceKey} list={list} />
          <SaveButton
            type="button"
            status={confirm.status}
            words={{ idle: t.devicesPage.confirm, pending: t.devicesPage.confirming, success: t.settingsSigners.approved, error: t.settingsSigners.retry }}
            disabled={confirm.isPending || viewer === undefined || held.length > 0 || claim.status === 'unknown'}
            onClick={() => confirm.mutate()}
          />
        </>
      )}
      {confirm.error === null ? null : <p className="signers-error" role="alert">{deviceWriteFailure(t, t.devicesPage.confirmFailed, confirm.error)}</p>}
    </li>
  )
}
