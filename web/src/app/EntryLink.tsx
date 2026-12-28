import { useLinkProps } from '@tanstack/react-router'
import type { ComponentProps } from 'react'
import type { PagePath } from './navGroups'

type EntryLinkProps = Omit<ComponentProps<'a'>, 'href' | 'ref'> & { to: PagePath }

/** The link of an entry. What it says of the open page is given to it: the router would call an entry the open page wherever its address is, also where a row under the entry is that page. */
export function EntryLink({ to, children, 'aria-current': current, ...rest }: EntryLinkProps) {
  const link = useLinkProps({ ...rest, to, activeOptions: { exact: true } })
  return (
    <a {...link} aria-current={current}>
      {children}
    </a>
  )
}
