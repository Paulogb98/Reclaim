import { useApp } from '../../state/AppContext.jsx';
import { setLang, setOutputDir, onboardingToTour, goScreen } from '../../state/actions.js';
import { Screen } from '../../state/screens.js';
import { Button } from '../../components/ui/Button.jsx';
import { GlassCard } from '../../components/ui/GlassCard.jsx';
import { FolderField } from '../../components/ui/FolderField.jsx';
import { PresentationScreen } from '../../components/layout/PresentationScreen.jsx';
import styles from './Onboarding.module.css';

export function OnboardingPrefs() {
  const { state, dispatch, t } = useApp();
  const { lang } = state;

  const pickFolder = async () => {
    const result = await window.reclaim.dialog.pickFolder();
    if (!result.canceled) dispatch(setOutputDir(result.path));
  };

  return (
    <PresentationScreen maxWidth={520}>
      <div className={styles.stepLabel}>
        {t.obStepLabel} 1 {t.obOf} 3
      </div>
      <h2 className={styles.heading}>{t.obPrefsTitle}</h2>
      <p className={styles.subtitle}>{t.obPrefsSub}</p>

      <GlassCard title={t.language} style={{ marginTop: 32 }}>
        <div className={styles.languageRow}>
          <div
            className={styles.languageOption}
            style={{ background: lang === 'pt' ? '#F2F0E4' : 'transparent', color: lang === 'pt' ? '#22362F' : '#F2F0E4' }}
            onClick={() => dispatch(setLang('pt'))}
          >
            Português
          </div>
          <div
            className={styles.languageOption}
            style={{ background: lang === 'en' ? '#F2F0E4' : 'transparent', color: lang === 'en' ? '#22362F' : '#F2F0E4' }}
            onClick={() => dispatch(setLang('en'))}
          >
            English
          </div>
        </div>
      </GlassCard>

      <GlassCard title={t.defaultDest} hint={t.defaultDestHint} style={{ marginTop: 14 }}>
        <FolderField tone="dark" path={state.outputDir || t.outputPath} buttonLabel={t.chooseFolder} onPick={pickFolder} />
      </GlassCard>

      <div className={styles.buttonRow}>
        <Button variant="onDark" size="lg" onClick={() => dispatch(onboardingToTour())}>
          {t.next}
        </Button>
      </div>
      <Button variant="ghostOnDark" style={{ marginTop: 14 }} onClick={() => dispatch(goScreen(Screen.WORKSPACE))}>
        {t.skip}
      </Button>
    </PresentationScreen>
  );
}
