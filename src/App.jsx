import { useEffect } from 'react';
import { AppProvider, useApp } from './state/AppContext.jsx';
import { useScanSimulation } from './hooks/useScanSimulation.js';
import { goScreen, setOutputDir } from './state/actions.js';
import { Screen } from './state/screens.js';
import { AppHeader } from './components/layout/AppHeader.jsx';
import { Welcome } from './screens/Welcome/Welcome.jsx';
import { OnboardingPrefs } from './screens/Onboarding/OnboardingPrefs.jsx';
import { OnboardingTour } from './screens/Onboarding/OnboardingTour.jsx';
import { OnboardingReady } from './screens/Onboarding/OnboardingReady.jsx';
import { Workspace } from './screens/Workspace/Workspace.jsx';
import { RecoveryWizard } from './screens/RecoveryWizard/RecoveryWizard.jsx';
import { Scanning } from './screens/Scanning/Scanning.jsx';
import { Results } from './screens/Results/Results.jsx';
import { McuRepair } from './screens/McuRepair/McuRepair.jsx';
import { Settings } from './screens/Settings/Settings.jsx';
import styles from './App.module.css';

export function App() {
  return (
    <AppProvider>
      <AppShell />
    </AppProvider>
  );
}

function AppShell() {
  const { state, dispatch } = useApp();
  const scan = useScanSimulation(dispatch);

  useEffect(() => {
    if (state.outputDir == null && window.reclaim) {
      window.reclaim.app.defaultOutputDir().then((dir) => dispatch(setOutputDir(dir)));
    }
  }, [state.outputDir, dispatch]);

  const handleStartScan = () => {
    const drive = state.driveId ? state.driveId.replace(':', '') : '';
    const format = [state.jpg && 'jpeg', state.png && 'png'].filter(Boolean).join(',');
    scan.startScan({ drive, outputDir: state.outputDir, format });
  };

  const handleCancelScan = () => {
    scan.cancelScan();
    dispatch(goScreen(Screen.WORKSPACE));
  };

  return (
    <div data-theme={state.dark ? 'dark' : 'light'} className={styles.shell}>
      <AppHeader />
      <div className={`rc-scroll ${styles.body}`}>
        {state.screen === Screen.WELCOME && <Welcome />}
        {state.screen === Screen.ONBOARD_PREFS && <OnboardingPrefs />}
        {state.screen === Screen.ONBOARD_TOUR && <OnboardingTour />}
        {state.screen === Screen.ONBOARD_READY && <OnboardingReady />}
        {state.screen === Screen.WORKSPACE && <Workspace />}
        {state.screen === Screen.NEW_RECOVERY && <RecoveryWizard onStartScan={handleStartScan} />}
        {state.screen === Screen.SCANNING && <Scanning onCancel={handleCancelScan} />}
        {state.screen === Screen.RESULTS && <Results />}
        {state.screen === Screen.MCU_REPAIR && <McuRepair />}
        {state.screen === Screen.SETTINGS && <Settings />}
      </div>
    </div>
  );
}
