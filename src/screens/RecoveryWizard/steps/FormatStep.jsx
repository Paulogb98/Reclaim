import { Card } from '../../../components/ui/Card.jsx';
import { IconTile } from '../../../components/ui/IconTile.jsx';
import { SelectIndicator } from '../../../components/ui/SelectIndicator.jsx';
import { IconImage } from '../../../components/icons/index.jsx';
import styles from '../RecoveryWizard.module.css';

export function FormatStep({ jpg, png, t, onToggle }) {
  const formats = [
    { key: 'jpg', selected: jpg, name: t.jpgName, desc: t.jpgDesc },
    { key: 'png', selected: png, name: t.pngName, desc: t.pngDesc },
  ];

  return (
    <div>
      <div className={styles.stepTitle}>{t.selectFormatsTitle}</div>
      <div className={styles.stepHint}>{t.selectFormatsHint}</div>

      <div className={styles.formatList}>
        {formats.map((f) => (
          <Card key={f.key} selected={f.selected} interactive onClick={() => onToggle(f.key)} style={{ flex: 1 }}>
            <div className={styles.pickerRow}>
              <IconTile>
                <IconImage color="var(--brand)" />
              </IconTile>
              <div style={{ flex: 1, minWidth: 0 }}>
                <div className={styles.pickerName}>{f.name}</div>
                <div className={styles.pickerDesc}>{f.desc}</div>
              </div>
              <SelectIndicator selected={f.selected} />
            </div>
          </Card>
        ))}
      </div>
    </div>
  );
}
