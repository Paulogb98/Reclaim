import { useApp } from '../../../state/AppContext.jsx';
import styles from '../RecoveryWizard.module.css';

export function ReviewStep({ driveId, drives, jpg, png, t }) {
  const { state } = useApp();
  const drive = drives.find((d) => d.name === driveId);
  const formats = [jpg ? t.jpgName : null, png ? t.pngName : null].filter(Boolean).join(', ') || '—';

  const rows = [
    { label: t.reviewDrive, value: drive ? drive.name : '—' },
    { label: t.reviewFormats, value: formats },
    { label: t.reviewOutput, value: state.outputDir || t.outputPath },
  ];

  return (
    <div>
      <div className={styles.stepTitle}>{t.reviewTitle}</div>
      <div style={{ marginTop: 18 }}>
        {rows.map((row) => (
          <div className={styles.reviewRow} key={row.label}>
            <div className={styles.reviewLabel}>{row.label}</div>
            <div className={styles.reviewValue}>{row.value}</div>
          </div>
        ))}
      </div>
    </div>
  );
}
