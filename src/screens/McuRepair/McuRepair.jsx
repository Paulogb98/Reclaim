import { useEffect, useState } from 'react';
import { useApp } from '../../state/AppContext.jsx';
import { useMcuRepair } from '../../hooks/useMcuRepair.js';
import { Button } from '../../components/ui/Button.jsx';
import { IconTile } from '../../components/ui/IconTile.jsx';
import { ImageCompare } from '../../components/ui/ImageCompare.jsx';
import { McuGuide } from './McuGuide.jsx';
import {
  IconImage,
  IconCheck,
  IconWarning,
  IconSparkle,
  IconShieldCheck,
  IconFolder,
  IconPlus,
  IconRefresh,
  IconChevronLeft,
  IconChevronRight,
  IconZoomIn,
  IconZoomOut,
} from '../../components/icons/index.jsx';
import styles from './McuRepair.module.css';

const GUIDE_SEEN_KEY = 'reclaim.mcuGuideSeen';

// Draws JVRT-style boxes over the exact MCUs that failed to decode ("início de
// bloco quebrado"). The SVG shares the image's pixel coordinate system and is
// laid over the contained <img>, so boxes land on the right blocks at any size.
function ErrorOverlay({ report }) {
  if (!report || !report.error_mcus || report.error_mcus.length === 0) return null;
  const { width, height, mcu_w: mw, mcu_h: mh, error_mcus } = report;
  if (!width || !height) return null;
  return (
    <svg
      className={styles.overlay}
      viewBox={`0 0 ${width} ${height}`}
      preserveAspectRatio="xMidYMid meet"
    >
      {error_mcus.map((e) => (
        <rect
          key={e.index}
          x={e.x * mw}
          y={e.y * mh}
          width={mw}
          height={mh}
          className={styles.overlayBox}
        />
      ))}
    </svg>
  );
}

// Break-point overlay on the repaired preview. Every break is drawn as a
// clickable red box so the user can pick which one to realign straight off the
// image (the JVRT "choose the red quadrant" workflow), not only from the numbered
// chips. The ACTIVE break also gets a dashed guide line across its MCU row.
// Rendered inside ImageCompare's overlay layer, which shares the image's
// contain-box, so the same viewBox trick as ErrorOverlay keeps it glued to the
// right pixels. The layer wrapper is pointer-events:none; each rect re-enables
// pointer events so clicks land on boxes but the slider stays draggable elsewhere.
function BreaksOverlay({ report, breaks, activeIndex, onSelect, onAddBreak, addMode, disabled }) {
  if (!report || !report.width || !report.height) return null;
  const { width, height, mcu_w: mw, mcu_h: mh } = report;
  const active = breaks[activeIndex] || null;
  // Line/box stroke widths scale with the MCU size; kept deliberately heavy so
  // the marker reads clearly over busy photo content.
  const lineW = Math.max(6, mh / 2);
  const boxW = (bold) => (bold ? Math.max(7, mh / 1.6) : Math.max(4, mh / 3));

  // Click on empty image area → add a break at that MCU. getScreenCTM already
  // folds in any rotation transform, so the mapping stays correct when rotated.
  const handleAdd = (e) => {
    const svg = e.currentTarget.ownerSVGElement || e.currentTarget;
    const pt = svg.createSVGPoint();
    pt.x = e.clientX;
    pt.y = e.clientY;
    const m = svg.getScreenCTM();
    if (!m) return;
    const p = pt.matrixTransform(m.inverse());
    onAddBreak(p.x / mw, p.y / mh);
  };
  const stop = (e) => e.stopPropagation();

  return (
    <svg
      viewBox={`0 0 ${width} ${height}`}
      preserveAspectRatio="xMidYMid meet"
      style={{ width: '100%', height: '100%' }}
    >
      {/* In add-mode the whole image is a click target (disables the slider drag
          while active); otherwise it stays inert so the divider is draggable. */}
      {addMode && !disabled && (
        <rect
          x={0}
          y={0}
          width={width}
          height={height}
          fill="rgba(192, 86, 74, 0.06)"
          style={{ pointerEvents: 'auto', cursor: 'crosshair' }}
          onPointerDown={stop}
          onClick={handleAdd}
        />
      )}
      {active && (
        <line
          x1={0}
          x2={width}
          y1={active.y * mh + mh / 2}
          y2={active.y * mh + mh / 2}
          stroke="var(--error)"
          strokeWidth={lineW}
          strokeDasharray={`${mw * 3} ${mw * 1.5}`}
          opacity={0.95}
        />
      )}
      {breaks.map((b, i) => {
        const isActive = i === activeIndex;
        return (
          <g key={b.index}>
            {/* white halo underneath for contrast on any background */}
            <rect
              x={b.x * mw}
              y={b.y * mh}
              width={mw * 2}
              height={mh}
              fill="none"
              stroke="rgba(255,255,255,0.9)"
              strokeWidth={boxW(isActive) + 3}
              style={{ pointerEvents: 'none' }}
            />
            <rect
              x={b.x * mw}
              y={b.y * mh}
              width={mw * 2}
              height={mh}
              fill={isActive ? 'rgba(224, 64, 48, 0.35)' : 'rgba(224, 64, 48, 0.15)'}
              stroke="var(--error)"
              strokeWidth={boxW(isActive)}
              opacity={1}
              style={{ pointerEvents: disabled || addMode ? 'none' : 'auto', cursor: 'pointer' }}
              onPointerDown={stop}
              onClick={() => !disabled && onSelect(i)}
            >
              <title>{`#${i + 1}`}</title>
            </rect>
          </g>
        );
      })}
    </svg>
  );
}

