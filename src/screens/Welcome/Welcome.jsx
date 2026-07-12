import { useApp } from '../../state/AppContext.jsx';
import { startOnboarding, goScreen } from '../../state/actions.js';
import { Screen } from '../../state/screens.js';
import { Button } from '../../components/ui/Button.jsx';
import { PresentationScreen } from '../../components/layout/PresentationScreen.jsx';
import { IconRadar, IconImage, IconShieldCheck } from '../../components/icons/index.jsx';
import logoSymbol from '../../assets/branding/reclaim_logo_symbol.png';
import styles from './Welcome.module.css';

export function Welcome() {
  const { dispatch, t } = useApp();

  const features = [
    { Icon: IconRadar, title: t.wb1t, body: t.wb1b },
    { Icon: IconImage, title: t.wb2t, body: t.wb2b },
    { Icon: IconShieldCheck, title: t.wb3t, body: t.wb3b },
  ];

  return (
    <PresentationScreen maxWidth={840}>
      <div className={styles.brand}>
        <img src={logoSymbol} alt="" className={styles.logo} />
        <div className={styles.wordmark}>RECLAIM</div>
      </div>

      <h1 className={styles.title}>{t.welcomeTitle}</h1>
      <p className={styles.subtitle}>{t.welcomeSub}</p>

      <div className={styles.features}>
        {features.map(({ Icon, title, body }) => (
          <div className={styles.featureCard} key={title}>
            <Icon size={24} color="#F2F0E4" />
            <div className={styles.featureTitle}>{title}</div>
            <div className={styles.featureBody}>{body}</div>
          </div>
        ))}
      </div>

      <Button variant="onDark" size="lg" style={{ marginTop: 40 }} onClick={() => dispatch(startOnboarding())}>
        {t.getStarted}
      </Button>
      <Button
        variant="ghostOnDark"
        style={{ marginTop: 14 }}
        onClick={() => dispatch(goScreen(Screen.WORKSPACE))}
      >
        {t.skip}
      </Button>
    </PresentationScreen>
  );
}
