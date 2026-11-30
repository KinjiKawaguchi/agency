/** The heading of a group of the inbox: its name and how many it holds (which stays when it is folded), and a button that folds it. */
export function GroupHead({ label, count, isFolded, onToggle }: { label: string; count: number; isFolded: boolean; onToggle: () => void }) {
  return (
    <h2 className="inbox-group-head">
      <button type="button" aria-expanded={!isFolded} onClick={onToggle}>
        <span className="inbox-chevron" aria-hidden="true">
          {isFolded ? '▸' : '▾'}
        </span>
        <span>{label}</span>
        <span className="count">{count}</span>
      </button>
    </h2>
  )
}