export function McuRepair() {
  const { t } = useApp();
  const mcu = useMcuRepair();
  const s = mcu.state;

  const [showGuide, setShowGuide] = useState(false);
  const [doneView, setDoneView] = useState(null);
  const [addMode, setAddMode] = useState(false); // click-to-add-break mode on the compare image
  const [zoom, setZoom] = useState(1); // magnifies the compare image so tight breaks are easier to click
  const ZOOM_MIN = 1;
  const ZOOM_MAX = 4;
  const clampZoom = (z) => Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Math.round(z * 100) / 100));
  const zoomIn = () => setZoom((z) => clampZoom(z + 0.5));
  const zoomOut = () => setZoom((z) => clampZoom(z - 0.5));
  const zoomReset = () => setZoom(1);
  const onWheelZoom = (e) => {
    if (!e.ctrlKey && !e.metaKey) return; // plain wheel still scrolls/pans the viewport
    e.preventDefault();
    setZoom((z) => clampZoom(z + (e.deltaY < 0 ? 0.25 : -0.25)));
  };

  // Show the walkthrough automatically the first time this screen is opened.
  useEffect(() => {
    if (!localStorage.getItem(GUIDE_SEEN_KEY)) setShowGuide(true);
  }, []);

  // Keyboard while reviewing: ← → nudge the active break's shift (±10 with
  // Shift held), ↑ ↓ walk the break list.
  useEffect(() => {
    if (s.stage !== 'mcuReview') return undefined;
    const onKey = (e) => {
      const step = e.shiftKey ? 10 : 1;
      if (e.key === 'ArrowLeft') mcu.nudgeShift(-step);
      else if (e.key === 'ArrowRight') mcu.nudgeShift(step);
      else if (e.key === 'ArrowUp') {
        e.preventDefault();
        mcu.stepBreak(-1);
      } else if (e.key === 'ArrowDown') {
        e.preventDefault();
        mcu.stepBreak(1);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [s.stage, mcu]);

  const dismissGuide = () => {
    localStorage.setItem(GUIDE_SEEN_KEY, '1');
    setShowGuide(false);
  };

  if (showGuide) {
    return (
      <div className={styles.screen}>
        <McuGuide onDone={dismissGuide} />
      </div>
    );
  }

  const report = s.mcuReport;
  const unsupported = report && report.baseline === false;
  const breaks = report ? report.error_count : 0;

  const doneViews = [{ key: 'original', label: t.mcuViewOriginal, url: s.beforeUrl }];
  if (s.mcuUrl) doneViews.push({ key: 'mcu', label: t.mcuViewMcu, url: s.mcuUrl });
  const activeDoneView = doneView || doneViews[doneViews.length - 1].key;

  const showPreview = s.file && (s.stage === 'analyzing' || s.stage === 'analyzed' || s.stage === 'repairing');

  return (
    <div className={styles.screen}>
      <div className={styles.headerRow}>
        <div className={styles.headerText}>
          <div className={styles.eyebrow}>{t.mcuEyebrow}</div>
          <h2 className={styles.title}>{t.mcuTitle}</h2>
          <div className={styles.subtitle}>{t.mcuSubtitle}</div>
        </div>
        <div className={styles.headerActions}>
          <Button variant="outline" size="sm" icon={<IconShieldCheck size={15} />} onClick={() => setShowGuide(true)}>
            {t.mcuGuideBtn}
          </Button>
          {s.stage !== 'input' && s.stage !== 'done' && (
            <Button variant="outline" size="sm" icon={<IconPlus size={15} strokeWidth={1.8} />} onClick={mcu.reset}>
              {t.mcuNewImage}
            </Button>
          )}
        </div>
      </div>

      {/* ── Input ─────────────────────────────────────────── */}
      {s.stage === 'input' && (
        <div
          role="button"
          tabIndex={0}
          className={styles.dropZone}
          onClick={mcu.pickImage}
          onKeyDown={(e) => (e.key === 'Enter' || e.key === ' ') && mcu.pickImage()}
        >
          <div className={styles.dropIconCircle}>
            <IconImage size={30} />
          </div>
          <div className={styles.dropTitle}>{t.mcuDropTitle}</div>
          <div className={styles.dropHint}>{t.mcuDropHint}</div>
          <div className={styles.dropCta}>{t.mcuSelectImage}</div>
        </div>
      )}

      {/* File tab + preview with the broken-MCU overlay */}
      {showPreview && (
        <>
          <div className={styles.fileTab}>
            <IconImage size={16} color="var(--brand)" />
            <div className={styles.fileTabName} title={s.file.name}>{s.file.name}</div>
          </div>
          {s.beforeUrl && (
            <div className={styles.previewWrap}>
              <div className={styles.previewInner}>
                <img src={s.beforeUrl} alt={s.file.name} className={styles.previewImg} />
                {s.stage === 'analyzed' && !unsupported && <ErrorOverlay report={report} />}
              </div>
            </div>
          )}
        </>
      )}

      {/* ── Analysis (analyzing / analyzed) ───────────────── */}
      {s.stage === 'analyzing' && (
        <div className={styles.busyWrap}>
          <div className={styles.busySpinner} />
          <div>
            <div className={styles.stageTitle}>{t.mcuAnalyzingTitle}</div>
            <div className={styles.stageSub}>{t.mcuAnalyzingSub}</div>
          </div>
        </div>
      )}

      {s.stage === 'analyzed' && (
        <>
          {unsupported ? (
            <>
              <div className={styles.card}>
                <div className={styles.cardHeaderRow}>
                  <IconTile size={44} background="var(--warning-bg)" color="var(--warning)">
                    <IconWarning size={22} />
                  </IconTile>
                  <div style={{ flex: 1 }}>
                    <div className={styles.cardTitle}>{t.mcuUnsupportedTitle}</div>
                    <div className={styles.cardText}>{t.mcuUnsupportedBody(report.unsupported_reason)}</div>
                  </div>
                </div>
              </div>
              <div className={styles.ctaRow}>
                <div className={styles.spacer} />
                <Button variant="primary" onClick={mcu.reset}>{t.mcuNewImage}</Button>
              </div>
            </>
          ) : (
            <>
              <div className={styles.stageBlock}>
                <div className={styles.stageTitle}>
                  {breaks > 0 ? t.mcuAnalyzedIssuesTitle : t.mcuAnalyzedCleanTitle}
                </div>
                <div className={styles.stageSub}>
                  {breaks > 0 ? t.mcuBreaksFound(breaks) : t.mcuAnalyzedCleanSub}
                </div>
              </div>

              <div className={styles.sectionLabel}>{t.mcuAnalysisLabel}</div>
              <div className={styles.statGrid}>
                <div className={styles.statCell}>
                  <div className={styles.statValue}>{report.width}×{report.height}</div>
                  <div className={styles.statLabel}>{t.mcuStatPixels}</div>
                </div>
                <div className={styles.statCell}>
                  <div className={styles.statValue}>{report.mcus_per_row}×{report.mcu_rows}</div>
                  <div className={styles.statLabel}>{t.mcuStatGrid}</div>
                </div>
                <div className={styles.statCell}>
                  <div className={styles.statValue} style={{ color: breaks > 0 ? 'var(--error)' : 'var(--success)' }}>
                    {breaks}
                  </div>
                  <div className={styles.statLabel}>{t.mcuStatBreaks}</div>
                </div>
              </div>

              {s.error && (
                <div className={styles.errorNote}>
                  <IconWarning size={16} color="var(--error)" style={{ flexShrink: 0, marginTop: 1 }} />
                  <div className={styles.errorText}>{t.mcuErrorTitle}: {s.error}</div>
                </div>
              )}

              <div className={styles.ctaRow}>
                <div className={styles.spacer} />
                <Button variant="primary" icon={<IconSparkle size={16} />} onClick={mcu.applyMcu}>
                  {t.mcuApplyBtn}
                </Button>
              </div>
            </>
          )}
        </>
      )}

      {/* ── Repairing (busy) ───────────────────────────────── */}
      {s.stage === 'repairing' && (
        <div className={styles.busyWrap}>
          <div className={styles.busySpinner} />
          <div>
            <div className={styles.stageTitle}>{t.mcuRepairingTitle}</div>
            <div className={styles.stageSub}>{t.mcuRepairingSub}</div>
          </div>
        </div>
      )}

      {/* ── MCU before/after review + break-by-break shift ── */}
      {s.stage === 'mcuReview' && (() => {
        const brk = s.breaks[s.activeBreak] || null;
        const shift = (brk && s.breakShifts[brk.index]) || 0;
        return (
        <>
          <div className={styles.stageBlock}>
            <div className={styles.stageTitle}>{t.mcuReviewTitle}</div>
            <div className={styles.stageSub}>{t.mcuReviewSub}</div>
          </div>
          <div className={styles.compareToolbar}>
            <button
              type="button"
              className={styles.toolBtn}
              data-active={addMode}
              onClick={() => setAddMode((v) => !v)}
              disabled={s.shifting}
            >
              <IconPlus size={15} strokeWidth={2} />
              {addMode ? t.mcuAddBreakOn : t.mcuAddBreak}
            </button>
            <button type="button" className={styles.toolBtn} onClick={mcu.rotate} disabled={s.shifting}>
              <IconRefresh size={15} />
              {t.mcuRotate}
            </button>
            <div className={styles.zoomGroup}>
              <button type="button" className={styles.toolBtn} onClick={zoomOut} disabled={zoom <= ZOOM_MIN} aria-label={t.mcuZoomOut}>
                <IconZoomOut size={15} />
              </button>
              <button type="button" className={styles.zoomLevel} onClick={zoomReset} disabled={zoom === 1} title={t.mcuZoomReset}>
                {Math.round(zoom * 100)}%
              </button>
              <button type="button" className={styles.toolBtn} onClick={zoomIn} disabled={zoom >= ZOOM_MAX} aria-label={t.mcuZoomIn}>
                <IconZoomIn size={15} />
              </button>
            </div>
          </div>
          <div className={styles.compareWrap}>
            <ImageCompare
              before={s.beforeUrl}
              after={s.mcuUrl}
              beforeLabel={t.mcuLabelOriginal}
              afterLabel={t.mcuLabelRepaired}
              rotation={s.orientation}
              zoom={zoom}
              onWheelZoom={onWheelZoom}
              overlay={
                <BreaksOverlay
                  report={s.mcuReport}
                  breaks={s.breaks}
                  activeIndex={s.activeBreak}
                  onSelect={mcu.selectBreak}
                  onAddBreak={(c, r) => {
                    mcu.addBreak(c, r);
                    setAddMode(false);
                  }}
                  addMode={addMode}
                  disabled={s.shifting}
                />
              }
            />
          </div>

          {/* Break-point navigator: fix one break, then the next (JVRT) */}
          {s.breaks.length > 0 ? (
            <div className={styles.breakBar}>
              <div className={styles.breakHead}>
                <div style={{ flex: 1, minWidth: 0 }}>
                  <div className={styles.checkName}>
                    {t.mcuBreaksLabel} — {s.activeBreak + 1} / {s.breaks.length}
                    {brk && (
                      <span className={styles.badge}>
                        {brk.kind === 'error'
                          ? t.mcuBreakKindError
                          : brk.kind === 'manual'
                            ? t.mcuBreakKindManual
                            : t.mcuBreakKindSuspect}
                      </span>
                    )}
                  </div>
                  <div className={styles.checkDesc}>
                    {brk ? t.mcuBreakPos(brk.y + 1, brk.x + 1) : ''}
                  </div>
                </div>
                <div className={styles.shiftControls}>
                  <button type="button" className={styles.navBtn} onClick={() => mcu.stepBreak(-1)} disabled={s.shifting || s.activeBreak === 0} aria-label="previous break">
                    <IconChevronLeft size={18} />
                  </button>
                  <button type="button" className={styles.navBtn} onClick={() => mcu.stepBreak(1)} disabled={s.shifting || s.activeBreak >= s.breaks.length - 1} aria-label="next break">
                    <IconChevronRight size={18} />
                  </button>
                </div>
              </div>
              <div className={styles.breakChips}>
                {s.breaks.map((b, i) => (
                  <button
                    type="button"
                    key={b.index}
                    className={styles.breakChip}
                    data-active={i === s.activeBreak}
                    data-kind={b.kind}
                    onClick={() => mcu.selectBreak(i)}
                    disabled={s.shifting}
                    title={t.mcuBreakPos(b.y + 1, b.x + 1)}
                  >
                    {i + 1}
                    {(s.breakShifts[b.index] || 0) !== 0 && <span className={styles.breakChipDot} />}
                  </button>
                ))}
              </div>

              {/* Shift controls for the ACTIVE break only */}
              <div className={styles.shiftRow} style={{ marginTop: 12 }}>
                <div style={{ flex: 1, minWidth: 0 }}>
                  <div className={styles.checkName}>{t.mcuShiftLabel}</div>
                  <div className={styles.checkDesc}>{t.mcuShiftHint}</div>
                </div>
                <div className={styles.shiftControls}>
                  <button type="button" className={styles.navBtn} onClick={() => mcu.nudgeShift(-1)} disabled={s.shifting} aria-label="shift left">
                    <IconChevronLeft size={18} />
                  </button>
                  <div className={styles.shiftValue}>{shift > 0 ? `+${shift}` : shift}</div>
                  <button type="button" className={styles.navBtn} onClick={() => mcu.nudgeShift(1)} disabled={s.shifting} aria-label="shift right">
                    <IconChevronRight size={18} />
                  </button>
                </div>
              </div>
            </div>
          ) : (
            <div className={styles.shiftRow}>
              <div style={{ flex: 1, minWidth: 0 }}>
                <div className={styles.checkName}>{t.mcuBreaksLabel}</div>
                <div className={styles.checkDesc}>{t.mcuNoBreaks}</div>
              </div>
            </div>
          )}

          {/* Automatic color de-cast (coefficient-space, runs with the structural repair) */}
          <button
            type="button"
            className={styles.optionRow}
            style={{ marginTop: 12 }}
            data-selected={s.fixColors}
            onClick={mcu.toggleFixColors}
            disabled={s.shifting}
          >
            <IconTile size={30} radius={9} background={s.fixColors ? 'var(--brand)' : 'var(--surface2)'} color={s.fixColors ? 'var(--brand-ink)' : 'var(--faint)'}>
              {s.fixColors ? <IconCheck size={16} strokeWidth={2.4} /> : <IconPlus size={15} strokeWidth={1.8} />}
            </IconTile>
            <div style={{ flex: 1, minWidth: 0 }}>
              <div className={styles.optionName}>
                {t.mcuFixColorsLabel}
                <span className={styles.badge}>{t.mcuExperimental}</span>
              </div>
              <div className={styles.optionDesc}>{t.mcuFixColorsHint}</div>
            </div>
          </button>

          <div className={styles.ctaRow}>
            <Button variant="outline" onClick={mcu.revertMcu}>{t.mcuRevert}</Button>
            <div className={styles.spacer} />
            <Button variant="primary" icon={<IconCheck size={15} strokeWidth={2} />} onClick={mcu.confirmMcu}>
              {t.mcuKeep}
            </Button>
          </div>
        </>
        );
      })()}

      {/* ── Done (before/after compare + export) ───────────── */}
      {s.stage === 'done' && (
        <>
          <div className={styles.stageBlock}>
            <div className={styles.stageTitle}>{t.mcuDoneTitle}</div>
            <div className={styles.stageSub}>{t.mcuDoneSub}</div>
          </div>
          <div className={styles.compareWrap}>
            <ImageCompare views={doneViews} value={activeDoneView} onChange={setDoneView} />
          </div>
          <div className={styles.doneMeta}>
            <IconTile background="var(--mint)">
              <IconImage color="var(--brand)" />
            </IconTile>
            <div style={{ flex: 1, minWidth: 0 }}>
              <div className={styles.doneMetaLabel}>{t.mcuFinalLabel}</div>
              <div className={styles.doneMetaName}>{s.finalPath}</div>
            </div>
          </div>
          <div className={styles.ctaRow}>
            <Button variant="outline" icon={<IconRefresh size={15} />} onClick={mcu.reset}>
              {t.mcuRepairAnother}
            </Button>
            <div className={styles.spacer} />
            <Button variant="primary" icon={<IconFolder size={15} />} onClick={mcu.openFolder}>
              {t.openFolder}
            </Button>
          </div>
        </>
      )}
    </div>
  );
}
