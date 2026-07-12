import { Card } from '../../../components/ui/Card.jsx';
import { IconTile } from '../../../components/ui/IconTile.jsx';
import { SelectIndicator } from '../../../components/ui/SelectIndicator.jsx';
import { IconDisk, IconUsb } from '../../../components/icons/index.jsx';
import styles from '../RecoveryWizard.module.css';

const GB = 1024 * 1024 * 1024;

export function DriveStep({ driveId, drives, t, onSelect }) {
  return (
    <div>
      <div className={styles.stepTitle}>{t.selectDriveTitle}</div>
      <div className={styles.stepHint}>{t.selectDriveHint}</div>

      <div className={styles.pickerList}>
        {drives.map((d) => {
          const selected = driveId === d.name;
          const Icon = d.is_removable ? IconUsb : IconDisk;
          const freeGb = Math.round((d.free_size / GB) * 10) / 10;
          const totalGb = Math.round((d.total_size / GB) * 10) / 10;
          return (
            <Card key={d.name} selected={selected} interactive onClick={() => onSelect(d.name)}>
              <div className={styles.pickerRow}>
                <IconTile>
                  <Icon color="var(--brand)" />
                </IconTile>
                <div style={{ flex: 1, minWidth: 0 }}>
                  <div className={styles.pickerName}>{d.name}</div>
                  <div className={styles.pickerDesc}>{t.driveFreeOf(freeGb, totalGb)}</div>
                </div>
                <SelectIndicator selected={selected} />
              </div>
            </Card>
          );
        })}
      </div>
    </div>
  );
}
