import { useApp } from '../../state/AppContext.jsx';
import { setLang, setTheme, setOutputDir, goScreen } from '../../state/actions.js';
import { Screen } from '../../state/screens.js';
import { SegmentedControl } from '../../components/ui/SegmentedControl.jsx';
import { FolderField } from '../../components/ui/FolderField.jsx';
import { IconTile } from '../../components/ui/IconTile.jsx';
import logoSymbol from '../../assets/branding/reclaim_logo_symbol.png';
import styles from './Settings.module.css';

export function Settings() {
  const { state, dispatch, t } = useApp();
  const { lang, dark } = state;

  const pickFolder = async () => {
    const result = await window.reclaim.dialog.pickFolder();
    if (!result.canceled) dispatch(setOutputDir(result.path));
  };

  return (
    <div className={styles.screen}>
      <div className={styles.eyebrow}>{t.appName}</div>
      <h2 className={styles.title}>{t.settingsTitle}</h2>

      <div className={styles.sectionTitle}>{t.appearance}</div>
      <div className={styles.panel}>
        <div className={styles.row}>
          <div className={styles.rowLabel}>{t.theme}</div>
          <SegmentedControl
            value={dark ? 'dark' : 'light'}
            onChange={(value) => dispatch(setTheme(value === 'dark'))}
            options={[
              { value: 'light', label: t.light },
              { value: 'dark', label: t.darkLabel },
            ]}
          />
        </div>
        <div className={styles.row}>
          <div className={styles.rowLabel}>{t.language}</div>
          <SegmentedControl
            value={lang}
            onChange={(value) => dispatch(setLang(value))}
            options={[
              { value: 'pt', label: 'Português' },
              { value: 'en', label: 'English' },
            ]}
          />
        </div>
      </div>

      <div className={styles.sectionTitle} style={{ marginTop: 28 }}>
        {t.defaultDest}
      </div>
      <div className={styles.destHint}>{t.defaultDestHint}</div>
      <FolderField path={state.outputDir || t.outputPath} buttonLabel={t.chooseFolder} onPick={pickFolder} />

      <div className={styles.sectionTitle} style={{ marginTop: 28 }}>
        {t.about}
      </div>
      <div className={styles.aboutPanel}>
        <IconTile size={44} background="var(--tile)" border="1px solid var(--tile-line)">
          <img src={logoSymbol} alt="" style={{ width: 30, height: 30, objectFit: 'contain', filter: 'var(--mark-filter)' }} />
        </IconTile>
        <div style={{ flex: 1 }}>
          <div className={styles.aboutTitle}>
            {t.appName} · {t.version} 1.0.0
          </div>
          <div className={styles.aboutBody}>{t.aboutBody}</div>
        </div>
        <button
          type="button"
          style={{ font: "600 12px/1 'Inter'", color: 'var(--brand)', background: 'none', border: 'none', cursor: 'pointer', whiteSpace: 'nowrap' }}
          onClick={() => dispatch(goScreen(Screen.WELCOME))}
        >
          {t.seeIntro}
        </button>
      </div>
    </div>
  );
}
