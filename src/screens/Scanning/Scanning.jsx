import { useApp } from '../../state/AppContext.jsx';
import { Button } from '../../components/ui/Button.jsx';
import { IconWarning } from '../../components/icons/index.jsx';
import { MAX_SCAN_THUMBS } from '../../hooks/useScanSimulation.js';
import logoSymbol from '../../assets/branding/reclaim_logo_symbol.png';
import styles from './Scanning.module.css';

export function Scanning({ onCancel }) {
  const { state, t } = useApp();
  const { elapsed, found, thumbnails } = state;

  const mm = String(Math.floor(elapsed / 60)).padStart(2, '0');
  const ss = String(elapsed % 60).padStart(2, '0');
  const thumbCount = Math.min(found, MAX_SCAN_THUMBS);

  return (
    <div className={styles.screen}>
      <div style={{ height: 32 }} />
      <div className={styles.orb}>
        <div className={styles.pulseRing} />
        <div className={styles.pulseRing} style={{ animationDelay: '.87s' }} />
        <div className={styles.pulseRing} style={{ animationDelay: '1.73s' }} />
        <div className={styles.core}>
          <img
            src={logoSymbol}
            alt=""
            style={{ width: 78, height: 78, objectFit: 'contain', filter: 'brightness(0) invert(0.94)', opacity: 0.95 }}
          />
        </div>
      </div>

      <div style={{ height: 36 }} />
      <div className={styles.title}>{t.scanningTitle}</div>
      <div className={styles.subtitle}>{t.scanningSub}</div>

      <div className={styles.stats}>
        <div>
          <div className={styles.statValue}>{`${mm}:${ss}`}</div>
          <div className={styles.statLabel}>{t.elapsed}</div>
        </div>
        <div>
          <div className={styles.statValue}>{found}</div>
          <div className={styles.statLabel}>{t.found}</div>
        </div>
      </div>

      <div className={styles.progressTrack} role="progressbar" aria-label={t.scanningTitle}>
        <div className={styles.progressBar} />
      </div>
      <div className={styles.mayTake}>{t.scanMayTakeWhile}</div>

      {thumbCount > 0 && (
        <div className={styles.thumbGrid}>
          {Array.from({ length: thumbCount }, (_, i) => {
            const real = thumbnails[i];
            return (
              <div
                className={styles.thumb}
                key={real ? real.file_number : i}
                style={real ? { backgroundImage: `url(${real.thumbnail})`, backgroundSize: 'cover', backgroundPosition: 'center' } : undefined}
              />
            );
          })}
        </div>
      )}

      <div style={{ flex: 1, minHeight: 24 }} />
      <div className={styles.warning}>
        <IconWarning size={20} color="var(--warning)" />
        <div className={styles.warningText}>{t.scanWarning}</div>
      </div>

      <Button variant="outline" style={{ marginTop: 18 }} onClick={onCancel}>
        {t.cancelScan}
      </Button>
    </div>
  );
}
