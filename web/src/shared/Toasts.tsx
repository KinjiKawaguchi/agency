import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import './toasts.css'

export type ToastTone = 'info' | 'error'

interface Toast {
  id: number
  message: string
  tone: ToastTone
}

const LIFETIME_MS: Record<ToastTone, number> = { info: 4500, error: 8000 }

interface Toasts {
  show: (message: string, tone?: ToastTone) => void
  forget: () => void
}

const ToastContext = createContext<Toasts | null>(null)

export function ToastProvider({ children }: { children: ReactNode }) {
  const [toasts, setToasts] = useState<readonly Toast[]>([]) /* stand-in-ok(device): the notices shown by this page */

  // The timers that take the notices away: a notice that is still up when the page goes is not taken away by a timer that outlives it.
  const timers = useRef(new Set<number>())
  useEffect(() => {
    const pending = timers.current
    return () => {
      for (const timer of pending) window.clearTimeout(timer)
      pending.clear()
    }
  }, [])

  const show = useCallback((message: string, tone: ToastTone = 'info') => {
    const id = Date.now() + Math.random()
    setToasts((current) => [...current, { id, message, tone }])
    const timer = window.setTimeout(() => {
      timers.current.delete(timer)
      setToasts((current) => current.filter((toast) => toast.id !== id))
    }, LIFETIME_MS[tone])
    timers.current.add(timer)
  }, [])

  const value = useMemo(() => ({ show, forget: () => setToasts([]) }), [show])
  return (
    <ToastContext.Provider value={value}>
      {children}
      <div className="toasts" role="status" aria-live="polite">
        {toasts.map((toast) => (
          <div key={toast.id} className={`toast ${toast.tone}`}>
            {toast.message}
          </div>
        ))}
      </div>
    </ToastContext.Provider>
  )
}

function useToasts(): Toasts {
  const toasts = useContext(ToastContext)
  if (toasts === null) throw new Error('useToast must be used inside ToastProvider')
  return toasts
}

export const useToast = (): Toasts['show'] => useToasts().show

/** Takes every notice away that is up: they were for the account that was on the page. */
export const useForgetToasts = (): Toasts['forget'] => useToasts().forget
