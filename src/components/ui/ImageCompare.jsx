import { useCallback, useRef, useState } from 'react';
import { SegmentedControl } from './SegmentedControl.jsx';
import { IconSliders } from '../icons/index.jsx';
import styles from './ImageCompare.module.css';

// Two ways to compare repair stages, in one component:
//   • slider  — pass `before`/`after` data URLs; a draggable divider reveals
//     the "before" image over the "after" so the user judges the change.
//   • switch  — pass `views` (`[{ key, label, url }]`) + `value`/`onChange`;
//     a SegmentedControl flips between three (or more) stages one at a time,
//     used for the Original / MCU / MCU+Color comparison.
export function ImageCompare({
  before,
  after,
  beforeLabel = 'Before',
  afterLabel = 'After',
  hint,
  views,
  value,
  onChange,
  overlay,
  rotation = 0,
  zoom = 1,
  onWheelZoom,
}) {
  if (views && views.length > 0) {
    return <SwitchCompare views={views} value={value} onChange={onChange} hint={hint} rotation={rotation} />;
  }
  return (
    <SliderCompare
      before={before}
      after={after}
      beforeLabel={beforeLabel}
      afterLabel={afterLabel}
      hint={hint}
      overlay={overlay}
      rotation={rotation}
      zoom={zoom}
      onWheelZoom={onWheelZoom}
    />
  );
}

function SliderCompare({ before, after, beforeLabel, afterLabel, hint, overlay, rotation = 0, zoom = 1, onWheelZoom }) {
  const frameRef = useRef(null);
  const draggingRef = useRef(false);
  const [pos, setPos] = useState(50);
  // Zoom grows the frame beyond the fixed-height viewport below it; the
  // viewport scrolls (native scrollbars) so the user can pan around the
  // magnified image without any custom drag logic colliding with the
  // slider-divider drag or the break-overlay's click-to-add handler.
  const frameStyle = zoom !== 1 ? { width: `${zoom * 100}%`, height: `${460 * zoom}px` } : undefined;

  const moveTo = useCallback((clientX) => {
    const frame = frameRef.current;
    if (!frame) return;
    const rect = frame.getBoundingClientRect();
    const pct = ((clientX - rect.left) / rect.width) * 100;
    setPos(Math.max(0, Math.min(100, pct)));
  }, []);

  const onPointerDown = (e) => {
    draggingRef.current = true;
    e.currentTarget.setPointerCapture?.(e.pointerId);
    moveTo(e.clientX);
  };
  const onPointerMove = (e) => {
    if (draggingRef.current) moveTo(e.clientX);
  };
  const onPointerUp = () => {
    draggingRef.current = false;
  };

  const rot = rotation ? `rotate(${rotation}deg)` : undefined;
  return (
    <div>
      <div className={styles.zoomViewport} onWheel={onWheelZoom}>
        <div
          ref={frameRef}
          className={styles.frame}
          style={frameStyle}
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onPointerUp={onPointerUp}
          onPointerLeave={onPointerUp}
        >
          {/* "after" underneath, full frame */}
          <div className={styles.layer} style={{ transform: rot }}>
            {after && <img src={after} alt={afterLabel} className={styles.img} />}
          </div>
          {/* "before" on top, clipped to the left of the divider */}
          <div className={`${styles.layer} ${styles.beforeLayer}`} style={{ clipPath: `inset(0 ${100 - pos}% 0 0)`, transform: rot }}>
            {before && <img src={before} alt={beforeLabel} className={styles.img} />}
          </div>

          {/* caller-supplied marker layer (e.g. the active break point). Rotated
              with the images so its coordinates track the pixels. */}
          {overlay && (
            <div className={styles.layer} style={{ pointerEvents: 'none', transform: rot }}>
              {overlay}
            </div>
          )}

          <span className={`${styles.tag} ${styles.tagBefore}`}>{beforeLabel}</span>
          <span className={`${styles.tag} ${styles.tagAfter}`}>{afterLabel}</span>

          <div className={styles.divider} style={{ left: `${pos}%` }}>
            <div className={styles.handle}>
              <IconSliders size={16} color="var(--brand-ink)" />
            </div>
          </div>
        </div>
      </div>
      {hint && <div className={styles.hint}>{hint}</div>}
    </div>
  );
}

function SwitchCompare({ views, value, onChange, hint, rotation = 0 }) {
  const active = views.find((v) => v.key === value) || views[0];
  const rot = rotation ? `rotate(${rotation}deg)` : undefined;
  return (
    <div>
      <div className={styles.switchBar}>
        <SegmentedControl
          value={active.key}
          onChange={onChange}
          options={views.map((v) => ({ value: v.key, label: v.label }))}
        />
      </div>
      <div className={styles.frame} style={{ cursor: 'default' }}>
        <div className={styles.layer} style={{ transform: rot }}>
          {active.url && <img src={active.url} alt={active.label} className={styles.img} />}
        </div>
        <span className={`${styles.tag} ${styles.tagBefore}`}>{active.label}</span>
      </div>
      {hint && <div className={styles.hint}>{hint}</div>}
    </div>
  );
}
