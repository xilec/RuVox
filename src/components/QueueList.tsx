import { useEffect, useLayoutEffect, useState, useCallback, useMemo, useRef } from 'react';
import {
  Stack,
  Group,
  Text,
  Badge,
  ActionIcon,
  ScrollArea,
  Menu,
  Button,
} from '@mantine/core';
import { modals } from '@mantine/modals';
import { notifications } from '@mantine/notifications';
import { commands, events } from '../lib/tauri';
import type {
  TextEntry,
  EntryId,
  SynthesisProgressPayload,
} from '../lib/tauri';
import { formatError } from '../lib/errors';
import { useT } from '../lib/i18n';
import { useTauriEvents } from '../lib/useTauriEvents';
import { useSelectedEntry } from '../stores/selectedEntry';
import { useSearchQuery } from '../stores/searchQuery';
import {
  useEntrySynthesisProgress,
  useSynthesisProgress,
} from '../stores/synthesisProgress';
import { formatDuration } from '../lib/format';
import { GenerationParamsDialog } from '../dialogs/GenerationParamsDialog';
import { entryDisplayTitle } from '../lib/entryTitle';
import { STATUS_KEY, statusBadgeColor } from '../lib/entryStatus';
import { IconPlay, IconLocate, IconStar } from './icons';
import classes from './QueueList.module.css';

/** Which failure treatment a card needs, if any: a hard `error` (even when
 * the stored reason is missing), or a playable entry whose last regeneration
 * failed (old audio kept) — the backend stores both in `error_message`. */
function failureTone(entry: TextEntry): 'error' | 'warning' | null {
  if (entry.status === 'error') return 'error';
  if (entry.error_message === null) return null;
  if (entry.status === 'ready' || entry.status === 'playing') return 'warning';
  return null;
}

/** Immutable set removal: keeps the previous reference when the id is absent,
 * so a no-op busy-state update does not re-render the queue. */
function withoutId(
  ids: ReadonlySet<EntryId>,
  id: EntryId,
): ReadonlySet<EntryId> {
  if (!ids.has(id)) return ids;
  const next = new Set(ids);
  next.delete(id);
  return next;
}

interface FailureNoteProps {
  tone: 'error' | 'warning';
  /** Raw stored `TextEntry.error_message`; identifies the failure across a UI
   * language switch, so relabelling does not reset the expanded state. */
  errorMessage: string;
  /** Localized prefix followed by the engine's message, verbatim. */
  message: string;
  hint?: string;
  retryBusy: boolean;
  onRetry: () => void;
}

/** Persistent failure block on a queue card: the stored reason clamped to two
 * lines, an expand toggle when the clamp hides text, and the shared retry
 * action. Rendered from `TextEntry.error_message`, so it survives a restart
 * and does not depend on the `tts_error` toast. */
