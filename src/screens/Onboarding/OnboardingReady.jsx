import { useApp } from '../../state/AppContext.jsx';
import { goScreen } from '../../state/actions.js';
import { Screen } from '../../state/screens.js';
import { Button } from '../../components/ui/Button.jsx';
import { PresentationScreen } from '../../components/layout/PresentationScreen.jsx';
import { IconCheck } from '../../components/icons/index.jsx';
import styles from './Onboarding.module.css';

export function OnboardingReady() {
  const { dispatch, t } = useApp();

  return (
    <PresentationScreen maxWidth={480}>
      <div className={styles.stepLabel}>
        {t.obStepLabel} 3 {t.obOf} 3
      </div>

      <div className={styles.readyCircle}>
        <IconCheck size={32} strokeWidth={1.8} />
      </div>

      <h2 className={styles.heading}>{t.obReadyTitle}</h2>
      <p className={styles.subtitle}>{t.obReadySub}</p>

      <Button variant="onDark" size="lg" style={{ marginTop: 32 }} onClick={() => dispatch(goScreen(Screen.WORKSPACE))}>
        {t.obReadyCta}
      </Button>
    </PresentationScreen>
  );
}
