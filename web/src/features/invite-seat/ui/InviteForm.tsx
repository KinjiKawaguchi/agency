import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useId, useState, type SyntheticEvent } from 'react'
import { isAnswerLost } from '@/api/answerLost'
import { seatClaimsCalls } from '@/api/calls/seatClaims'
import { useApi } from '@/api/context'
import { ApiError } from '@/api/errors'
import { invitationQuery } from '@/api/lazyQueries/members'
import { useI18n } from '@/i18n'
import type { Messages } from '@/i18n/en'
import { AlertMark } from '@/shared/ui/alert-mark'
import { Button } from '@/shared/ui/button'
import { Command } from '@/shared/ui/command'
import { Info } from '@/shared/ui/info'
import { Input } from '@/shared/ui/input'
import '@/i18n/areas/members'
import './invite.css'

interface Props {
  org: string
  seat: { id: string; label: string }
  /** The members page opens the form on request. A form already in view leaves focus alone. */
  autoFocus?: boolean
  /** An unread invitation offers no replacement, but an answer just received remains available to copy. */
  canMake?: boolean
}

function linkFailureText(t: Messages, error: unknown): string {
  const code = error instanceof ApiError ? error.code : undefined
  const { wrong } = t.members.link
  return code === 'claimEmailIsOwner' || code === 'claimEmailIsGuest' || code === 'invalid' ? wrong[code] : wrong.failed
}

function useMakeLink(org: string, seat: string) {
  const api = useApi()
  const queries = useQueryClient()
  const refresh = () => void queries.invalidateQueries({ queryKey: invitationQuery(api, org, seat).queryKey })
  return useMutation({
    mutationFn: (address: string) => api.calls(seatClaimsCalls).makeClaimLink(org, seat, address),
    // With no answer the node may have made the link: what it says now is read, and nothing is said of the answer.
    onSuccess: refresh,
    onError: (error) => {
      if (!isAnswerLost(error)) return
      refresh()
      return queries.invalidateQueries({ queryKey: ['claims'] })
    },
    retry: false,
    gcTime: 0,
  })
}

/**
 * Makes one seat's claim link: the address, then the link to copy. The link is a secret the node answers once, so it is kept only while the form is open: not in the query cache, nor in
 * storage.
 */
export function InviteForm({ org, seat, autoFocus = true, canMake = true }: Props) {
  const { t } = useI18n()
  const text = t.members.link
  const id = useId()
  const [email, setEmail] = useState('') /* stand-in-ok(device): the address the owner types */
  const make = useMakeLink(org, seat.id)
  const submit = (event: SyntheticEvent<HTMLFormElement>) => {
    event.preventDefault()
    if (!canMake || email.trim() === '' || make.isPending) return
    // What had the keyboard is disabled while the link is made: the form holds it, so that Escape still reaches it.
    event.currentTarget.focus()
    make.mutate(email.trim())
  }
  if (make.data !== undefined) return <MadeLink link={make.data.link} isLocalOnly={make.data.localOnly} />
  if (!canMake) return null
  const problem = make.isError && !isAnswerLost(make.error) ? linkFailureText(t, make.error) : undefined
  return (
    <form tabIndex={-1} className="mb-invite mb-form" aria-label={t.members.invite(seat.label)} onSubmit={submit} noValidate>
      <Input
        type="email"
        required
        autoFocus={autoFocus}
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
        <p id={id} className="invite-wrong" role="alert">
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
