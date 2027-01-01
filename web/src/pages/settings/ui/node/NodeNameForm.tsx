import { useId, useState, type FormEvent } from 'react'
import { useI18n } from '@/i18n'
import { MAX_NODE_LABEL } from '@/entities/node/home-node'
import { Button } from '@/shared/ui/button'
import { Field, FieldLabel } from '@/shared/ui/field'
import { Input } from '@/shared/ui/input'
import '@/i18n/areas/settingsNode'

/** What this browser calls the home node that is open. Saved empty, it goes by its address again. */
export function NodeNameForm({ name, onSave, onDone }: { name: string | undefined; onSave: (name: string) => void; onDone: () => void }) {
  const text = useI18n().t.settingsNode
  const id = useId()
  const [draft, setDraft] = useState(name ?? '') /* stand-in-ok(device): a form the viewer fills in */
  const save = (event: FormEvent): void => {
    event.preventDefault()
    onSave(draft)
    onDone()
  }
  return (
    <form className="settings-node-form" onSubmit={save}>
      <Field>
        <FieldLabel htmlFor={id}>{text.name}</FieldLabel>
        <Input id={id} autoFocus value={draft} placeholder={window.location.host} maxLength={MAX_NODE_LABEL} onChange={(event) => setDraft(event.target.value)} />
      </Field>
      <div className="settings-node-buttons">
        <Button type="submit">{text.save}</Button>
        <Button variant="ghost" onClick={onDone}>
          {text.cancel}
        </Button>
      </div>
    </form>
  )
}
