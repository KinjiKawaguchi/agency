// The key this browser holds and signs with, and what the node says of the device it stands for. Part of the first script: nothing here draws, or brings words or a stylesheet.
export { KeyStoreProvider } from './model/context'
export { claimOf, custodyOf, custodyToSign, holdFor, isCustody, THIS_BROWSER_CUSTODY, waitsForRoot } from './model/custody'
export { type DeviceKey, deviceKeyCapabilities, deviceKeyOf, generateKeyPair, type KeyStore } from './model/deviceKey'
export { custodyIn, deviceIdIn, enrollmentOf, orgsLacking, requestsFromOthers } from './model/enrollment'
export { type Keeping, useKeyKeeping } from './model/keyKeeping'
export { CannotSignError, SignatureFailedError, type SigningState, useDeviceCustody, useHasAskedToBeAdded, useSigningState } from './model/signingState'
export { DeviceKeyProvider, type DeviceKeyState, keyLoadsEnded, settledDeviceKey, useDeviceKey, useReplaceDeviceKey, useSettledDeviceKey } from './model/useDeviceKey'
export { useThisDeviceId } from './model/useThisDeviceId'
