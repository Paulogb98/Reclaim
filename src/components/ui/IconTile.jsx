// A small rounded box used everywhere as an icon backdrop: the header logo
// mark, list-row icons, drive/format icons, status dots in the repair list.
export function IconTile({
  size = 44,
  radius = 12,
  background = 'var(--mint)',
  border,
  color = 'var(--brand)',
  style,
  children,
}) {
  return (
    <div
      style={{
        width: size,
        height: size,
        borderRadius: radius,
        background,
        border,
        color,
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        flexShrink: 0,
        ...style,
      }}
    >
      {children}
    </div>
  );
}
