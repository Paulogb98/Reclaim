import styles from './SegmentedControl.module.css';

// A pill-shaped toggle used for the language switch (header, settings) and
// the light/dark switch (settings). Each option is {value, label}.
export function SegmentedControl({ options, value, onChange, size = 'md' }) {
  return (
    <div className={styles.track}>
      {options.map((opt) => (
        <button
          key={opt.value}
          type="button"
          className={[styles.option, styles[size]].join(' ')}
          data-active={value === opt.value}
          onClick={() => onChange(opt.value)}
        >
          {opt.label}
        </button>
      ))}
    </div>
  );
}
