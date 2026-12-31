import { useMemo, type ReactNode } from 'react'
import { useApi } from '@/api/context'
import type { Device, DeviceList, DeviceRequest } from '@/api/clientApi'
import { DEVICES_LIVE_MS, devicesQuery } from '@/api/queries'
import { deviceKeyCapabilities, type DeviceKey } from '@/device/deviceKey'
import { enrollmentOf, requestsFromOthers } from '@/device/enrollment'
import { useKeyKeeping } from '@/device/keyKeeping'
import { useDeviceKey } from '@/device/useDeviceKey'
import { useI18n } from '@/i18n'
import { useRead } from '@/reading/useRead'
import { WaitingRows } from '@/shared/ui/waiting-rows'
import { MovingPart, MovingRows } from '../parts/MovingRows'
import { Section } from '../parts/Section'
import { Trouble } from '../parts/Trouble'
import { MissingOrgs, OwnBrowser } from './OwnBrowser'
import { RequestCard } from './RequestCard'
import { SignerRow } from './SignerRow'
import './signers.css'
import '@/i18n/areas/devicesPage'
import '@/i18n/areas/settingsSigners'

const requestKey = (request: DeviceRequest): string => request.publicKey
const deviceKeyOf = (device: Device): string => device.id

/** The ones that ask to be added, for this browser to approve: nothing while none does. */
function Requests({ deviceKey, list }: { deviceKey: DeviceKey; list: DeviceList }) {
  const { t } = useI18n()
  const requests = requestsFromOthers(list, deviceKey.publicKey)
  return (
    <MovingPart isThere={requests.length > 0}>
      <Section title={t.settingsSigners.waiting} icon="clock">
        <MovingRows className="signers-requests" items={requests} keyOf={requestKey}>
          {(request) => <RequestCard request={request} deviceKey={deviceKey} list={list} />}
        </MovingRows>
      </Section>
    </MovingPart>
  )
}

function Added({ deviceKey, list }: { deviceKey: DeviceKey; list: DeviceList }) {
  const devices = useMemo(() => [...new Map(list.orgs.flatMap((org) => org.devices).map((device) => [device.id, device])).values()], [list])
  const enrollment = enrollmentOf(deviceKey.publicKey, list)
  const kept = useKeyKeeping({ isEnrolled: enrollment.status === 'enrolled' })
  return (
    <SignerList>
      <MovingRows items={devices} keyOf={deviceKeyOf}>
        {(device) => <SignerRow device={device} list={list} ownKey={deviceKey} keeping={kept.keeping} />}
      </MovingRows>
      {enrollment.status === 'enrolled' && enrollment.lacking.length > 0 ? <MissingOrgs deviceKey={deviceKey} list={list} orgs={enrollment.lacking} isAsked={enrollment.request !== undefined} onAsk={kept.ask} /> : null}
    </SignerList>
  )
}

/** The heading stays while the registered devices are loading or the read fails. */
export function SignerList({ children }: { children: ReactNode }) {
  const { t } = useI18n()
  return (
    <Section title={t.settingsSigners.listed} icon="devices">
      {children}
    </Section>
  )
}

function WithDeviceKey({ deviceKey }: { deviceKey: DeviceKey }) {
  const api = useApi()
  // While this screen is open the list is read every few seconds (not in a hidden tab), so a device that asks to be added, or that was approved, shows up by itself.
  const devices = useRead(devicesQuery(api, DEVICES_LIVE_MS))
  // A failed read is the row's (signersRow.tsx).
  if (devices.status !== 'complete') return <SignerList><WaitingRows count={3} /></SignerList>
  if (enrollmentOf(deviceKey.publicKey, devices.value).status !== 'enrolled') return <OwnBrowser deviceKey={deviceKey} list={devices.value} />
  return (
    <>
      <Requests deviceKey={deviceKey} list={devices.value} />
      <Added deviceKey={deviceKey} list={devices.value} />
    </>
  )
}

function Unsupported() {
  const { t } = useI18n()
  const found = deviceKeyCapabilities()
  const word = (has: boolean): string => (has ? t.devicesPage.yes : t.devicesPage.no)
  return (
    <Section title={t.devicesPage.thisDevice} icon="browser">
      <div className="signers-card" role="alert">
        <p className="signers-head">
          <Trouble what={t.settingsSigners.cannotSign}>
            <span className="signers-said">
              <span>{t.devicesPage.keyUnavailable}</span>
              <span>{t.devicesPage.capabilities(word(found.secureContext), word(found.webCrypto), word(found.indexedDb))}</span>
            </span>
          </Trouble>
        </p>
        <p className="signers-why">{t.devicesPage.unsupported}</p>
      </div>
    </Section>
  )
}

/** The browsers and apps that sign, as the settings show them: the ones that ask, the ones that are added, or how to add this one. */
export function SignersSection() {
  const { t } = useI18n()
  const key = useDeviceKey()
  if (key.status === 'loading') return <SignerList><WaitingRows count={3} /></SignerList>
  if (key.status === 'unsupported') return <Unsupported />
  if (key.status === 'failed') return <p className="empty" role="alert">{t.devicesPage.failed(key.reason)}</p>
  return <WithDeviceKey deviceKey={key.key} />
}
