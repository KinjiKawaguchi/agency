import { useMutation, useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState, type SyntheticEvent } from 'react'
import { isAnswerLost } from '../api/answerLost'
import { seatClaimsCalls } from '../api/calls/seatClaims'
import { useApi } from '../api/context'
import { DecideSheet } from '../desk/inbox/DecideSheet'
import { useI18n } from '../i18n'
import { linkFailureText } from './claimRules'
import '../i18n/areas/members'

interface Props {
  org: string
  seat: { id: string; label: string }
  onClose: () => void
}

/**
 * The sheet that makes one seat's claim link: the address, then the link to copy. The link is a secret the node answers once, so it is kept only while the sheet is open: not in the
 * query cache, nor in storage.
 */
export function ClaimLinkSheet({ org, seat, onClose }: Props) {
  const { t } = useI18n()
  const text = t.members.link
  const api = useApi()
  const queries = useQueryClient()
  const [email, setEmail] = useState('') /* stand-in-ok(device): the address the owner types */
  const make = useMutation({
    mutationFn: (address: string) => api.calls(seatClaimsCalls).makeClaimLink(org, seat.id, address),
    // With no answer the node may have made the link: what it says now is read, and nothing is said of the answer.
    onError: (error) => (isAnswerLost(error) ? queries.invalidateQueries({ queryKey: ['claims'] }) : undefined),
    retry: false,
    gcTime: 0,
  })
  const submit = (event: SyntheticEvent) => {
    event.preventDefault()
    if (email.trim() !== '' && !make.isPending) make.mutate(email.trim())
  }
  const made = make.data
  return (
    <DecideSheet title={seat.label} onClose={onClose}>
      {made === undefined ? (
        <form className="mb-link-form" onSubmit={submit} noValidate>
          <label>
            <span>{text.email}</span>
            <input
              type="email"
              value={email}
              disabled={make.isPending}
              data-autofocus
              onChange={(event) => {
                setEmail(event.target.value)
                make.reset()
              }}
            />
          </label>
          {make.isError && !isAnswerLost(make.error) ? <p className="mb-failure" role="alert">{linkFailureText(t, make.error)}</p> : null}
          <button type="submit" className="btn primary" disabled={make.isPending || email.trim() === ''}>
            {text.make}
          </button>
        </form>
      ) : (
        <MadeLink link={made.link} isLocalOnly={made.localOnly} />
      )}
    </DecideSheet>
  )
}

function MadeLink({ link, isLocalOnly }: { link: string; isLocalOnly: boolean }) {
  const { t } = useI18n()
  const text = t.members.link
  const copy = useRef<HTMLButtonElement>(null)
  // The sheet put the focus in the form, which is gone now: the next thing to press takes it.
  useEffect(() => copy.current?.focus(), [])
  return (
    <>
      <p className="mb-link">{link}</p>
      {isLocalOnly ? <p>{text.localOnly}</p> : null}
      {/* A browser with no clipboard leaves the link to be selected by hand. */}
      <button type="button" className="btn primary" ref={copy} onClick={() => void navigator.clipboard?.writeText(link).catch(() => undefined)}>
        {text.copy}
      </button>
    </>
  )
}
