import { useApp } from '../../state/AppContext.jsx';
import { startWizard, goScreen } from '../../state/actions.js';
import { Screen } from '../../state/screens.js';
import { Button } from '../../components/ui/Button.jsx';
import { IconTile } from '../../components/ui/IconTile.jsx';
import { IconRefresh, IconSparkle, IconFolder } from '../../components/icons/index.jsx';
import logoSymbol from '../../assets/branding/reclaim_logo_symbol.png';
import styles from './Workspace.module.css';

function folderName(path) {
  const segments = path.split(/[\\/]/).filter(Boolean);
  return segments[segments.length - 1] || path;
}

export function Workspace() {
  const { state, dispatch, t } = useApp();

  return (
    <div className={styles.screen}>
      <div className={styles.hero}>
        <div className={styles.heroText}>
          <div className={styles.eyebrow}>{t.heroEyebrow}</div>
          <h2 className={styles.title}>{t.heroTitle}</h2>
          <p className={styles.subtitle}>{t.heroSub}</p>
          <div className={styles.ctaRow}>
            <Button variant="primary" icon={<IconRefresh size={17} />} onClick={() => dispatch(startWizard())}>
              {t.ctaNew}
            </Button>
            <Button
              variant="outline"
              icon={<IconSparkle size={17} color="var(--olive-deep)" />}
              onClick={() => dispatch(goScreen(Screen.MCU_REPAIR))}
            >
              {t.ctaMcu}
            </Button>
          </div>
        </div>

        <div className={styles.orb}>
          <div className={styles.orbRingOuter} />
          <div className={styles.orbRingInner} />
          <div className={styles.orbCore}>
            <img
              src={logoSymbol}
              alt=""
              style={{ width: 170, height: 170, objectFit: 'contain', filter: 'brightness(0) invert(0.94)', opacity: 0.96 }}
            />
          </div>
        </div>
      </div>

      <div className={styles.sectionHeader}>
        <div className={styles.sectionTitle}>{t.recentTitle}</div>
        <div className={styles.sectionRule} />
      </div>

      {state.recentRecoveries.length === 0 ? (
        <div className={styles.recentEmpty}>{t.recentEmpty}</div>
      ) : (
        <div className={styles.recentList}>
          {state.recentRecoveries.map((r) => (
            <div className={styles.recentRow} key={`${r.path}-${r.date}`}>
              <IconTile background="var(--mint)">
                <IconFolder color="var(--brand)" />
              </IconTile>
              <div style={{ flex: 1, minWidth: 0 }}>
                <div className={styles.recentName}>{folderName(r.path)}</div>
                <div className={styles.recentCount}>{t.recoveredFilesLabel(r.count)}</div>
              </div>
              <Button
                variant="outline"
                size="sm"
                icon={<IconFolder size={15} />}
                onClick={() => window.reclaim.shell.openFolder({ path: r.path })}
              >
                {t.openFolder}
              </Button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
