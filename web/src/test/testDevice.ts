import type { Custody, DecisionAnswer } from '../api/clientApi'
import type { ApiClient } from '../api/client'
import { type DeviceKey, deviceKeyOf, generateKeyPair, type KeyStore } from '@/entities/device-key'
import { buildEnvelope, newEnvelopeId, signEnvelope } from '../features/sign-decision/model/envelope'
import { deviceIdOf } from '@/shared/public-key'
import { createMockNode } from '../mock/node'

// For the tests of the entities and the pages, which may not reach into a feature or into another entity.
export { buildEnvelope, deviceKeyOf, generateKeyPair, newEnvelopeId, signEnvelope }
/** The modules themselves, for a test that puts another signing in its place: of a decision, and of a message. */
export * as envelope from '../features/sign-decision/model/envelope'
export * as message from '../features/conversation/model/message'

/** One device key for the whole test file: making a key is cheap, but each test should not have to. */
const pair = await generateKeyPair()
export const TEST_DEVICE: DeviceKey = await deviceKeyOf(pair)
export const TEST_DEVICE_ID = deviceIdOf(TEST_DEVICE.pairingCode)

/** A store that already holds the test device's key, as a browser that was used before. */
export function testKeyStore(): KeyStore {
  return { load: () => Promise.resolve(pair), save: () => Promise.resolve() }
}

/** A mock node whose account already has the test device, so what a test does as the owner is accepted. */
export const createTestNode = (options: NonNullable<Parameters<typeof createMockNode>[0]> & { deviceCustody?: Custody } = {}): ReturnType<typeof createMockNode> => {
  const { deviceCustody, ...rest } = options
  return createMockNode({ ...rest, devices: [{ id: TEST_DEVICE_ID, label: 'Browser', publicKey: TEST_DEVICE.publicKey, ...(deviceCustody === undefined ? {} : { custody: deviceCustody }) }, ...(options.devices ?? [])] })
}

/** Decides as the test device would, straight at the node, for a test that needs decisions already made. */
export async function decideAsTestDevice(api: ApiClient, answer: DecisionAnswer, account = 'alice'): Promise<void> {
  const envelope = buildEnvelope({ answer, account, id: newEnvelopeId(), at: new Date() })
  await api.decideSigned(answer.org, answer.team, { envelope: await signEnvelope(TEST_DEVICE, TEST_DEVICE_ID, envelope), title: answer.title })
}
