import type { CSSProperties } from 'react'
import { useI18n } from '../i18n'
import { Icon } from '../icons/Icon'
import '../i18n/areas/recoveryPage'
import './recoveryPicture.css'

/** Made up, and the same for everybody: the words of a key never come to a client. */
const LINES = [
  { number: 1, word: 'maple' },
  { number: 2, word: 'river' },
  { number: 3, word: 'candle' },
  { number: 4, word: 'orbit' },
  { number: 5, word: 'velvet' },
  { number: 24, word: 'harbor' },
] as const

/** A line comes after the one above it, and the last one stands after a gap. */
const placeOf = (line: number) => ({ 'data-gap': line === LINES.length - 1 ? '' : undefined, style: { '--at': line } as CSSProperties })

/** What the words are for, as one moving picture: they come up in the terminal, are written on paper, and later bring the org to a new machine. */
export function RecoveryPicture() {
  const { picture } = useI18n().t.recoveryPage
  return (
    <div className="rp-box">
      <div className="rp" role="img" aria-label={picture.label}>
        <figure>
          <figcaption className="rp-turns">
            <span data-turn="make">{picture.here}</span>
            <span data-turn="use">{picture.there}</span>
          </figcaption>
          <div className="rp-frame">
            <span className="rp-bar">
              <i />
              <i />
              <i />
              <em>{picture.terminal}</em>
            </span>
            <div className="rp-turns rp-screen">
              <div data-turn="make">
                <code>$ agency root-recovery</code>
                {LINES.map(({ number, word }, line) => (
                  <code key={number} {...placeOf(line)}>
                    <i>{number}.</i>
                    {word}
                  </code>
                ))}
              </div>
              <div data-turn="use">
                <code>$ agency root-recover</code>
                {LINES.map(({ number, word }, line) => (
                  <code key={number} {...placeOf(line)}>
                    <i>{number}.</i>
                    {'•'.repeat(word.length)}
                  </code>
                ))}
                <b>
                  <Icon name="check" />
                  {picture.moved}
                </b>
              </div>
            </div>
          </div>
        </figure>
        <span className="rp-between">
          <Icon name="back" />
        </span>
        <figure>
          <figcaption>{picture.paper}</figcaption>
          <div className="rp-paper">
            {LINES.map(({ number, word }, line) => (
              <span key={number} {...placeOf(line)}>
                <i>{number}.</i>
                <b>{word}</b>
              </span>
            ))}
          </div>
        </figure>
      </div>
    </div>
  )
}
