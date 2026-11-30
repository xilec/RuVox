import { create } from 'zustand';
import type { EntryId, SynthesisProgressPayload } from '../lib/tauri';

/**
 * Latest `synthesis_progress` payload per in-flight entry, keyed by entry id.
 *
 * A store rather than queue-list state on purpose: the backend emits about one
 * event per second per run, and re-rendering the whole list on every tick
 * would make the timer line expensive. Only the row that selects its own entry
 * from this store re-renders.
 */
interface SynthesisProgressState {
  byEntry: ReadonlyMap<EntryId, SynthesisProgressPayload>;
  /** Record a payload for its entry, replacing the previous one. */
  setProgress: (payload: SynthesisProgressPayload) => void;
  /** Forget an entry's payload — its run ended or a new one started. */
  clearProgress: (entryId: EntryId) => void;
}

export const useSynthesisProgress = create<SynthesisProgressState>((set) => ({
  byEntry: new Map(),
  setProgress: (payload) =>
    set((state) => {
      const byEntry = new Map(state.byEntry);
      byEntry.set(payload.entry_id, payload);
      return { byEntry };
    }),
  clearProgress: (entryId) =>
    set((state) => {
      if (!state.byEntry.has(entryId)) return state;
      const byEntry = new Map(state.byEntry);
      byEntry.delete(entryId);
      return { byEntry };
    }),
}));

/**
 * The latest payload for `entryId`, or `null`. Returns the stored payload
 * object itself, so an update to another entry keeps this reference stable and
 * does not re-render the caller.
 */
export function useEntrySynthesisProgress(
  entryId: EntryId,
): SynthesisProgressPayload | null {
  return useSynthesisProgress(
    (state) => state.byEntry.get(entryId) ?? null,
  );
}
