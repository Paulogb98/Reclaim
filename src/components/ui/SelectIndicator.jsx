import { IconCheckCircle } from '../icons/index.jsx';

// The radio-style dot/checkmark used by the drive and format picker cards
// in the recovery wizard.
export function SelectIndicator({ selected, size = 22 }) {
  if (selected) return <IconCheckCircle size={size} color="var(--brand)" />;
  return <div style={{ width: size, height: size, borderRadius: '50%', border: '2px solid var(--line2)' }} />;
}