function FailureNote({
  tone,
  errorMessage,
  message,
  hint,
  retryBusy,
  onRetry,
}: FailureNoteProps) {
  const tt = useT();
  const [expanded, setExpanded] = useState(false);
  const [overflowing, setOverflowing] = useState(false);
  const textRef = useRef<HTMLDivElement>(null);

  // A different stored failure means a different error: start collapsed again.
  // Keyed on the raw message, not the localized prefix, so switching the UI
  // language does not collapse a reason the user has expanded.
  useEffect(() => {
    setExpanded(false);
  }, [errorMessage]);

  useLayoutEffect(() => {
    const el = textRef.current;
    // An expanded element is not clamped, so it cannot report overflow — keep
    // the measured flag and let the collapse re-measure.
    if (el === null || expanded) return;
    const measure = () => {
      setOverflowing(el.scrollHeight > el.clientHeight + 1);
    };
    measure();
    if (typeof ResizeObserver === 'undefined') return;
    // The navbar width is user-resizable, so the two-line clamp can start or
    // stop overflowing without the message changing.
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, [message, expanded]);

  return (
    <div
      className={tone === 'error' ? classes.failureError : classes.failureWarning}
      data-synthesis-failure={tone}
    >
      <div
        ref={textRef}
        className={`${classes.failureText} ${
          expanded ? classes.failureTextExpanded : classes.failureTextClamped
        }`}
        title={message}
        data-failure-text
      >
        {message}
      </div>
      {hint !== undefined && <div className={classes.failureHint}>{hint}</div>}
      <Group gap="xs" mt={4} wrap="wrap" justify="space-between">
        <Button
          size="compact-xs"
          variant="light"
          color={tone === 'error' ? 'red' : 'yellow'}
          loading={retryBusy}
          disabled={retryBusy}
          aria-label={tt('queue.error.retry')}
          onClick={(e) => {
            e.stopPropagation();
            onRetry();
          }}
        >
          {tt('queue.error.retry')}
        </Button>
        {overflowing && (
          <Button
            size="compact-xs"
            variant="subtle"
            color="gray"
            onClick={(e) => {
              e.stopPropagation();
              setExpanded((value) => !value);
            }}
          >
            {expanded ? tt('queue.error.collapse') : tt('queue.error.show_full')}
          </Button>
        )}
      </Group>
    </div>
  );
}

/** How often the elapsed timer recomputes the displayed seconds. */
const ELAPSED_TICK_MS = 1000;

interface SynthesisProgressLineProps {
  entry: TextEntry;
  /** Card preview, used by the cancel button's accessible label so the
   * action names the entry. */
  entryLabel: string;
  cancelBusy: boolean;
  onCancelSynthesis: (id: string) => void;
}

/**
 * Stage text plus the optional estimate, e.g. «Синтез… 0:42» or
 * «Сохранение… 1:07 · осталось ~12 мин». The estimate is whole minutes and
 * never below one, so a sub-minute remainder still reads as «~1 мин»; without
 * a measurement the backend sends `eta_sec: null` and the stage stands alone.
 */
function stageLine(
  tt: ReturnType<typeof useT>,
  elapsedSec: number,
  progress: SynthesisProgressPayload | null,
): string {
  const stage =
    progress?.stage === 'saving'
      ? tt('queue.synthesis.stage.saving')
      : tt('queue.synthesis.stage.synthesizing');
  const line = `${stage} ${formatDuration(elapsedSec)}`;
  if (progress?.eta_sec == null) return line;
  const minutes = Math.max(1, Math.round(progress.eta_sec / 60));
  return `${line} · ${tt('queue.synthesis.eta', [minutes])}`;
}

/**
 * Per-card synthesis stage line: the indeterminate bar and elapsed time for
 * `processing`, «В очереди» for `pending`, plus the always-visible cancel
 * action.
 *
 * The tick lives in this component on purpose: its state update re-renders
 * only this line, not `QueueItem` or the queue list. `TextEntry` carries no
 * start timestamp, so the clock starts when the card observes `processing`
 * (on mount or on a `pending -> processing` update) and restarts after an
 * application restart.
 */
function SynthesisProgressLine({
  entry,
  entryLabel,
  cancelBusy,
  onCancelSynthesis,
}: SynthesisProgressLineProps) {
  const tt = useT();
  // Subscribed here, not passed down from the list: a progress tick re-renders
  // this line only, never the item or the queue.
  const progress = useEntrySynthesisProgress(entry.id);
  const isProcessing = entry.status === 'processing';
  const [elapsedSec, setElapsedSec] = useState(0);
  const startedAtRef = useRef<number | null>(null);

  useEffect(() => {
    if (!isProcessing) {
      startedAtRef.current = null;
      return;
    }
    startedAtRef.current = Date.now();
    setElapsedSec(0);
    const interval = window.setInterval(() => {
      if (startedAtRef.current === null) return;
      // Clamp: a backward system-clock jump must not render a negative
      // elapsed time (`-60:00`).
      setElapsedSec(
        Math.max(0, Math.floor((Date.now() - startedAtRef.current) / 1000)),
      );
    }, ELAPSED_TICK_MS);
    return () => {
      // Terminal status or unmount: no runner is left to count.
      window.clearInterval(interval);
      startedAtRef.current = null;
    };
  }, [isProcessing]);

  if (entry.status !== 'pending' && entry.status !== 'processing') return null;

  return (
    <div className={classes.synthesisLine} data-synthesis-progress={entry.status}>
      {isProcessing ? (
        <>
          <div className={classes.synthesisTrack} aria-hidden="true">
            <div className={classes.synthesisBar} />
          </div>
          <Text
            className={classes.synthesisStage}
            data-synthesis-elapsed
            data-synthesis-stage={progress?.stage ?? 'synthesizing'}
          >
            {stageLine(tt, elapsedSec, progress)}
          </Text>
        </>
      ) : (
        <Text className={classes.synthesisStage}>{tt('queue.synthesis.queued')}</Text>
      )}
      <Button
        className={classes.synthesisCancel}
        size="compact-xs"
        variant="subtle"
        color="gray"
        disabled={cancelBusy}
        aria-busy={cancelBusy}
        aria-label={tt('queue.synthesis.cancel_aria', [entryLabel])}
        data-synthesis-cancel
        onClick={(e) => {
          e.stopPropagation();
          onCancelSynthesis(entry.id);
        }}
      >
        {tt('queue.synthesis.cancel')}
      </Button>
    </div>
  );
}

interface QueueItemProps {
  entry: TextEntry;
  isSelected: boolean;
  isPlaying: boolean;
  onSelect: (entry: TextEntry) => void;
  onPlay: (id: string) => void;
  onContextMenu: (entry: TextEntry, x: number, y: number) => void;
  onOpenParams: (entry: TextEntry) => void;
  /** Starts a fresh synthesis for an entry with a stored failure; owned by
   * the list so the busy state survives item re-renders. */
  onRetry: (id: string) => void;
  retryBusy: boolean;
  /** True while this entry's `cancel_synthesis` call is in flight. */
  cancelBusy: boolean;
  /** Inline cancel for `pending`/`processing` cards; owned by the list so the
   * busy state survives item re-renders. */
  onCancelSynthesis: (id: string) => void;
  /** Toggles the entry's important flag; owned by the list so the failure
   * notification and the command live in one place. */
  onToggleImportant: (entry: TextEntry) => void;
}

function QueueItem({
  entry,
  isSelected,
  isPlaying,
  retryBusy,
  cancelBusy,
  onCancelSynthesis,
  onToggleImportant,
  onSelect,
  onPlay,
  onContextMenu,
  onOpenParams,
  onRetry,
  isImportantCopy = false,
}: QueueItemProps & { isImportantCopy?: boolean }) {
  const tt = useT();
  // The title is the entry identity in the queue (#353): the stored title or
  // the shared derived fallback, one line with an ellipsis, full text in the
  // native tooltip. The old 60-character preview of `original_text` is gone.
  const titleLabel = entryDisplayTitle(entry);
  // Only these statuses carry a badge on the card: active entries have the
  // stage line and failures have the red failure block with its reason.
  const showStatusBadge =
    entry.status === 'ready' ||
    entry.status === 'playing' ||
    entry.status === 'cancelled';
  const canPlay = entry.status === 'ready' || entry.status === 'playing';
  const tone = failureTone(entry);
  const itemClass = [
    classes.item,
    isSelected ? classes.itemSelected : '',
    isPlaying ? classes.itemPlaying : '',
    tone === 'error' ? classes.itemError : '',
  ]
    .filter(Boolean)
    .join(' ');

  return (
    <div
      className={itemClass}
      data-entry-id={entry.id}
      data-entry-copy={isImportantCopy ? 'important' : undefined}
      onClick={() => onSelect(entry)}
      onDoubleClick={() => onOpenParams(entry)}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
        onContextMenu(entry, e.clientX, e.clientY);
      }}
      role="button"
      tabIndex={0}
      onKeyDown={(e) => {
        // A nested control (retry, expand) owns its Enter/Space: without this
        // guard the card would preventDefault the key, swallow the button's
        // activation and select the row instead.
        if (e.target !== e.currentTarget) return;
        if (e.key === 'Enter' || e.key === ' ') {
          e.preventDefault();
          onSelect(entry);
          if (e.key === 'Enter' && canPlay) {
            onPlay(entry.id);
          }
        }
      }}
    >
      <Group justify="space-between" gap="xs" wrap="nowrap">
        <Stack gap={2} style={{ minWidth: 0, flex: 1 }}>
          <Text className={classes.title} title={titleLabel}>
            {titleLabel}
          </Text>
          <SynthesisProgressLine
            entry={entry}
            entryLabel={titleLabel}
            cancelBusy={cancelBusy}
            onCancelSynthesis={onCancelSynthesis}
          />
          {tone !== null && (
            <FailureNote
              tone={tone}
              errorMessage={entry.error_message ?? ''}
              message={
                tone === 'error'
                  ? entry.error_message === null
                    ? tt('queue.error.unspecified')
                    : tt('queue.error.synthesis_failed', [entry.error_message])
                  : tt('queue.error.regeneration_failed', [
                      entry.error_message ?? '',
                    ])
              }
              hint={
                tone === 'warning'
                  ? tt('queue.error.regeneration_failed_hint')
                  : undefined
              }
              retryBusy={retryBusy}
              onRetry={() => onRetry(entry.id)}
            />
          )}
          <Group gap="xs" align="center" className={classes.metaRow}>
            {showStatusBadge && (
              <Badge
                size="xs"
                color={statusBadgeColor(entry.status)}
                classNames={{ label: classes.statusBadgeLabel }}
                data-status-badge={entry.status}
              >
                {tt(STATUS_KEY[entry.status])}
              </Badge>
            )}
            {entry.duration_sec != null && (
              <Text className={classes.meta}>
                {formatDuration(entry.duration_sec)}
              </Text>
            )}
            <ActionIcon
              size="xs"
              variant="transparent"
              color={entry.important ? 'yellow' : 'gray'}
              className={classes.star}
              data-entry-important={entry.important ? 'true' : 'false'}
              title={tt(
                entry.important ? 'queue.unmark_important' : 'queue.mark_important',
              )}
              aria-label={tt(
                entry.important ? 'queue.unmark_important' : 'queue.mark_important',
              )}
              aria-pressed={entry.important}
              onClick={(e) => {
                e.stopPropagation();
                onToggleImportant(entry);
              }}
            >
              {entry.important ? (
                <IconStar size={12} filled />
              ) : (
                <>
                  <IconStar size={12} className={classes.starOutline} />
                  <IconStar size={12} filled className={classes.starFilled} />
                </>
              )}
            </ActionIcon>
          </Group>
        </Stack>

        <Group gap="xs" className={classes.actions} wrap="nowrap">
          <ActionIcon
            size="sm"
            variant="subtle"
            color="green"
            disabled={!canPlay}
            title={tt('queue.play')}
            onClick={(e) => {
              e.stopPropagation();
              onPlay(entry.id);
            }}
            aria-label={tt('queue.play')}
          >
            <IconPlay />
          </ActionIcon>
        </Group>
      </Group>
    </div>
  );
}

