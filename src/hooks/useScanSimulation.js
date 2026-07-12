import { useCallback, useEffect, useRef } from 'react';
import { startScan as startScanAction, scanTick, completeScan } from '../state/actions.js';

const POLL_MS = 260;
export const MAX_SCAN_THUMBS = 18;

// Drives the "scanning a disk" progress screen against the real reclaim_core
// engine: starts a recovery on the Rust side, polls its live progress, and
// flips to the results screen once the scan finishes. Exposes a `startScan`
// trigger instead of running on mount, since this hook lives at the app root
// and must stay idle until the wizard kicks off a scan.
export function useScanSimulation(dispatch) {
  const intervalRef = useRef(null);
  const handleRef = useRef(null);
  const outputDirRef = useRef(null);

  useEffect(() => () => clearInterval(intervalRef.current), []);

  const finish = useCallback(async (found) => {
    clearInterval(intervalRef.current);
    if (handleRef.current != null) {
      await window.reclaim.scan.free({ handle: handleRef.current });
      handleRef.current = null;
    }
    dispatch(completeScan(found, outputDirRef.current));
  }, [dispatch]);

  const startScan = useCallback(async ({ drive, outputDir, format }) => {
    clearInterval(intervalRef.current);
    dispatch(startScanAction());
    outputDirRef.current = outputDir;

    const { handle } = await window.reclaim.scan.start({ drive, outputDir, format });
    handleRef.current = handle;

    intervalRef.current = setInterval(async () => {
      const status = await window.reclaim.scan.poll({ handle });
      dispatch(scanTick({ elapsed: status.elapsed, found: status.found, thumbnails: status.thumbnails || [] }));

      if (status.done) {
        await finish(status.found);
      }
    }, POLL_MS);
  }, [dispatch, finish]);

  const cancelScan = useCallback(async () => {
    clearInterval(intervalRef.current);
    if (handleRef.current != null) {
      await window.reclaim.scan.cancel({ handle: handleRef.current });
      await window.reclaim.scan.free({ handle: handleRef.current });
      handleRef.current = null;
    }
  }, []);

  return { startScan, cancelScan };
}
