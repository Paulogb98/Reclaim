import { useApp } from '../../state/AppContext.jsx';
import { goScreen, setLang, toggleTheme, startWizard } from '../../state/actions.js';
import { Screen, HOME_NAV_SCREENS, RECOVERY_NAV_SCREENS, PRESENTATION_SCREENS } from '../../state/screens.js';
import { IconTile } from '../ui/IconTile.jsx';
import { SegmentedControl } from '../ui/SegmentedControl.jsx';
import { IconGlobe, IconSun, IconMoon } from '../icons/index.jsx';
import logoSymbol from '../../assets/branding/reclaim_logo_symbol.png';
import styles from './AppHeader.module.css';

export function AppHeader() {
  const { state, dispatch, t } = useApp();
  const { screen, lang, dark } = state;

  const isHomeActive = HOME_NAV_SCREENS.has(screen);
  const isRecoveryActive = RECOVERY_NAV_SCREENS.has(screen);
  const isPresentation = PRESENTATION_SCREENS.has(screen);

  return (
    <div className={styles.header}>
      <button
        type="button"
        title="Reclaim"
        style={{ background: 'none', border: 'none', padding: 0, cursor: 'pointer', display: 'flex' }}
        onClick={() => dispatch(goScreen(Screen.WELCOME))}
      >
        <IconTile
          size={40}
          radius={12}
          background="var(--tile)"
          border="1px solid var(--tile-line)"
          style={{ boxShadow: '0 1px 3px rgba(30,42,37,.08)' }}
        >
          <img
            src={logoSymbol}
            alt="Reclaim"
            style={{ width: 27, height: 27, objectFit: 'contain', filter: 'var(--mark-filter)' }}
          />
        </IconTile>
      </button>

      {!isPresentation && (
        <nav className={styles.nav}>
          <button
            type="button"
            className={styles.navItem}
            data-active={isHomeActive}
            onClick={() => dispatch(goScreen(Screen.WORKSPACE))}
          >
            {t.navHome}
          </button>
          <button
            type="button"
            className={styles.navItem}
            data-active={isRecoveryActive}
            onClick={() => dispatch(startWizard())}
          >
            {t.navRecovery}
          </button>
          <button
            type="button"
            className={styles.navItem}
            data-active={screen === Screen.MCU_REPAIR}
            onClick={() => dispatch(goScreen(Screen.MCU_REPAIR))}
          >
            {t.navMcu}
          </button>
          <button
            type="button"
            className={styles.navItem}
            data-active={screen === Screen.SETTINGS}
            onClick={() => dispatch(goScreen(Screen.SETTINGS))}
          >
            {t.navSettings}
          </button>
        </nav>
      )}

      <div className={styles.trailing}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
          <IconGlobe size={16} color="var(--faint)" style={{ margin: '0 2px 0 5px' }} />
          <SegmentedControl
            size="sm"
            value={lang}
            onChange={(value) => dispatch(setLang(value))}
            options={[
              { value: 'pt', label: 'PT' },
              { value: 'en', label: 'EN' },
            ]}
          />
        </div>

        {!isPresentation && (
          <button
            type="button"
            className={styles.themeToggle}
            title={t.themeTip}
            onClick={() => dispatch(toggleTheme())}
          >
            {dark ? <IconMoon size={19} /> : <IconSun size={19} />}
          </button>
        )}
      </div>
    </div>
  );
}
