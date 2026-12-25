/** Tells the service worker that the viewer signed out, so that it deletes the files it kept. */
export function forgetKeptFiles(): void {
  if (typeof navigator === 'undefined' || !('serviceWorker' in navigator)) return
  navigator.serviceWorker.controller?.postMessage({ type: 'signed-out' })
}
