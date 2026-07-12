// A bordered surface panel — the base for list rows, drive/format picker
// cards, and settings sections. `selected` swaps to the highlighted variant
// used by the recovery wizard's pickable cards.
export function Card({ selected, interactive, padding = 16, radius = 14, onClick, style, children }) {
  return (
    <div
      onClick={onClick}
      style={{
        border: selected ? '2px solid var(--brand)' : '1px solid var(--line)',
        borderRadius: radius,
        background: selected ? 'var(--sand)' : 'var(--surface)',
        padding,
        cursor: interactive ? 'pointer' : undefined,
        ...style,
      }}
    >
      {children}
    </div>
  );
}
