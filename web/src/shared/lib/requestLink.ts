import { useRouterState } from '@tanstack/react-router'
import { stateOfStep, useSteps } from './steps'

/** A request replaces the open one in the inbox. Elsewhere Back undoes opening the side panel, including after it changed requests. */
export function useRequestLink(item: string) {
  const steps = useSteps()
  const { pathname, search } = useRouterState({ select: (state) => state.location })
  if (pathname === '/' || pathname === '/desk' || pathname === '/desk/') return { to: '/desk', search: { item } } as const
  const isOpen = typeof search.request === 'string' && search.request !== ''
  return { to: '.', search: { ...search, request: item }, replace: isOpen, resetScroll: false, ...stateOfStep({ isStep: !isOpen || steps.isStep }) } as const
}
