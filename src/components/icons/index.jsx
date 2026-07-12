// Every icon Reclaim uses, defined once and reused across screens instead of
// duplicating raw <svg> markup inline (the original design had the same
// paths copy-pasted a dozen times).

function StrokeIcon({ size = 18, color = 'currentColor', viewBox = '0 0 24 24', children, ...rest }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox={viewBox}
      fill="none"
      stroke={color}
      strokeWidth={1.7}
      strokeLinecap="round"
      strokeLinejoin="round"
      {...rest}
    >
      {children}
    </svg>
  );
}

function FillIcon({ size = 18, color = 'currentColor', viewBox = '0 0 24 24', children, ...rest }) {
  return (
    <svg width={size} height={size} viewBox={viewBox} fill={color} {...rest}>
      {children}
    </svg>
  );
}

export function IconRadar(props) {
  return (
    <StrokeIcon viewBox="0 -1.5 24 24" {...props}>
      <path d="M4 7a8 8 0 0 1 16 0" />
      <path d="M6.5 11a5.5 5.5 0 0 1 11 0" />
      <path d="M9 15a3 3 0 0 1 6 0" />
      <path d="M12 19v.01" />
    </StrokeIcon>
  );
}

export function IconImage(props) {
  return (
    <StrokeIcon {...props}>
      <rect x="3" y="5" width="18" height="14" rx="2.5" />
      <circle cx="8.5" cy="10" r="1.6" />
      <path d="M21 16l-5-5-9 8" />
    </StrokeIcon>
  );
}

export function IconShieldCheck(props) {
  return (
    <StrokeIcon {...props}>
      <path d="M12 3l7 3v5c0 4.4-3 8-7 9.5C8 19 5 15.4 5 11V6l7-3Z" />
      <path d="M9 12l2 2 4-4" />
    </StrokeIcon>
  );
}

export function IconShield(props) {
  return (
    <StrokeIcon {...props}>
      <path d="M12 3l7 3v5c0 4.4-3 8-7 9.5C8 19 5 15.4 5 11V6l7-3Z" />
    </StrokeIcon>
  );
}

export function IconFolder(props) {
  return (
    <StrokeIcon viewBox="0.05 -0.35 24 24" {...props}>
      <path d="M3 7.5A1.5 1.5 0 0 1 4.5 6h4l2 2.2h7A1.5 1.5 0 0 1 19 9.7" />
      <path d="M3 8.5h16.8a1.3 1.3 0 0 1 1.28 1.55l-1.1 6A1.5 1.5 0 0 1 18.5 17.3H4.9A1.5 1.5 0 0 1 3.4 16V8.5Z" />
    </StrokeIcon>
  );
}

export function IconRefresh(props) {
  return (
    <StrokeIcon {...props}>
      <path d="M20.5 12a8.5 8.5 0 1 1-2.6-6.1" />
      <path d="M20.5 4.5V10h-5.5" />
      <circle cx="12" cy="12" r="2.4" />
    </StrokeIcon>
  );
}

export function IconSparkle(props) {
  return (
    <StrokeIcon viewBox="0 -2.5 24 24" {...props}>
      <path d="M12 4l1.5 4L18 9.5 13.5 11 12 15l-1.5-4L6 9.5 10.5 8 12 4Z" />
    </StrokeIcon>
  );
}

export function IconDisk(props) {
  return (
    <StrokeIcon {...props}>
      <rect x="3" y="6" width="18" height="12" rx="2.5" />
      <circle cx="16.5" cy="12" r="1.3" />
      <path d="M6.5 12H12" />
    </StrokeIcon>
  );
}

export function IconUsb(props) {
  return (
    <StrokeIcon {...props}>
      <path d="M12 21V7" />
      <path d="M9 10l3-3 3 3" />
      <rect x="9" y="3" width="6" height="4" rx="1.2" />
      <circle cx="9" cy="16" r="1.3" />
      <path d="M9 16l3 2" />
    </StrokeIcon>
  );
}

