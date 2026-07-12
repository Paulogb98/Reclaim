import { useApp } from '../../state/AppContext.jsx';
import { setTourStep, tourNext, tourBack, goScreen } from '../../state/actions.js';
import { Screen } from '../../state/screens.js';
import { Button } from '../../components/ui/Button.jsx';
import { PresentationScreen } from '../../components/layout/PresentationScreen.jsx';
import { IconRadar, IconImage, IconShieldCheck } from '../../components/icons/index.jsx';
import styles from './Onboarding.module.css';

export function OnboardingTour() {
  const { state, dispatch, t } = useApp();
  const { obTour } = state;

  const steps = [
    { Icon: IconRadar, title: t.wb1t, body: t.wb1b },
    { Icon: IconImage, title: t.wb2t, body: t.wb2b },
    { Icon: IconShieldCheck, title: t.wb3t, body: t.wb3b },
  ];
  const current = steps[obTour];
  const nextLabel = t.next;

  return (
    <PresentationScreen maxWidth={560}>
      <div className={styles.stepLabel}>
        {t.obStepLabel} 2 {t.obOf} 3
      </div>

      <div className={styles.iconCircle}>
        <current.Icon size={34} />
      </div>

      <h2 className={styles.headingSm}>{current.title}</h2>
      <p className={styles.subtitle}>{current.body}</p>

      <div className={styles.dots}>
        {steps.map((step, i) => (
          <button
            key={step.title}
            type="button"
            className={styles.dot}
            style={{ width: i === obTour ? 22 : 8, background: i === obTour ? '#F2F0E4' : 'rgba(242,240,228,.32)' }}
            onClick={() => dispatch(setTourStep(i))}
          />
        ))}
      </div>

      <div className={styles.buttonRow}>
        <Button variant="onDarkOutline" size="md" onClick={() => dispatch(tourBack())}>
          {t.back}
        </Button>
        <Button variant="onDark" size="lg" onClick={() => dispatch(tourNext())}>
          {nextLabel}
        </Button>
      </div>
      <Button variant="ghostOnDark" style={{ marginTop: 14 }} onClick={() => dispatch(goScreen(Screen.WORKSPACE))}>
        {t.skip}
      </Button>
    </PresentationScreen>
  );
}
