import { createContext, useContext, useEffect, useMemo, useReducer } from 'react';
import { reducer, initialState } from './reducer.js';
import { getStrings } from '../i18n/index.js';

const AppStateContext = createContext(null);
const RECENT_RECOVERIES_KEY = 'reclaim.recentRecoveries';

function loadRecentRecoveries() {
  try {
    const raw = localStorage.getItem(RECENT_RECOVERIES_KEY);
    return raw ? JSON.parse(raw) : [];
  } catch {
    return [];
  }
}

function initState() {
  return { ...initialState, recentRecoveries: loadRecentRecoveries() };
}

export function AppProvider({ children }) {
  const [state, dispatch] = useReducer(reducer, undefined, initState);
  const t = useMemo(() => getStrings(state.lang), [state.lang]);

  useEffect(() => {
    localStorage.setItem(RECENT_RECOVERIES_KEY, JSON.stringify(state.recentRecoveries));
  }, [state.recentRecoveries]);

  const value = useMemo(() => ({ state, dispatch, t }), [state, t]);

  return <AppStateContext.Provider value={value}>{children}</AppStateContext.Provider>;
}

export function useApp() {
  const ctx = useContext(AppStateContext);
  if (!ctx) throw new Error('useApp must be used within an AppProvider');
  return ctx;
}
