// Translucent panel used on the dark gradient screens (onboarding) to group
// a labeled setting, mirroring Card's role on light surfaces elsewhere.
export function GlassCard({ title, hint, children, style }) {
  return (
    <div
      style={{
        width: '100%',
        background: 'rgba(255,255,255,.06)',
        border: '1px solid rgba(255,255,255,.09)',
        borderRadius: 18,
        padding: 22,
        textAlign: 'left',
        ...style,
      }}
    >
      {title && <div style={{ font: "600 13px/1 'Inter'", color: '#F2F0E4' }}>{title}</div>}
      {hint && <div style={{ font: "400 12px/1.5 'Inter'", color: 'rgba(242,240,228,.7)', marginTop: 4 }}>{hint}</div>}
      <div style={{ marginTop: title ? 12 : 0 }}>{children}</div>
    </div>
  );
}
