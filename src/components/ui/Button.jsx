import styles from './Button.module.css';

export function Button({
  variant = 'primary',
  size = 'md',
  icon,
  disabled,
  className = '',
  children,
  ...rest
}) {
  const classes = [styles.button, styles[variant], styles[size], className].filter(Boolean).join(' ');
  return (
    <button type="button" className={classes} disabled={disabled} {...rest}>
      {icon}
      {children}
    </button>
  );
}
