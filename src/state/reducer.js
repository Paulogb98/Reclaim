import { ActionType } from './actions.js';
import { Screen } from './screens.js';

const MAX_RECENT_RECOVERIES = 5;

export const initialState = {
  screen: Screen.WELCOME,
  lang: 'pt',
  dark: false,

  // recovery wizard
  step: 0,
  driveId: null,
  drives: [],
  jpg: true,
  png: false,
  outputDir: null,
  recentRecoveries: [],

  // onboarding tour
  obTour: 0,

  // scan simulation
  found: 0,
  elapsed: 0,
  thumbnails: [],
};

export function reducer(state, action) {
  switch (action.type) {
    case ActionType.GO_SCREEN:
      return { ...state, screen: action.screen };

    case ActionType.SET_LANG:
      return { ...state, lang: action.lang };
    case ActionType.SET_THEME:
      return { ...state, dark: action.dark };
    case ActionType.TOGGLE_THEME:
      return { ...state, dark: !state.dark };

    case ActionType.ONBOARDING_START:
      return { ...state, screen: Screen.ONBOARD_PREFS };
    case ActionType.ONBOARDING_TO_TOUR:
      return { ...state, screen: Screen.ONBOARD_TOUR, obTour: 0 };
    case ActionType.ONBOARDING_TOUR_SET:
      return { ...state, obTour: action.obTour };
    case ActionType.ONBOARDING_TOUR_NEXT:
      return state.obTour < 2
        ? { ...state, obTour: state.obTour + 1 }
        : { ...state, screen: Screen.ONBOARD_READY };
    case ActionType.ONBOARDING_TOUR_BACK:
      return state.obTour > 0
        ? { ...state, obTour: state.obTour - 1 }
        : { ...state, screen: Screen.ONBOARD_PREFS };

    case ActionType.WIZARD_START:
      return { ...state, screen: Screen.NEW_RECOVERY, step: 0 };
    case ActionType.WIZARD_SELECT_DRIVE:
      return { ...state, driveId: action.driveId };
    case ActionType.WIZARD_TOGGLE_FORMAT:
      return { ...state, [action.key]: !state[action.key] };
    case ActionType.WIZARD_BACK:
      return state.step === 0 ? { ...state, screen: Screen.WORKSPACE } : { ...state, step: state.step - 1 };
    case ActionType.WIZARD_NEXT:
      return { ...state, step: state.step + 1 };
    case ActionType.WIZARD_SET_DRIVES:
      return { ...state, drives: action.drives };

    case ActionType.SET_OUTPUT_DIR:
      return { ...state, outputDir: action.outputDir };

    case ActionType.SCAN_START:
      return { ...state, screen: Screen.SCANNING, found: 0, elapsed: 0, thumbnails: [] };
    case ActionType.SCAN_TICK:
      return { ...state, elapsed: action.elapsed, found: action.found, thumbnails: action.thumbnails };
    case ActionType.SCAN_COMPLETE: {
      const recentRecoveries = action.found > 0
        ? [
            { path: action.outputDir, count: action.found, date: Date.now() },
            ...state.recentRecoveries,
          ].slice(0, MAX_RECENT_RECOVERIES)
        : state.recentRecoveries;
      return { ...state, screen: Screen.RESULTS, found: action.found, recentRecoveries };
    }

    default:
      return state;
  }
}
