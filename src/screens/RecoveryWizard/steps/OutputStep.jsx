import { useApp } from '../../../state/AppContext.jsx';
import { setOutputDir } from '../../../state/actions.js';
import { FolderField } from '../../../components/ui/FolderField.jsx';
import styles from '../RecoveryWizard.module.css';

export function OutputStep({ t }) {
  const { state, dispatch } = useApp();

  const pickFolder = async () => {
    const result = await window.reclaim.dialog.pickFolder();
    if (!result.canceled) dispatch(setOutputDir(result.path));
  };

  return (
    <div>
      <div className={styles.stepTitle}>{t.selectOutputTitle}</div>
      <div className={styles.stepHint}>{t.selectOutputHint}</div>
      <div style={{ marginTop: 20 }}>
        <FolderField path={state.outputDir || t.outputPath} buttonLabel={t.chooseFolder} onPick={pickFolder} />
      </div>
    </div>
  );
}
