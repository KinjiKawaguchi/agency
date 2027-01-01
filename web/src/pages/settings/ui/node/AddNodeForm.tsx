import { useId, useState, type FormEvent } from 'react'
import { useI18n } from '@/i18n'
import { MAX_NODE_LABEL, parseNodeAddress, type HomeNodes, type ListedNode, type ParsedAddress } from '@/entities/node/home-node'
import { Button } from '@/shared/ui/button'
import { Field, FieldError, FieldLabel } from '@/shared/ui/field'
import { Input } from '@/shared/ui/input'
import { nodeRefusalOf, type NodeRefusal } from '../../model/nodeRefusal'
import '@/i18n/areas/settingsNode'

type Problem = Extract<ParsedAddress, { ok: false }>['reason'] | NodeRefusal

export interface AddNodeFormProps {
  /** What the owner keeps, and the list as it is shown: some addresses cannot be added to it. */
  nodes: HomeNodes
  listed: readonly ListedNode[]
  onAdd: (name: string, origin: string) => void
  onDone: () => void
}

/** The address of one more home node, and the name it goes by in the list; without one it is its address. */
export function AddNodeForm({ nodes, listed, onAdd, onDone }: AddNodeFormProps) {
  const text = useI18n().t.settingsNode
  const id = useId()
  const [name, setName] = useState('') /* stand-in-ok(device): a form the viewer fills in */
  const [address, setAddress] = useState('') /* stand-in-ok(device): a form the viewer fills in */
  const [problem, setProblem] = useState<Problem>()
  const add = (event: FormEvent): void => {
    event.preventDefault()
    const parsed = parseNodeAddress(address)
    if (!parsed.ok) return setProblem(parsed.reason)
    const refusal = nodeRefusalOf(nodes, listed, parsed.origin, window.location.origin)
    if (refusal !== undefined) return setProblem(refusal)
    onAdd(name, parsed.origin)
    onDone()
  }
  return (
    <form className="settings-node-form" onSubmit={add} noValidate>
      <Field data-invalid={problem !== undefined || undefined}>
        <FieldLabel htmlFor={`${id}-address`}>{text.address}</FieldLabel>
        <Input
          id={`${id}-address`}
          autoFocus
          inputMode="url"
          autoCapitalize="none"
          autoCorrect="off"
          spellCheck={false}
          value={address}
          placeholder="https://agency.example.com"
          aria-invalid={problem !== undefined}
          aria-describedby={problem === undefined ? undefined : `${id}-problem`}
          onChange={(event) => {
            setAddress(event.target.value)
            setProblem(undefined)
          }}
        />
        {problem === undefined ? null : <FieldError id={`${id}-problem`}>{text.problems[problem]}</FieldError>}
      </Field>
      <Field>
        <FieldLabel htmlFor={`${id}-name`}>{text.nameIfAny}</FieldLabel>
        <Input id={`${id}-name`} value={name} maxLength={MAX_NODE_LABEL} onChange={(event) => setName(event.target.value)} />
      </Field>
      <div className="settings-node-buttons">
        <Button type="submit">{text.addNow}</Button>
        <Button variant="ghost" onClick={onDone}>
          {text.cancel}
        </Button>
      </div>
    </form>
  )
}
