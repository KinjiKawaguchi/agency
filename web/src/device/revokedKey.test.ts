// @vitest-environment jsdom
import fc from 'fast-check'
import { createApiClient } from '../api/client'
import { deviceChangeCalls } from '../api/calls/deviceChanges'
import { ApiError } from '../api/errors'
import { isKeyRevoked } from './DevicesPage'

/** The error a refused device request throws, for a body of the node's. */
async function refusedWith(status: number, body: unknown): Promise<unknown> {
  const client = createApiClient(async () => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } }))
  return client.calls(deviceChangeCalls).requestDevice({ label: 'Browser', publicKey: 'key' }).then(
    () => undefined,
    (error: unknown) => error,
  )
}

describe('a refusal of a device request', () => {
  it('keeps the code the node wrote, and only deviceKeyRevoked is a revoked key', async () => {
    await fc.assert(
      fc.asyncProperty(fc.constantFrom(400, 409), fc.oneof(fc.string(), fc.constant('deviceKeyRevoked'), fc.integer(), fc.constant(null)), async (status, code) => {
        const error = await refusedWith(status, { error: 'refused', code })
        expect(error).toBeInstanceOf(ApiError)
        expect((error as ApiError).code).toBe(typeof code === 'string' ? code : undefined)
        expect(isKeyRevoked(error)).toBe(code === 'deviceKeyRevoked')
      }),
      { numRuns: 60 },
    )
  })

  it('is no revoked key without a code, or when it is not the node’s refusal', async () => {
    expect(isKeyRevoked(await refusedWith(409, { error: 'refused' }))).toBe(false)
    expect(isKeyRevoked(new Error('deviceKeyRevoked'))).toBe(false)
    expect(isKeyRevoked(undefined)).toBe(false)
  })
})
