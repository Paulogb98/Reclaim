import { useApp } from '../../state/AppContext.jsx';
import { goScreen } from '../../state/actions.js';
import { Screen } from '../../state/screens.js';
import { Button } from '../../components/ui/Button.jsx';
import { IconFolder } from '../../components/icons/index.jsx';
import styles from './Results.module.css';

const TILE_COUNT = 15;

// reclaim_core writes recovered files as recuperado_00001.<ext>, ... in scan
// order (see FileRecoveryEngine::save_file in scanner.rs). Real thumbnails
// captured during the scan (state.thumbnails, up to MAX_STORED_THUMBNAILS)
// carry the real filename/extension per file — mixed jpg/png when both
// formats were selected — falling back to a synthetic single-extension name
// only past that cap (very large recoveries).
export function Results() {
  const { state, dispatch, t } = useApp();
  const extension = state.jpg ? 'jpg' : 'png';
  const tileCount = Math.min(state.found, TILE_COUNT);
  const tiles = Array.from({ length: tileCount }, (_, i) => {
    const real = state.thumbnails[i];
    return real
      ? { key: real.file_number, name: real.filename, thumbnail: real.thumbnail }
      : { key: i, name: `recuperado_${String(i + 1).padStart(5, '0')}.${extension}`, thumbnail: null };
  });

  return (
    <div className={styles.screen}>
      <div className={styles.headerRow}>
        <div style={{ flex: 1 }}>
          <div className={styles.eyebrow}>{t.appName}</div>
          <h2 className={styles.title}>{t.resultsTitle}</h2>
          <div className={styles.subtitle}>{t.recoveredFilesLabel(state.found)}</div>
        </div>
        <Button variant="outline" onClick={() => dispatch(goScreen(Screen.WORKSPACE))}>
          {t.backHome}
        </Button>
        <Button
          variant="primary"
          icon={<IconFolder size={16} />}
          onClick={() => window.reclaim.shell.openFolder({ path: state.outputDir })}
        >
          {t.openFolder}
        </Button>
      </div>

      <div className={styles.grid}>
        {tiles.map((tile) => (
          <div
            className={styles.tile}
            key={tile.key}
            style={tile.thumbnail ? { backgroundImage: `url(${tile.thumbnail})`, backgroundSize: 'cover', backgroundPosition: 'center' } : undefined}
          >
            <span className={styles.tileLabel} style={tile.thumbnail ? { color: '#fff', textShadow: '0 1px 3px rgba(0,0,0,0.7)' } : undefined}>{tile.name}</span>
          </div>
        ))}
      </div>
    </div>
  );
}
