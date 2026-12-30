import type { Device, DeviceList } from '@/api/clientApi'
import { custodyOf, isCustody } from '@/device/custody'
import type { DeviceKey } from '@/device/deviceKey'
import type { Keeping } from '@/device/keyKeeping'
import { useI18n } from '@/i18n'
import { printable } from '@/shared/printable'
import { Badge } from '@/shared/ui/badge'
import { Info } from '@/shared/ui/info'
import { PairingCode } from './PairingCode'
import { RemoveDevice } from './RemoveDevice'
import { RenameDevice } from './RenameDevice'
import '@/i18n/areas/deviceCustody'
import '@/i18n/areas/devicesPage'
import '@/i18n/areas/settingsSigners'

/** One browser or app that signs: its name, what is known of it behind the ⓘ, and the ways to rename and to remove it. */
export function SignerRow({ device, list, ownKey, keeping }: { device: Device; list: DeviceList; ownKey: DeviceKey; keeping: Keeping }) {
  const { t, fmt } = useI18n()
  const text = t.settingsSigners
  const isHere = device.publicKey === ownKey.publicKey
  const { where } = t.deviceCustody
  return (
    <div className="signers-row">
      <div className="signers-name">
        <b>{device.label}</b>
        {isHere ? <Badge variant="secondary">{t.devicesPage.thisOne}</Badge> : null}
        <Info label={text.about(device.label)}>
          <dl className="signers-facts">
            <dt>{text.added}</dt>
            <dd>{fmt.dateTime(device.addedAt)}</dd>
            <dt>{text.key}</dt>
            <dd>{device.custody === undefined ? text.countsAs(where[custodyOf(device)]) : isCustody(device.custody) ? where[device.custody] : printable(String(device.custody))}</dd>
            <dt>{text.id}</dt>
            <dd>{device.id}</dd>
          </dl>
          {isHere ? (
            <span className="signers-said">
              <PairingCode code={ownKey.pairingCode} label={t.devicesPage.codeLabel} />
              <span>{text.clearingSiteData}</span>
              {keeping === 'kept' ? null : <span>{text.keyMayBeRemoved}</span>}
            </span>
          ) : null}
        </Info>
      </div>
      <RenameDevice device={device} list={list} ownKey={ownKey} />
      <RemoveDevice device={device} list={list} ownKey={ownKey} />
    </div>
  )
}
