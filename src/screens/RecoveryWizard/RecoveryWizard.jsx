import { useEffect } from 'react';
import { useApp } from '../../state/AppContext.jsx';
import { selectDrive, toggleFormat, wizardBack, wizardNext, setDrives } from '../../state/actions.js';
import { Button } from '../../components/ui/Button.jsx';
import { IconRadar } from '../../components/icons/index.jsx';
import { DriveStep } from './steps/DriveStep.jsx';
import { FormatStep } from './steps/FormatStep.jsx';
import { OutputStep } from './steps/OutputStep.jsx';
import { ReviewStep } from './steps/ReviewStep.jsx';
import styles from './RecoveryWizard.module.css';

const STEP_COUNT = 4;

export function RecoveryWizard({ onStartScan }) {
  const { state, dispatch, t } = useApp();
  const { step, driveId, drives, jpg, png } = state;

  useEffect(() => {
    window.reclaim.drives.list().then((list) => dispatch(setDrives(list)));
  }, [dispatch]);

  const stepLabels = [t.stepDrive, t.stepFormats, t.stepOutput, t.stepReview];
  const stepValid = step === 0 ? Boolean(driveId) : step === 1 ? jpg || png : true;
  const isLastStep = step === STEP_COUNT - 1;

  const handleNext = () => {
    if (stepValid) dispatch(wizardNext());
  };

  return (
    <>
      <div className={styles.header}>
        <div className={styles.eyebrow}>{t.appName}</div>
        <h2 className={styles.title}>{t.newRecovery}</h2>

        <div className={styles.stepper}>
          {stepLabels.map((label, i) => {
            const done = i < step;
            const active = i === step;
            return (
              <div className={styles.stepItem} key={label}>
                <div
                  className={styles.stepBadge}
                  style={{
                    background: done || active ? 'var(--brand)' : 'var(--surface2)',
                    color: done || active ? 'var(--brand-ink)' : 'var(--sub)',
                  }}
                >
                  {done ? '✓' : i + 1}
                </div>
                <div className={styles.stepLabel} style={{ color: done || active ? 'var(--ink)' : 'var(--sub)' }}>
                  {label}
                </div>
                {i < STEP_COUNT - 1 && <div className={styles.stepBar} />}
              </div>
            );
          })}
        </div>
      </div>

      <div className={styles.body}>
        {step === 0 && <DriveStep driveId={driveId} drives={drives} t={t} onSelect={(id) => dispatch(selectDrive(id))} />}
        {step === 1 && <FormatStep jpg={jpg} png={png} t={t} onToggle={(key) => dispatch(toggleFormat(key))} />}
        {step === 2 && <OutputStep t={t} />}
        {step === 3 && <ReviewStep driveId={driveId} drives={drives} jpg={jpg} png={png} t={t} />}
      </div>

      <div className={styles.footer}>
        <div className={styles.footerRule} />
        <div className={styles.footerRow}>
          <Button variant="outline" onClick={() => dispatch(wizardBack())}>
            {step === 0 ? t.cancel : t.back}
          </Button>
          <div style={{ flex: 1 }} />
          {!isLastStep && (
            <Button
              variant="primary"
              disabled={!stepValid}
              onClick={handleNext}
              style={{
                background: stepValid ? 'var(--brand)' : 'var(--line2)',
                color: stepValid ? 'var(--brand-ink)' : 'var(--faint)',
                cursor: stepValid ? 'pointer' : 'not-allowed',
              }}
            >
              {t.next}
            </Button>
          )}
          {isLastStep && (
            <Button variant="primary" icon={<IconRadar size={16} />} onClick={onStartScan}>
              {t.startScan}
            </Button>
          )}
        </div>
      </div>
    </>
  );
}
