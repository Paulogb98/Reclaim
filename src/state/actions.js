export const ActionType = {
  GO_SCREEN: 'GO_SCREEN',
  SET_LANG: 'SET_LANG',
  SET_THEME: 'SET_THEME',
  TOGGLE_THEME: 'TOGGLE_THEME',

  ONBOARDING_START: 'ONBOARDING_START',
  ONBOARDING_TO_TOUR: 'ONBOARDING_TO_TOUR',
  ONBOARDING_TOUR_SET: 'ONBOARDING_TOUR_SET',
  ONBOARDING_TOUR_NEXT: 'ONBOARDING_TOUR_NEXT',
  ONBOARDING_TOUR_BACK: 'ONBOARDING_TOUR_BACK',

  WIZARD_START: 'WIZARD_START',
  WIZARD_SELECT_DRIVE: 'WIZARD_SELECT_DRIVE',
  WIZARD_TOGGLE_FORMAT: 'WIZARD_TOGGLE_FORMAT',
  WIZARD_BACK: 'WIZARD_BACK',
  WIZARD_NEXT: 'WIZARD_NEXT',
  WIZARD_SET_DRIVES: 'WIZARD_SET_DRIVES',

  SET_OUTPUT_DIR: 'SET_OUTPUT_DIR',

  SCAN_START: 'SCAN_START',
  SCAN_TICK: 'SCAN_TICK',
  SCAN_COMPLETE: 'SCAN_COMPLETE',
};

export const goScreen = (screen) => ({ type: ActionType.GO_SCREEN, screen });
export const setLang = (lang) => ({ type: ActionType.SET_LANG, lang });
export const setTheme = (dark) => ({ type: ActionType.SET_THEME, dark });
export const toggleTheme = () => ({ type: ActionType.TOGGLE_THEME });

export const startOnboarding = () => ({ type: ActionType.ONBOARDING_START });
export const onboardingToTour = () => ({ type: ActionType.ONBOARDING_TO_TOUR });
export const setTourStep = (obTour) => ({ type: ActionType.ONBOARDING_TOUR_SET, obTour });
export const tourNext = () => ({ type: ActionType.ONBOARDING_TOUR_NEXT });
export const tourBack = () => ({ type: ActionType.ONBOARDING_TOUR_BACK });

export const startWizard = () => ({ type: ActionType.WIZARD_START });
export const selectDrive = (driveId) => ({ type: ActionType.WIZARD_SELECT_DRIVE, driveId });
export const toggleFormat = (key) => ({ type: ActionType.WIZARD_TOGGLE_FORMAT, key });
export const wizardBack = () => ({ type: ActionType.WIZARD_BACK });
export const wizardNext = () => ({ type: ActionType.WIZARD_NEXT });
export const setDrives = (drives) => ({ type: ActionType.WIZARD_SET_DRIVES, drives });

export const setOutputDir = (outputDir) => ({ type: ActionType.SET_OUTPUT_DIR, outputDir });

export const startScan = () => ({ type: ActionType.SCAN_START });
export const scanTick = (patch) => ({ type: ActionType.SCAN_TICK, ...patch });
export const completeScan = (found, outputDir) => ({ type: ActionType.SCAN_COMPLETE, found, outputDir });
