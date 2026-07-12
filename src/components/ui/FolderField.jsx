import { Card } from './Card.jsx';
import { IconTile } from './IconTile.jsx';
import { IconFolder } from '../icons/index.jsx';
import { Button } from './Button.jsx';

// The "output folder" row shown in onboarding, the recovery wizard, and
// settings. `onPick` opens a real OS folder-picker dialog (see
// window.reclaim.dialog.pickFolder) — omit it to render a static row.
export function FolderField({ path, buttonLabel, tone = 'light', onPick }) {
  if (tone === 'dark') {
    return (
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          gap: 10,
          background: 'rgba(0,0,0,.16)',
          borderRadius: 10,
          padding: '11px 13px',
        }}
      >
        <span style={{ flex: 1, minWidth: 0, font: "400 12px/1.4 'Inter'", color: '#F2F0E4', wordBreak: 'break-all' }}>
          {path}
        </span>
        <button
          type="button"
          onClick={onPick}
          style={{
            font: "600 12px/1 'Inter'",
            color: '#F2F0E4',
            background: 'rgba(255,255,255,.12)',
            padding: '7px 12px',
            borderRadius: 8,
            whiteSpace: 'nowrap',
            border: 'none',
            cursor: 'pointer',
          }}
        >
          {buttonLabel}
        </button>
      </div>
    );
  }

  return (
    <Card style={{ display: 'flex', alignItems: 'center', gap: 16 }}>
      <IconTile>
        <IconFolder color="var(--brand)" />
      </IconTile>
      <div style={{ flex: 1, minWidth: 0, font: "400 13px/1.4 'Inter'", color: 'var(--ink)', wordBreak: 'break-all' }}>
        {path}
      </div>
      <Button variant="outline" size="sm" onClick={onPick}>
        {buttonLabel}
      </Button>
    </Card>
  );
}
