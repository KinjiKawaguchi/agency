// The exact bytes that are signed. Nothing here knows a screen or an answer of the node. The mock node runs these files from the build's configuration.
export { canonicalJson, type Json } from './canonical'
export { claimRedeemText, newDocumentId, signatureToBase64, signDocument, signedText, type SignedKind, type Signer } from './signing'
export { timestampOf } from './time'
