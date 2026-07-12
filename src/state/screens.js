// Central place for screen name constants so they aren't duplicated as
// magic strings across the reducer, header nav, and App's screen switch.
export const Screen = {
  WELCOME: 'welcome',
  ONBOARD_PREFS: 'onboardPrefs',
  ONBOARD_TOUR: 'onboardTour',
  ONBOARD_READY: 'onboardReady',
  WORKSPACE: 'workspace',
  NEW_RECOVERY: 'newRecovery',
  SCANNING: 'scanning',
  RESULTS: 'results',
  MCU_REPAIR: 'mcuRepair',
  SETTINGS: 'settings',
};

// Full-bleed welcome/onboarding screens hide the app chrome (nav + theme toggle).
export const PRESENTATION_SCREENS = new Set([
  Screen.WELCOME,
  Screen.ONBOARD_PREFS,
  Screen.ONBOARD_TOUR,
  Screen.ONBOARD_READY,
]);

// Screens that highlight the "Home" nav item.
export const HOME_NAV_SCREENS = new Set([Screen.WORKSPACE]);

// Screens that highlight the "Recovery" nav item — the whole scan wizard flow.
export const RECOVERY_NAV_SCREENS = new Set([
  Screen.NEW_RECOVERY,
  Screen.SCANNING,
  Screen.RESULTS,
]);
