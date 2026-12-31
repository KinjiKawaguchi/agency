// The names made from a public key, and bytes as text. The first script holds these with the device's key; what signs is apart, in `shared/signed-text`.
export { fromBase64, toBase64, toHex } from './bytes'
export { deviceIdOf, fingerprintOf, pairingCodeOf, publicKeyBytes } from './fingerprint'