interface QueueListProps {
  /** Called by «Перегенерировать аудио»: hands the entry to AppShell, which
   * opens the regeneration preview instead of synthesizing right away
   * (preview-dialog spec, "Regeneration preview"). */
  onRegenerate: (entry: TextEntry) => void;
  /** Duplicate important entries into a block at the top of the queue
   * (setting `important_entries_on_top`). On by default. */
  importantOnTop?: boolean;
}

export function QueueList({
  onRegenerate,
  importantOnTop = true,
}: QueueListProps) {
  const tt = useT();
  const [entries, setEntries] = useState<TextEntry[]>([]);
  const [playingId, setPlayingId] = useState<EntryId | null>(null);
  const [playingVisible, setPlayingVisible] = useState(true);
  const viewportRef = useRef<HTMLDivElement>(null);
  const containerRef = useRef<HTMLDivElement>(null);
  const { selectedId, setSelectedEntry } = useSelectedEntry();
  const { query } = useSearchQuery();
  const filteredEntries = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return entries;
    // Case-insensitive substring over the entry identity (#353): the title
    // shown on the card, the note and the source text. The card shows
    // `entryDisplayTitle`, so a legacy entry (`title = null`) is searchable by
    // the derived title it visibly carries — the derived text is not always a
    // substring of `original_text` (Markdown markers and collapsed whitespace
    // are stripped).
    return entries.filter((e) =>
      [entryDisplayTitle(e), e.title, e.note, e.original_text].some((value) =>
        value?.toLowerCase().includes(q),
      ),
    );
  }, [entries, query]);
  const importantEntries = useMemo(
    () => filteredEntries.filter((e) => e.important),
    [filteredEntries],
  );
  // Single Menu instance shared by all queue items — cheaper than one per item
  // and avoids stacking many hidden Menu portals that can interfere with other
  // popovers (e.g. the theme dropdown in the header).
  const [menu, setMenu] = useState<{ id: string; x: number; y: number } | null>(
    null,
  );
  // Entry whose generation snapshot the params dialog shows (id, so the
  // dialog sees live entry updates while open).
  const [paramsEntryId, setParamsEntryId] = useState<EntryId | null>(null);
  const paramsEntry = paramsEntryId
    ? (entries.find((e) => e.id === paramsEntryId) ?? null)
    : null;
  // Resolve the live entry at render time: the status may change while the
  // menu is open (e.g. synthesis finishes), and actions must see the current
  // state, not the snapshot taken at right-click time.
  const menuEntry = menu
    ? (entries.find((e) => e.id === menu.id) ?? null)
    : null;

  const loadEntries = useCallback(async () => {
    const result = await commands.getEntries();
    // Sort by created_at desc (newest first). Backend guarantees this order
    // per the IPC contract, but local sort guards against inconsistent updates.
    result.sort((a, b) => b.created_at.localeCompare(a.created_at));
    setEntries(result);
  }, []);

  // Entries whose retry command is in flight. The busy state ends when the
  // entry's own `entry_updated` reports the failure cleared (regenerate_entry
  // emits `pending` + `error_message: null` before the fresh synthesis
  // starts), not when the invoke resolves — the row stays busy through the
  // actual state change.
  const [retryingIds, setRetryingIds] = useState<ReadonlySet<EntryId>>(
    () => new Set(),
  );

  // Entries whose cancel command is in flight. The inline button and the
  // context-menu item share one handler, so the set keeps the button disabled
  // until the invoke settles and a double click cannot cancel twice.
  const [cancellingIds, setCancellingIds] = useState<ReadonlySet<EntryId>>(
    () => new Set(),
  );
  // Synchronous mirror of `cancellingIds`: disablement only lands on the next
  // render, so a second activation that arrives before it (the inline action
  // and the menu item share this handler) would still fire a cancel at an
  // entry the first call already cancelled — a false `entry.cannot_cancel`
  // toast.
  const cancellingIdsRef = useRef<Set<EntryId>>(new Set());
  const handleRetry = useCallback(
    (id: string) => {
      setRetryingIds((prev) => new Set(prev).add(id));
      void commands.regenerateEntry(id, false).catch((err) => {
        setRetryingIds((prev) => withoutId(prev, id));
        notifications.show({
          title: tt('errors.title'),
          message: tt('queue.notify.regenerate_failed', [formatError(err)]),
          color: 'red',
        });
      });
    },
    [tt],
  );

  useEffect(() => {
    void loadEntries();
  }, [loadEntries]);

  useTauriEvents([
    () =>
      events.entryUpdated((payload) => {
        setEntries((prev) => {
          const idx = prev.findIndex((e) => e.id === payload.entry.id);
          let next: TextEntry[];
          if (idx === -1) {
            // New entry — prepend and re-sort to maintain desc order.
            next = [payload.entry, ...prev];
            next.sort((a, b) => b.created_at.localeCompare(a.created_at));
          } else {
            next = [...prev];
            next[idx] = payload.entry;
          }
          return next;
        });

        // A retry stops being busy once the entry leaves the retryable
        // failure state; regenerate_entry clears `error_message` first.
        if (payload.entry.error_message === null) {
          setRetryingIds((prev) => withoutId(prev, payload.entry.id));
        }

        // Keep the selected entry in sync so TextViewer reflects latest status
        // without a separate get_entry invoke.
        useSelectedEntry.setState((state) => {
          if (state.selectedId === payload.entry.id) {
            return { selectedEntry: payload.entry };
          }
          return {};
        });

        // Any status update invalidates the run's progress: a fresh
        // `processing` starts a new run, and any other status ends the old one.
        // Dropping it here keeps a stale minute count from surviving.
        useSynthesisProgress.getState().clearProgress(payload.entry.id);
      }),
    () =>
      events.entryRemoved((payload) => {
        setEntries((prev) => prev.filter((e) => e.id !== payload.id));
        useSelectedEntry.setState((state) =>
          state.selectedId === payload.id
            ? { selectedId: null, selectedEntry: null }
            : {},
        );
        useSynthesisProgress.getState().clearProgress(payload.id);
      }),
    () =>
      events.synthesisProgress((payload) => {
        useSynthesisProgress.getState().setProgress(payload);
      }),
    // Highlight the currently-playing entry.  Paused playback keeps the
    // highlight (user may resume); only stop/finish clears it.
    () => events.playbackStarted((p) => setPlayingId(p.entry_id)),
    () => events.playbackStopped(() => setPlayingId(null)),
    () => events.playbackFinished(() => setPlayingId(null)),
  ]);

  // Track whether the playing entry is currently visible in the viewport so we
  // only surface the "jump to current" button when the user has scrolled away.
  useEffect(() => {
    if (!playingId || !viewportRef.current) {
      setPlayingVisible(true);
      return;
    }
    const target = viewportRef.current.querySelector<HTMLElement>(
      `[data-entry-id="${CSS.escape(playingId)}"]:not([data-entry-copy="important"])`,
    );
    if (!target) {
      setPlayingVisible(true);
      return;
    }
    const observer = new IntersectionObserver(
      ([entry]) => setPlayingVisible(entry.intersectionRatio >= 1),
      { root: viewportRef.current, threshold: [0, 1] },
    );
    observer.observe(target);
    return () => observer.disconnect();
  }, [playingId, filteredEntries]);

  const filteredEntriesRef = useRef(filteredEntries);
  const selectedIdRef = useRef(selectedId);
  const handlePlayRef = useRef<(id: string) => Promise<void>>(() => Promise.resolve());
  const handleDeleteRef = useRef<(id: string) => void>(() => {});

  useEffect(() => {
    filteredEntriesRef.current = filteredEntries;
  }, [filteredEntries]);
  useEffect(() => {
    selectedIdRef.current = selectedId;
  }, [selectedId]);

  useEffect(() => {
    function handleKeyDown(e: KeyboardEvent) {
      const active = document.activeElement as HTMLElement | null;
      const container = containerRef.current;
      const searchInput = document.querySelector<HTMLInputElement>('[data-search-input]');
      const inContainer = !!container && !!active && container.contains(active);
      const inSearch = !!searchInput && active === searchInput;
      if (
        e.key !== 'ArrowUp' &&
        e.key !== 'ArrowDown' &&
        !(e.key === 'Enter' && inSearch)
      ) {
        // The Delete hotkey (queue-delete-hotkey): opens the same confirm
        // dialog as the context menu's «Удалить» for the selected entry.
        // Its own gates — the arrow branch needs focus inside the queue or
        // the search field, while Delete only asks for a selection and no
        // editable context. `Delete` also deletes the character after the
        // caret inside inputs/contentEditable, so those keep the default.
        if (e.key === 'Delete') {
          if (e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return;
          if (e.isComposing) return;
          if (
            active &&
            (active.tagName === 'INPUT' ||
              active.tagName === 'TEXTAREA' ||
              active.isContentEditable)
          ) {
            return;
          }
          // A context menu or any open dialog owns the keys right now.
          // Mantine marks role="menu" on Menu.Dropdown and role="dialog" on
          // Modal content — and also on a Popover dropdown (withRoles), which
          // is why an open popover would also suppress the hotkey. Every
          // popover in the app lives inside a modal that this gate already
          // covers, so the broadened selector is deliberate.
          if (document.querySelector('[role="dialog"], [role="menu"]')) return;
          const id = selectedIdRef.current;
          if (id === null) return;
          e.preventDefault();
          handleDeleteRef.current(id);
        }
        return;
      }
      if (e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return;
      if (e.isComposing) return;
      if (!inContainer && !inSearch) return;
      const list = filteredEntriesRef.current;
      if (list.length === 0) return;
      if (e.key === 'Enter' && inSearch) {
        const selected = list.find((entry) => entry.id === selectedIdRef.current);
        if (
          selected !== undefined &&
          (selected.status === 'ready' || selected.status === 'playing')
        ) {
          e.preventDefault();
          void handlePlayRef.current(selected.id);
        }
        return;
      }
      const idx = list.findIndex((entry) => entry.id === selectedIdRef.current);
      if (e.key === 'ArrowUp' && idx === 0) {
        e.preventDefault();
        searchInput?.focus();
        return;
      }
      const nextIdx =
        e.key === 'ArrowDown'
          ? idx < 0
            ? 0
            : Math.min(list.length - 1, idx + 1)
          : idx < 0
            ? list.length - 1
            : Math.max(0, idx - 1);
      if (nextIdx === idx && idx >= 0) return;
      const next = list[nextIdx];
      if (!next) return;
      e.preventDefault();
      setSelectedEntry(next);
      const card = container?.querySelector<HTMLElement>(
        `[data-entry-id="${CSS.escape(next.id)}"]:not([data-entry-copy="important"])`,
      );
      if (card) card.focus();
      card?.scrollIntoView({ block: 'nearest' });
    }
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [setSelectedEntry]);

  const handleJumpToPlaying = useCallback(() => {
    if (!playingId || !viewportRef.current) return;
    if (selectedId !== playingId) {
      const playingEntry = entries.find((e) => e.id === playingId);
      if (playingEntry) setSelectedEntry(playingEntry);
    }
    const target = viewportRef.current.querySelector<HTMLElement>(
      `[data-entry-id="${CSS.escape(playingId)}"]:not([data-entry-copy="important"])`,
    );
    target?.scrollIntoView({ behavior: 'smooth', block: 'center' });
  }, [playingId, selectedId, entries, setSelectedEntry]);

  const handlePlay = useCallback(async (id: string) => {
    try {
      await commands.playEntry(id);
    } catch (err) {
      notifications.show({
        title: tt('errors.title'),
        message: tt('queue.notify.play_failed', [formatError(err)]),
        color: 'red',
      });
    }
  }, [tt]);

  useEffect(() => {
    handlePlayRef.current = handlePlay;
  }, [handlePlay]);

  const handleCancelSynthesis = useCallback(async (id: string) => {
    if (cancellingIdsRef.current.has(id)) return;
    cancellingIdsRef.current.add(id);
    setCancellingIds((prev) => new Set(prev).add(id));
    try {
      await commands.cancelSynthesis(id);
      notifications.show({
        title: tt('queue.notify.cancelled.title'),
        message: tt('queue.notify.cancelled.message'),
        color: 'green',
      });
    } catch (e) {
      notifications.show({
        title: tt('errors.title'),
        message: tt('queue.notify.cancel_failed', [formatError(e)]),
        color: 'red',
      });
    } finally {
      // A rejection re-enables the button; on success the `cancelled` entry
      // update removes the whole progress line.
      cancellingIdsRef.current.delete(id);
      setCancellingIds((prev) => withoutId(prev, id));
    }
  }, [tt]);

  // "Save audio as…": pick a target with the native save dialog, then copy
  // the cached audio there. A cancelled dialog is a silent no-op; any
  // rejection (dialog or copy) surfaces the localized red error.
  const handleExportAudio = useCallback(
    async (id: string) => {
      try {
        const path = await commands.pickExportAudioPath(id);
        if (path === null) return;
        await commands.exportAudio(id, path);
        notifications.show({
          message: tt('notify.export.ok', [path]),
          color: 'green',
        });
      } catch (e) {
        notifications.show({
          title: tt('errors.title'),
          message: formatError(e),
          color: 'red',
        });
      }
    },
    [tt],
  );

  // Play and "Save audio as…" share one gate: audio exists only on
  // ready/playing entries.
  const menuCanPlay =
    menuEntry !== null &&
    (menuEntry.status === 'ready' || menuEntry.status === 'playing');
  // A cancel that is already in flight must not be reachable from the menu:
  // the second call would hit an already cancelled entry and surface a false
  // `entry.cannot_cancel` toast.
  const menuCanCancel =
    menuEntry !== null &&
    (menuEntry.status === 'processing' || menuEntry.status === 'pending') &&
    !cancellingIds.has(menuEntry.id);
  // The params dialog needs audio context: a snapshot, or at least a
  // generation timestamp (legacy entry synthesized by an older build).
  const menuHasGeneration =
    menuEntry !== null &&
    (menuEntry.generation !== null || menuEntry.audio_generated_at !== null);
  // Double-click opens the same dialog under the same gate as the menu item;
  // a dblclick always fires, so the gate lives here, not on the DOM.
  const handleOpenParams = useCallback((entry: TextEntry) => {
    if (entry.generation !== null || entry.audio_generated_at !== null) {
      setParamsEntryId(entry.id);
    }
  }, []);

  const handleDelete = useCallback(
    (id: string) => {
      modals.openConfirmModal({
        title: tt('queue.delete.title'),
        children: (
          <Text size="sm">
            {tt('queue.delete.body')}
          </Text>
        ),
        labels: { confirm: tt('common.delete'), cancel: tt('common.cancel') },
        // Focus lands on the confirm button, so Enter confirms the deletion
        // and Escape cancels without a custom key handler.
        confirmProps: { color: 'red', 'data-autofocus': true },
        onConfirm: async () => {
          await commands.deleteEntry(id);
          setEntries((prev) => prev.filter((e) => e.id !== id));
          if (selectedId === id) {
            setSelectedEntry(null);
          }
        },
      });
    },
    [selectedId, setSelectedEntry, tt],
  );

  useEffect(() => {
    handleDeleteRef.current = handleDelete;
  }, [handleDelete]);

  const handleToggleImportant = useCallback(
    async (entry: TextEntry) => {
      const next = !entry.important;
      try {
        await commands.setEntryImportant(entry.id, next);
      } catch (e) {
        notifications.show({
          title: tt('errors.title'),
          message: tt('queue.notify.important_failed', [formatError(e)]),
          color: 'red',
        });
      }
    },
    [tt],
  );

  const renderItem = (entry: TextEntry, isImportantCopy = false) => (
    <QueueItem
      key={(isImportantCopy ? 'important-' : '') + entry.id}
      isImportantCopy={isImportantCopy}
      entry={entry}
      isSelected={selectedId === entry.id}
      isPlaying={playingId === entry.id}
      onSelect={setSelectedEntry}
      onPlay={handlePlay}
      onContextMenu={(e, x, y) => setMenu({ id: e.id, x, y })}
      onOpenParams={handleOpenParams}
      onRetry={handleRetry}
      retryBusy={retryingIds.has(entry.id)}
      cancelBusy={cancellingIds.has(entry.id)}
      onCancelSynthesis={handleCancelSynthesis}
      onToggleImportant={handleToggleImportant}
    />
  );

  return (
    <div className={classes.container} ref={containerRef}>
      {entries.length === 0 ? (
        <Text c="dimmed" size="sm" ta="center" mt="md">
          {tt('queue.empty')}
        </Text>
      ) : filteredEntries.length === 0 ? (
        <Text c="dimmed" size="sm" ta="center" mt="md">
          {tt('queue.no_results')}
        </Text>
      ) : (
        <ScrollArea className={classes.scrollArea} viewportRef={viewportRef}>
          <Stack gap={4}>
            {importantOnTop && importantEntries.length > 0 ? (
              <>
                <div data-important-block>
                  <Text className={classes.importantLabel} data-important-label>
                    {tt('queue.important.block_title')}
                  </Text>
                  <Stack gap={4}>
                    {importantEntries.map((entry) => renderItem(entry, true))}
                  </Stack>
                </div>
                <div
                  className={classes.importantDivider}
                  data-important-divider
                />
                {filteredEntries.map((entry) => renderItem(entry))}
              </>
            ) : (
              filteredEntries.map((entry) => renderItem(entry))
            )}
          </Stack>
        </ScrollArea>
      )}

      {playingId !== null && !playingVisible && (
        <Button
          className={classes.jumpToPlaying}
          size="compact-xs"
          radius="xl"
          variant="filled"
          color="teal"
          leftSection={<IconLocate />}
          onClick={handleJumpToPlaying}
          title={tt('queue.jump_to_playing')}
          aria-label={tt('queue.jump_to_playing')}
        >
          {tt('queue.jump_to_playing')}
        </Button>
      )}

      <Menu
        opened={menu !== null}
        onChange={(open) => { if (!open) setMenu(null); }}
        position="bottom-start"
        withinPortal
        closeOnItemClick
        // Default 'mousedown' closes the menu the instant it opens, because
        // the right-click mousedown that opened us bubbles to the window
        // after we've set `opened=true`.  `click` fires on mouseup, not
        // mousedown, so a right-click no longer self-closes.
        clickOutsideEvents={['click']}
      >
        <Menu.Target>
          <div
            style={{
              position: 'fixed',
              left: menu?.x ?? -9999,
              top: menu?.y ?? -9999,
              width: 0,
              height: 0,
              pointerEvents: 'none',
            }}
          />
        </Menu.Target>
        <Menu.Dropdown>
          {/* Play and "Save audio as…" share one gate (audio-export spec:
              "the same gate as Play"). */}
          <Menu.Item
            disabled={!menuCanPlay}
            onClick={() => menuEntry && handlePlay(menuEntry.id)}
          >
            {tt('queue.play')}
          </Menu.Item>
          <Menu.Item
            disabled={menuEntry === null}
            onClick={() => menuEntry && void handleToggleImportant(menuEntry)}
          >
            {tt(
              menuEntry?.important
                ? 'queue.unmark_important'
                : 'queue.mark_important',
            )}
          </Menu.Item>
          <Menu.Item
            disabled={!menuCanPlay}
            onClick={() => menuEntry && void handleExportAudio(menuEntry.id)}
          >
            {tt('queue.menu.export_audio')}
          </Menu.Item>
          <Menu.Item
            disabled={menuEntry === null || menuEntry.status === 'processing'}
            onClick={() => menuEntry && onRegenerate(menuEntry)}
          >
            {tt('queue.menu.regenerate')}
          </Menu.Item>
          <Menu.Item
            disabled={!menuHasGeneration}
            onClick={() => menuEntry && setParamsEntryId(menuEntry.id)}
          >
            {tt('queue.menu.generation_params')}
          </Menu.Item>
          <Menu.Item
            disabled={!menuCanCancel}
            onClick={() => menuEntry && handleCancelSynthesis(menuEntry.id)}
          >
            {tt('queue.menu.cancel_synthesis')}
          </Menu.Item>
          <Menu.Divider />
          <Menu.Item
            color="red"
            onClick={() => menuEntry && handleDelete(menuEntry.id)}
          >
            {tt('common.delete')}
          </Menu.Item>
        </Menu.Dropdown>
      </Menu>

      <GenerationParamsDialog
        entry={paramsEntry}
        opened={paramsEntryId !== null && paramsEntry !== null}
        onClose={() => setParamsEntryId(null)}
      />
    </div>
  );
}
