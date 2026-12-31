/** Plain text as it is read: a blank line parts two paragraphs, and any other line break stays where the author put it. */
export function Paragraphs({ text }: { text: string }) {
  const parts = text.split(/\n\s*\n/).filter((part) => part.trim() !== '')
  return (
    <div className="inbox-paragraphs">
      {parts.map((part, index) => (
        <p key={index} className="inbox-post-text">
          {part}
        </p>
      ))}
    </div>
  )
}
