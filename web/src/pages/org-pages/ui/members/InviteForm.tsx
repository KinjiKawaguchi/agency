import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useId, useState, type SyntheticEvent } from 'react'
import { isAnswerLost } from '@/api/answerLost'
import { seatClaimsCalls } from '@/api/calls/seatClaims'
import { useApi } from '@/api/context'
import { useI18n } from '@/i18n'
import { AlertMark } from '@/shared/ui/alert-mark'
import { Button } from '@/shared/ui/button'
import { Command } from '@/shared/ui/command'
import { Info } from '@/shared/ui/info'
import { Input } from '@/shared/ui/input'
import { linkFailureText } from '../approvals/claimRules'
import '@/i18n/areas/members'

interface Props {
  org: string
  seat: { id: string; label: string }
}

function useMakeLink(org: string, seat: string) {
  const api = useApi()
  const queries = useQueryClient()
  return useMutation({
    mutationFn: (address: string) => api.calls(seatClaimsCalls).makeClaimLink(org, seat, address),
    // With no answer the node may have made the link: what it says now is read, and nothing is said of the answer.
    onError: (error) => (isAnswerLost(error) ? queries.invalidateQueries({ queryKey: ['claims'] }) : undefined),
    retry: false,
    gcTime: 0,
  })
}

/**
 * Makes one seat's claim link: the address, then the link to copy. The link is a secret the node answers once, so it is kept only while the form is open: not in the query cache, nor in
 * storage.
 */
export function InviteForm({ org, seat }: Props) {
  const { t } = useI18n()
  const text = t.members.link
  const id = useId()
  const [email, setEmail] = useState('') /* stand-in-ok(device): the address the owner types */
  const make = useMakeLink(org, seat.id)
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
    <form tabIndex={-1} className="mb-invite mb-form" aria-label={t.members.invite(seat.label)} onSubmit={submit} noValidate>
      <Input
        type="email"
        required
        autoFocus
        aria-label={text.email}
        placeholder={text.email}
        value={email}
        disabled={make.isPending}
        aria-invalid={problem !== undefined}
        aria-describedby={problem === undefined ? undefined : id}
        onChange={(event) => {
          setEmail(event.target.value)
          make.reset()
        }}
      />
      <Button type="submit" disabled={make.isPending || email.trim() === ''}>
        {text.make}
      </Button>
      {problem === undefined ? null : (
        <p id={id} className="mb-wrong" role="alert">
          <AlertMark />
          {problem}
        </p>
      )}
    </form>
  )
}

function MadeLink({ link, isLocalOnly }: { link: string; isLocalOnly: boolean }) {
  const text = useI18n().t.members.link
  return (
    <div className="mb-invite">
      {/* The form had the focus and is gone now: the next thing to press takes it. */}
      <Command copy={text.copy} autoFocus>
        {link}
      </Command>
      {isLocalOnly ? <p>{text.localOnly}</p> : null}
      <Info label={text.about} said={text.send}>
        {text.why}
      </Info>
      {/* In sight before the form is closed, not behind a mark: closing it lets go of the link. */}
      <p>{text.once}</p>
    </div>
  )
}
