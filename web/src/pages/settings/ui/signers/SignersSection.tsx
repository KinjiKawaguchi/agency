import { useApi } from '@/api/context'
import type { DeviceList } from '@/api/clientApi'
import { DEVICES_LIVE_MS, devicesQuery } from '@/api/queries'
import { deviceKeyCapabilities, type DeviceKey } from '@/device/deviceKey'
import { enrollmentOf, requestsFromOthers } from '@/device/enrollment'
import { useKeyKeeping } from '@/device/keyKeeping'
import { useDeviceKey } from '@/device/useDeviceKey'
import { useI18n } from '@/i18n'
import { useRead } from '@/reading/useRead'
import { Section } from '../parts/Section'
import { Trouble } from '../parts/Trouble'
import { WaitingRows } from '../parts/WaitingRows'
import { MissingOrgs, OwnBrowser } from './OwnBrowser'
import { RequestCard } from './RequestCard'
import { SignerRow } from './SignerRow'
import './signers.css'
import '@/i18n/areas/devicesPage'
import '@/i18n/areas/settingsSigners'

/** The ones that ask to be added, for this browser to approve: nothing while none does. */
function Requests({ deviceKey, list }: { deviceKey: DeviceKey; list: DeviceList }) {
  const { t } = useI18n()
  const requests = requestsFromOthers(list, deviceKey.publicKey)
  if (requests.length === 0) return null
  return (
    <Section title={t.settingsSigners.waiting} icon="clock">
      <ul className="signers-requests">
        {requests.map((request) => (
          <RequestCard key={request.publicKey} request={request} deviceKey={deviceKey} list={list} />
        ))}
      </ul>
    </Section>
  )
}

function Added({ deviceKey, list }: { deviceKey: DeviceKey; list: DeviceList }) {
  const { t } = useI18n()
  const seen = new Map(list.orgs.flatMap((org) => org.devices).map((device) => [device.id, device]))
  const enrollment = enrollmentOf(deviceKey.publicKey, list)
  const kept = useKeyKeeping({ isEnrolled: enrollment.status === 'enrolled' })
  return (
    <Section title={t.settingsSigners.listed} icon="devices">
      <ul className="settings-rows">
        {[...seen.values()].map((device) => (
          <SignerRow key={device.id} device={device} list={list} ownKey={deviceKey} keeping={kept.keeping} />
        ))}
      </ul>
      {enrollment.status === 'enrolled' && enrollment.lacking.length > 0 ? <MissingOrgs deviceKey={deviceKey} list={list} orgs={enrollment.lacking} isAsked={enrollment.request !== undefined} onAsk={kept.ask} /> : null}
    </Section>
  )
}

function WithDeviceKey({ deviceKey }: { deviceKey: DeviceKey }) {
  const { t } = useI18n()
  const api = useApi()
  // While this screen is open the list is read every few seconds (not in a hidden tab), so a device that asks to be added, or that was approved, shows up by itself.
  const devices = useRead(devicesQuery(api, DEVICES_LIVE_MS))
  // Until the node has given the list, a bar stands for each line of it: the heading is a fixed word. A failed read is the row's (signersRow.tsx).
  if (devices.status !== 'complete') {
    return (
      <Section title={t.settingsSigners.listed} icon="devices">
        <WaitingRows count={3} />
      </Section>
    )
  }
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
    <Section title={t.devicesPage.thisDevice} icon="display">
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
  if (key.status === 'loading') return <p className="muted">{t.devicesPage.loading}</p>
  if (key.status === 'unsupported') return <Unsupported />
  if (key.status === 'failed') return <p className="empty" role="alert">{t.devicesPage.failed(key.reason)}</p>
  return <WithDeviceKey deviceKey={key.key} />
}
