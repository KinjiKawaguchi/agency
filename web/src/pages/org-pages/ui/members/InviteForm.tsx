import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useEffect, useId, useRef, useState, type SyntheticEvent } from 'react'
import { isAnswerLost } from '@/api/answerLost'
import { seatClaimsCalls } from '@/api/calls/seatClaims'
import { useApi } from '@/api/context'
import { useI18n } from '@/i18n'
import { Button } from '@/shared/ui/button'
import { Field, FieldError, FieldLabel } from '@/shared/ui/field'
import { Input } from '@/shared/ui/input'
import { linkFailureText } from '../approvals/claimRules'
import '@/i18n/areas/members'

interface Props {
  org: string
  seat: { id: string; label: string }
}

/**
 * Makes one seat's claim link: the address, then the link to copy. The link is a secret the node answers once, so it is kept only while the form is open: not in the query cache, nor in
 * storage.
 */
export function InviteForm({ org, seat }: Props) {
  const { t } = useI18n()
  const text = t.members.link
  const api = useApi()
  const queries = useQueryClient()
  const id = useId()
  const [email, setEmail] = useState('') /* stand-in-ok(device): the address the owner types */
  const make = useMutation({
    mutationFn: (address: string) => api.calls(seatClaimsCalls).makeClaimLink(org, seat.id, address),
    // With no answer the node may have made the link: what it says now is read, and nothing is said of the answer.
    onError: (error) => (isAnswerLost(error) ? queries.invalidateQueries({ queryKey: ['claims'] }) : undefined),
    retry: false,
    gcTime: 0,
  })
  const submit = (event: SyntheticEvent<HTMLFormElement>) => {
    event.preventDefault()
    if (email.trim() === '' || make.isPending) return
    // What had the keyboard is disabled while the link is made: the form holds it, so that Escape still reaches it.
    event.currentTarget.focus()
    make.mutate(email.trim())
  }
  if (make.data !== undefined) return <MadeLink link={make.data.link} isLocalOnly={make.data.localOnly} />
  const problem = make.isError && !isAnswerLost(make.error) ? linkFailureText(t, make.error) : undefined
  return (
    <form tabIndex={-1} className="mb-invite" aria-label={t.members.invite(seat.label)} onSubmit={submit} noValidate>
      <Field data-invalid={problem !== undefined || undefined}>
        <FieldLabel className="mb-required" htmlFor={id}>
          {text.email}
        </FieldLabel>
        <Input
          id={id}
          type="email"
          required
          autoFocus
          value={email}
          disabled={make.isPending}
          aria-invalid={problem !== undefined}
          aria-describedby={problem === undefined ? undefined : `${id}-problem`}
          onChange={(event) => {
            setEmail(event.target.value)
            make.reset()
          }}
        />
        {problem === undefined ? null : <FieldError id={`${id}-problem`}>{problem}</FieldError>}
      </Field>
      <Button type="submit" disabled={make.isPending || email.trim() === ''}>
        {text.make}
      </Button>
    </form>
  )
}

function MadeLink({ link, isLocalOnly }: { link: string; isLocalOnly: boolean }) {
  const text = useI18n().t.members.link
  const copy = useRef<HTMLButtonElement>(null)
  // The form had the focus and is gone now: the next thing to press takes it.
  useEffect(() => copy.current?.focus(), [])
  return (
    <div className="mb-invite">
      <p className="mb-link">{link}</p>
      {isLocalOnly ? <p>{text.localOnly}</p> : null}
      <p className="mb-send">{text.send}</p>
      {/* In sight before the form is closed, not behind a mark: closing it lets go of the link. */}
      <p className="mb-send">{text.once}</p>
      {/* A browser with no clipboard leaves the link to be selected by hand. */}
      <Button ref={copy} onClick={() => void navigator.clipboard?.writeText(link).catch(() => undefined)}>
        {text.copy}
      </Button>
    </div>
  )
}
