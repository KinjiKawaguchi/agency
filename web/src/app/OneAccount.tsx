import { useQueryClient } from '@tanstack/react-query'
import { useLayoutEffect, useState, type ReactNode } from 'react'
import { useApi } from '@/api/context'
import { meQuery } from '@/api/queries'
import { completeOf, useRead } from '@/shared/reading'
import { useForgetToasts } from '@/shared/Toasts'

/**
 * The page of one account. Another one can come onto a page that stands, as after a sign-in in another tab: then all that was on the page goes with the first (an open form, an answer that is
 * held back, a message that could not be sent), what the node had told it is forgotten, and the page is drawn for the other one. Nothing is painted in between.
 */
export function OneAccount({ children }: { children: ReactNode }) {
  const client = useQueryClient()
  const me = meQuery(useApi())
  const account = completeOf(useRead(me))?.account.id
  const forgetToasts = useForgetToasts()
  const [drawnFor, setDrawnFor] = useState(account)
  const isOther = drawnFor !== undefined && account !== undefined && drawnFor !== account
  useLayoutEffect(() => {
    if (isOther) {
      forgetToasts()
      void client.resetQueries({ predicate: ({ queryKey }) => queryKey[0] !== me.queryKey[0] })
    }
    if (account !== undefined) setDrawnFor(account)
  }, [account])
  return isOther ? null : children
}