export function IconSdCard(props) {
  return (
    <StrokeIcon {...props}>
      <path d="M6 4h8l4 4v12a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1Z" />
      <path d="M10 4v3M13 4v3M16 5v2" />
    </StrokeIcon>
  );
}

export function IconCheckCircle(props) {
  return (
    <FillIcon {...props}>
      <path d="M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20Zm4.7 7.7-5.3 5.3a1 1 0 0 1-1.4 0L7.3 12.3a1 1 0 1 1 1.4-1.4l2 2 4.6-4.6a1 1 0 0 1 1.4 1.4Z" />
    </FillIcon>
  );
}

export function IconWarning(props) {
  return (
    <StrokeIcon {...props}>
      <circle cx="12" cy="12" r="9" />
      <path d="M12 8v5M12 16v.01" />
    </StrokeIcon>
  );
}

export function IconCheck(props) {
  return (
    <StrokeIcon strokeWidth={2.3} {...props}>
      <path d="M5 12.5l4.5 4.5L19 7" />
    </StrokeIcon>
  );
}

export function IconPlus(props) {
  return (
    <StrokeIcon strokeWidth={1.8} {...props}>
      <path d="M12 5v14M5 12h14" />
    </StrokeIcon>
  );
}

export function IconTrash(props) {
  return (
    <StrokeIcon {...props}>
      <path d="M4 7h16M9 7V5h6v2M6 7l1 13h10l1-13" />
    </StrokeIcon>
  );
}

export function IconChevronLeft(props) {
  return (
    <StrokeIcon strokeWidth={2} {...props}>
      <path d="M15 6l-6 6 6 6" />
    </StrokeIcon>
  );
}

export function IconChevronRight(props) {
  return (
    <StrokeIcon strokeWidth={2} {...props}>
      <path d="M9 6l6 6-6 6" />
    </StrokeIcon>
  );
}

export function IconGlobe(props) {
  return (
    <StrokeIcon {...props}>
      <circle cx="12" cy="12" r="9" />
      <path d="M3 12h18" />
      <path d="M12 3c2.5 2.5 2.5 15.5 0 18M12 3c-2.5 2.5-2.5 15.5 0 18" />
    </StrokeIcon>
  );
}

export function IconSun(props) {
  return (
    <StrokeIcon {...props}>
      <circle cx="12" cy="12" r="4.2" />
      <path d="M12 2.5v2.6M12 18.9v2.6M4.9 4.9l1.9 1.9M17.2 17.2l1.9 1.9M2.5 12h2.6M18.9 12h2.6M4.9 19.1l1.9-1.9M17.2 6.8l1.9-1.9" />
    </StrokeIcon>
  );
}

export function IconMoon(props) {
  return (
    <StrokeIcon {...props}>
      <path d="M20 14.5A8 8 0 1 1 9.5 4a6.3 6.3 0 0 0 10.5 10.5Z" />
    </StrokeIcon>
  );
}

export function IconSliders(props) {
  return (
    <StrokeIcon {...props}>
      <path d="M4 6h6M14 6h6M4 12h10M18 12h2M4 18h2M10 18h10" />
      <circle cx="12" cy="6" r="2" />
      <circle cx="16" cy="12" r="2" />
      <circle cx="8" cy="18" r="2" />
    </StrokeIcon>
  );
}

export function IconZoomIn(props) {
  return (
    <StrokeIcon {...props}>
      <circle cx="10.5" cy="10.5" r="6.5" />
      <path d="M15.3 15.3 21 21" />
      <path d="M10.5 7.5v6M7.5 10.5h6" />
    </StrokeIcon>
  );
}

export function IconZoomOut(props) {
  return (
    <StrokeIcon {...props}>
      <circle cx="10.5" cy="10.5" r="6.5" />
      <path d="M15.3 15.3 21 21" />
      <path d="M7.5 10.5h6" />
    </StrokeIcon>
  );
}
