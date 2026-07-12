import { useCallback, useRef, useState } from 'react';

const basename = (p) => p.split(/[\\/]/).pop();
const dirname = (p) => {
  const i = Math.max(p.lastIndexOf('\\'), p.lastIndexOf('/'));
  return i === -1 ? p : p.slice(0, i);
};
const withSuffix = (p, suffix) => {
  const dot = p.lastIndexOf('.');
  return dot === -1 ? `${p}_${suffix}` : `${p.slice(0, dot)}_${suffix}${p.slice(dot)}`;
};

const repair = () => window.reclaim?.repair;

// Merge decode-error MCUs and silent-desync suspects into the ordered list of
// break points the user walks through (JVRT workflow). Error MCUs cluster
// tightly at a desync (bit-level resync flags several in a row); only the
// first of each cluster is a useful anchor — a shift applied there realigns
// everything after it.
const BREAK_GAP = 8; // MCUs; matches the core's change-point window
const MAX_BREAKS = 200;
function buildBreaks(report) {
  const errors = (report?.error_mcus || []).map((e) => ({ ...e, kind: 'error' }));
  const suspects = (report?.suspect_mcus || []).map((e) => ({ ...e, kind: 'suspect' }));
  const all = [...errors, ...suspects].sort((a, b) => a.index - b.index);
  const merged = [];
  for (const b of all) {
    const last = merged[merged.length - 1];
    if (!last || b.index - last.index > BREAK_GAP) merged.push(b);
    else if (last.kind === 'suspect' && b.kind === 'error') merged[merged.length - 1] = b;
  }
  return merged.slice(0, MAX_BREAKS);
}

const INITIAL = {
  stage: 'input', // input | analyzing | analyzed | repairing | mcuReview | done
  file: null,
  beforeUrl: null,
  mcuReport: null, // analyzeMcu result (grid, error_mcus, baseline, …)
  // Automatic DC re-baseline (color/brightness cast bands). ON by default; the
  // core still skips it on clean files, and the user can toggle it off to see
  // the pure structural repair.
  fixColors: true,
  orientation: 0, // display-only rotation (0/90/180/270); does NOT touch pixels/MCU coords
  breaks: [], // break points [{ index, x, y, kind: error|suspect|manual }], scan order
  activeBreak: 0, // which break the shift controls are editing (position in `breaks`)
  breakShifts: {}, // { mcuIndex: shift } — keyed by the break's MCU index (stable under insert)
  shifting: false, // a shift re-render is in flight
  mcuPath: null,
  mcuUrl: null,
  finalPath: null,
  error: null,
};

