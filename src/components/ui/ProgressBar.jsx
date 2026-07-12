export function ProgressBar({ percent }) {
  return (
    <div style={{ marginTop: 20, height: 6, borderRadius: 4, background: 'var(--surface2)', overflow: 'hidden' }}>
      <div
        style={{
          height: '100%',
          borderRadius: 4,
          background: 'var(--brand)',
          width: `${percent}%`,
          transition: 'width .5s cubic-bezier(.4,0,.2,1)',
        }}
      />
    </div>
  );
}
