import { useState } from 'react';
import { useApp } from '../../state/AppContext.jsx';
import { Button } from '../../components/ui/Button.jsx';
import {
  IconImage,
  IconSparkle,
  IconRadar,
  IconSliders,
  IconWarning,
  IconChevronLeft,
} from '../../components/icons/index.jsx';
import styles from './McuGuide.module.css';

// In-screen walkthrough for the MCU Repair workspace. Reuses the Welcome /
// Onboarding visual language (eyebrow → icon circle → heading → paginated
// dots) but on a light surface, inside the screen rather than as a full-bleed
// takeover. Data-driven so steps stay easy to edit/translate.
export function McuGuide({ onDone }) {
  const { t } = useApp();
  const [step, setStep] = useState(0);

  const steps = [
    { Icon: IconImage, title: t.mcuGuide1t, body: t.mcuGuide1b },
    { Icon: IconSparkle, title: t.mcuGuide2t, body: t.mcuGuide2b },
    { Icon: IconRadar, title: t.mcuGuide3t, body: t.mcuGuide3b },
    { Icon: IconSliders, title: t.mcuGuide4t, body: t.mcuGuide4b },
  ];
  const last = steps.length - 1;
  const current = steps[step];
  const StepIcon = current.Icon;

  return (
    <div className={styles.panel}>
      <div className={styles.top}>
        <div className={styles.eyebrow}>
          {t.obStepLabel} {step + 1} {t.obOf} {steps.length}
        </div>
        <button type="button" className={styles.dismiss} onClick={onDone}>
          {t.mcuGuideDismiss}
        </button>
      </div>

      <div className={styles.iconCircle}>
        <StepIcon size={34} />
      </div>
      <h2 className={styles.heading}>{current.title}</h2>
      <p className={styles.body}>{current.body}</p>

      {step === last && (
        <div className={styles.limit}>
          <IconWarning size={17} color="var(--warning)" strokeWidth={2} style={{ flexShrink: 0, marginTop: 1 }} />
          <div className={styles.limitText}>{t.mcuGuideLimit}</div>
        </div>
      )}

      <div className={styles.dots}>
        {steps.map((_, i) => (
          <div key={i} className={`${styles.dot} ${i === step ? styles.dotActive : ''}`} />
        ))}
      </div>

      <div className={styles.actions}>
        {step > 0 ? (
          <Button variant="outline" icon={<IconChevronLeft size={16} />} onClick={() => setStep(step - 1)}>
            {t.back}
          </Button>
        ) : (
          <div className={styles.spacer} />
        )}
        <div className={styles.spacer} />
        {step < last ? (
          <Button variant="primary" onClick={() => setStep(step + 1)}>
            {t.next}
          </Button>
        ) : (
          <Button variant="primary" onClick={onDone}>
            {t.mcuGuideStart}
          </Button>
        )}
      </div>
    </div>
  );
}
