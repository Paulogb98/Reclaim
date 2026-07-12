import styles from './PresentationScreen.module.css';

// Shared full-bleed dark-gradient wrapper used by Welcome and the three
// onboarding steps, so each of those screens only needs its own content.
export function PresentationScreen({ maxWidth = 480, children }) {
  return (
    <div className={styles.wrap}>
      <div className={styles.inner} style={{ maxWidth }}>
        {children}
      </div>
    </div>
  );
}
