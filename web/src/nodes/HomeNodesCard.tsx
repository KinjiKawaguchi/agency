import { useId, useState, type FormEvent } from 'react'
import { useI18n } from '../i18n'
import { Button } from '../shared/ui/button'
import { Field, FieldDescription, FieldError, FieldLabel } from '../shared/ui/field'
import { Input } from '../shared/ui/input'
import { isNativeApp, parseNodeAddress, withNode, withoutNode, withSelfLabel, MAX_NODE_LABEL } from './homeNodes'
import { useHomeNodes } from './useHomeNodes'
import '../i18n/areas/devicesPage'

const REASONS = ['empty', 'not-an-address', 'needs-https', 'has-credentials'] as const

/**
 * The other home nodes of the owner's accounts, as links. A home node is an origin: this page never reads from
 * another one, so a link opens that node's own page, with its own sign-in and its own device key.
 * In the iPhone app the app's own switcher does this, so nothing is shown.
 */
export function HomeNodesCard() {
  const { t } = useI18n()
  const { nodes, listed, change } = useHomeNodes()
  const id = useId()
  const [label, setLabel] = useState('') /* stand-in-ok(device): a form the viewer fills in */
  const [address, setAddress] = useState('') /* stand-in-ok(device): a form the viewer fills in */
  const [problem, setProblem] = useState<(typeof REASONS)[number] | null>(null)
  if (isNativeApp()) return null
  const text = t.devicesPage.homeNodes
  const selfOrigin = window.location.origin

  const add = (event: FormEvent): void => {
    event.preventDefault()
    const parsed = parseNodeAddress(address)
    if (!parsed.ok) return setProblem(parsed.reason)
    change((current) => withNode(current, label, parsed.origin, selfOrigin))
    setLabel('')
    setAddress('')
    setProblem(null)
  }

  return (
    <section className="device-card" aria-labelledby="home-nodes">
      <h2 className="sub-head" id="home-nodes">{t.devices.homeNodeTitle}</h2>
      <p className="muted">{text.intro}</p>
      <Field className="device-form">
        <FieldLabel htmlFor={`${id}-self`}>{text.thisNode}</FieldLabel>
        <Input id={`${id}-self`} aria-describedby={`${id}-host`} value={nodes.self ?? '' /* stand-in-ok(device): the name the viewer gave this home node, kept on this device */} placeholder={window.location.host} maxLength={MAX_NODE_LABEL} onChange={(event) => change((current) => withSelfLabel(current, event.target.value))} />
        <FieldDescription id={`${id}-host`}>{text.thisHost(window.location.host)}</FieldDescription>
      </Field>
      {listed.length === 0 ? (
        <p className="muted">{text.none}</p>
      ) : (
        <ul className="device-list node-list">
          {listed.map((one) => (
            <li key={one.origin}>
              <a href={one.origin} rel="noopener noreferrer">{one.label}</a>
              <span className="muted">{new URL(one.origin).host}</span>
              {one.isFromNode ? (
                <span className="muted">{text.fromNode}</span>
              ) : (
                <button className="btn small" type="button" onClick={() => change((current) => withoutNode(current, one.origin))} aria-label={text.remove(one.label)}>
                  {text.removeShort}
                </button>
              )}
            </li>
          ))}
        </ul>
      )}
      <form className="device-form" onSubmit={add} noValidate>
        <Field>
          <FieldLabel htmlFor={`${id}-name`}>{text.name}</FieldLabel>
          <Input id={`${id}-name`} value={label} maxLength={MAX_NODE_LABEL} onChange={(event) => setLabel(event.target.value)} />
        </Field>
        <Field data-invalid={problem !== null}>
          <FieldLabel htmlFor={`${id}-address`}>{text.address}</FieldLabel>
          <Input
            id={`${id}-address`}
            inputMode="url"
            autoCapitalize="none"
            autoCorrect="off"
            spellCheck={false}
            value={address}
            placeholder="https://"
            aria-invalid={problem !== null}
            aria-describedby={problem === null ? undefined : `${id}-problem`}
            onChange={(event) => {
              setAddress(event.target.value)
              setProblem(null)
            }}
          />
          {problem === null ? null : <FieldError id={`${id}-problem`}>{text.problems[problem]}</FieldError>}
        </Field>
        <div>
          <Button type="submit">{text.add}</Button>
        </div>
      </form>
    </section>
  )
}
