import type { OrgMember } from '@/api/clientApi'
import { deviceIdOf } from '@/shared/public-key'
import { useDeviceKey } from '@/entities/device-key'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Badge } from '@/shared/ui/badge'
import { Info } from '@/shared/ui/info'
import '@/i18n/areas/members'
import { deviceAge } from './deviceAge'

/**
 * What one signs with, a line for each browser and app, and why they cannot sign in yet where this node knows that. The browser that shows it is marked on the viewer's own row alone: the id of
 * its key under somebody else's name would say nothing about this browser. While its key is read, or where it has none, nothing is marked.
 */
export function MemberDetails({ member, isViewer }: { member: OrgMember; isViewer: boolean }) {
  const text = useI18n().t.members
  const key = useDeviceKey()
  const here = isViewer && key.status === 'ready' ? deviceIdOf(key.key.pairingCode) : undefined
  return (
    <ul className="mb-details" aria-label={text.signsWith}>
      {member.devices.map((device) => (
        <DeviceLine key={device.id} device={device} isHere={device.id === here} />
      ))}
      {member.devices.length === 0 ? <li className="mb-no-device">{text.noDevices}</li> : null}
      {member.hasSignIn === false ? (
        <li>
          <Info label={text.signIn.about} said={text.signIn.unset}>
            {text.signIn.why}
          </Info>
        </li>
      ) : null}
    </ul>
  )
}

function DeviceLine({ device, isHere }: { device: OrgMember['devices'][number]; isHere: boolean }) {
  const { t, fmt } = useI18n()
  const text = t.members
  const ago = deviceAge(device.addedAt, fmt.relative, text.deviceAge)
  return (
    <li>
      <Icon name="devices" />
      <span className="mb-device">{device.label}</span>
      {isHere ? <Badge variant="secondary">{text.thisBrowser}</Badge> : null}
      <span className="mb-device-facts">
        <span>{text.keyKinds[device.keyKind]}</span>
        <span>{ago === '' ? text.addedNow : text.added(ago)}</span>
      </span>
    </li>
  )
}
