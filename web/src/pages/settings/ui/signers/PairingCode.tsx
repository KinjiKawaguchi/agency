/** The code of one browser or app, to compare on both screens. */
export const PairingCode = ({ code, label }: { code: string; label: string }) => (
  <span className="signers-code" aria-label={label}>
    {code}
  </span>
)