// Drives the single-image, staged MCU Repair workflow. Everything is local to
// this hook (no global reducer): decode → detect breaks → re-align → confirm.
export function useMcuRepair() {
  const [s, setS] = useState(INITIAL);
  const tokenRef = useRef(0);
  const patch = useCallback((u) => setS((prev) => ({ ...prev, ...u })), []);

  const reset = useCallback(() => {
    tokenRef.current += 1;
    setS(INITIAL);
  }, []);

  // Stage 1-2: pick an image, preview it, then decode the JPEG scan and map the
  // broken MCUs with the bitstream engine (analyzeMcu).
  const pickImage = useCallback(async () => {
    if (!repair()) return;
    const picked = await repair().pickFile();
    if (picked.canceled) return;
    const token = (tokenRef.current += 1);

    const file = { path: picked.path, name: basename(picked.path) };
    setS({ ...INITIAL, stage: 'analyzing', file });

    const preview = await repair().readPreview({ filePath: file.path });
    if (tokenRef.current !== token) return;
    setS((prev) => ({ ...prev, beforeUrl: preview?.dataUrl || null }));

    let mcuReport = null;
    try {
      mcuReport = await repair().analyzeMcu({ filePath: file.path });
    } catch (e) {
      if (tokenRef.current !== token) return;
      patch({ stage: 'analyzed', error: String(e?.message || e) });
      return;
    }
    if (tokenRef.current !== token) return;
    patch({ stage: 'analyzed', mcuReport, breaks: buildBreaks(mcuReport) });
  }, [patch]);

  // Stage 3-4: run the MCU repair engine (auto DC re-baseline + the per-break
  // shifts accepted so far) and load the repaired preview for comparison.
  const runRepair = useCallback(
    async (breakShifts, fixColors) => {
      const token = tokenRef.current;
      const { file, breaks } = s;
      if (!file) return;
      const mcuPath = withSuffix(file.path, 'mcu');
      const shifts = breaks
        .map((b) => ({ at: b.index, shift: breakShifts[b.index] || 0 }))
        .filter((sh) => sh.shift !== 0);
      try {
        await repair().repairMcu({ filePath: file.path, outputPath: mcuPath, ops: { fix_colors: fixColors, shifts } });
        const preview = await repair().readPreview({ filePath: mcuPath });
        if (tokenRef.current !== token) return null;
        return { mcuPath, mcuUrl: preview?.dataUrl || null };
      } catch (e) {
        patch({ error: String(e?.message || e) });
        return null;
      }
    },
    [s, patch],
  );

  const applyMcu = useCallback(async () => {
    if (!s.file) return;
    patch({ stage: 'repairing', error: null, breakShifts: {}, activeBreak: 0 });
    const res = await runRepair({}, s.fixColors);
    if (!res) {
      patch({ stage: 'analyzed' });
      return;
    }
    patch({ stage: 'mcuReview', mcuPath: res.mcuPath, mcuUrl: res.mcuUrl });
  }, [s.file, s.fixColors, runRepair, patch]);

  // Manual realignment of the ACTIVE break point: adjust its shift, re-run the
  // repair with every break's accumulated shift, swap in the fresh preview.
  const nudgeShift = useCallback(
    async (delta) => {
      if (s.stage !== 'mcuReview' || s.shifting || s.breaks.length === 0) return;
      const brk = s.breaks[s.activeBreak];
      if (!brk) return;
      const next = { ...s.breakShifts, [brk.index]: (s.breakShifts[brk.index] || 0) + delta };
      patch({ shifting: true, breakShifts: next });
      const res = await runRepair(next, s.fixColors);
      patch({ shifting: false, ...(res ? { mcuUrl: res.mcuUrl } : {}) });
    },
    [s.stage, s.shifting, s.breaks, s.activeBreak, s.breakShifts, s.fixColors, runRepair, patch],
  );

  // Walk the break list: select directly (chip click) or step to the
  // previous/next break once the current one looks aligned.
  const selectBreak = useCallback(
    (i) => {
      if (s.breaks.length === 0) return;
      const clamped = Math.max(0, Math.min(s.breaks.length - 1, i));
      patch({ activeBreak: clamped });
    },
    [s.breaks, patch],
  );
  const stepBreak = useCallback((delta) => selectBreak(s.activeBreak + delta), [s.activeBreak, selectBreak]);

  // Add a break the detector missed: the user clicks a tear on the image and
  // gets a shiftable anchor there. `col`/`row` are MCU grid coordinates. Kept
  // sorted by scan-order index; a click on an existing break just selects it.
  const addBreak = useCallback(
    (col, row) => {
      const report = s.mcuReport;
      if (!report || s.shifting) return;
      const mx = report.mcus_per_row || 1;
      const c = Math.max(0, Math.min(mx - 1, Math.round(col)));
      const r = Math.max(0, Math.min((report.mcu_rows || 1) - 1, Math.round(row)));
      const index = r * mx + c;
      const existing = s.breaks.findIndex((b) => b.index === index);
      if (existing !== -1) {
        patch({ activeBreak: existing });
        return;
      }
      const next = [...s.breaks, { index, x: c, y: r, kind: 'manual' }].sort((a, b) => a.index - b.index);
      patch({ breaks: next, activeBreak: next.findIndex((b) => b.index === index) });
    },
    [s.mcuReport, s.breaks, s.shifting, patch],
  );

  // Display-only rotation of the preview (0→90→180→270). The MCU grid and every
  // overlay coordinate stay in stored geometry; only the CSS transform changes,
  // so break selection and shifts are unaffected.
  const rotate = useCallback(() => patch({ orientation: (s.orientation + 90) % 360 }), [s.orientation, patch]);

  const toggleFixColors = useCallback(async () => {
    const next = !s.fixColors;
    patch({ fixColors: next });
    if (s.stage === 'mcuReview' && !s.shifting) {
      patch({ shifting: true });
      const res = await runRepair(s.breakShifts, next);
      patch({ shifting: false, ...(res ? { mcuUrl: res.mcuUrl } : {}) });
    }
  }, [s.fixColors, s.stage, s.shifting, s.breakShifts, runRepair, patch]);

  const revertMcu = useCallback(
    () => patch({ stage: 'analyzed', mcuPath: null, mcuUrl: null, breakShifts: {}, activeBreak: 0 }),
    [patch],
  );

  // Stage 5: the user is happy with the structural repair (+ in-repair de-cast)
  // — finish on the `_mcu` file. No further whole-image color step.
  const confirmMcu = useCallback(() => patch({ stage: 'done', finalPath: s.mcuPath }), [s.mcuPath, patch]);

  const openFolder = useCallback(() => {
    if (s.finalPath && window.reclaim) window.reclaim.shell.openFolder({ path: dirname(s.finalPath) });
  }, [s.finalPath]);

  return {
    state: s,
    pickImage,
    applyMcu,
    nudgeShift,
    selectBreak,
    stepBreak,
    addBreak,
    rotate,
    toggleFixColors,
    revertMcu,
    confirmMcu,
    openFolder,
    reset,
  };
}
