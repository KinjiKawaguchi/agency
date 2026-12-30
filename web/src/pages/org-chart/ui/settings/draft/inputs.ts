import { useEffect } from 'react'
import { printable } from '@/shared/printable'

export function validName(value: string): boolean {
  return value.trim().length > 0 && [...value].length <= 80 && printable(value) === value && !/\p{Cs}/u.test(value)
}

export function useGuard(dirty: boolean) {
  useEffect(() => {
    if (!dirty) return
    const warn = (event: BeforeUnloadEvent) => {
      event.preventDefault()
      event.returnValue = true
    }
    window.addEventListener('beforeunload', warn)
    return () => window.removeEventListener('beforeunload', warn)
  }, [dirty])
}
