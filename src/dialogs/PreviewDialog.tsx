import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  ActionIcon,
  Anchor,
  Button,
  Checkbox,
  Group,
  Loader,
  Popover,
  Portal,
  Select,
  Stack,
  Switch,
  Text,
  Textarea,
  Tooltip,
} from '@mantine/core';
import { notifications } from '@mantine/notifications';
import { openUrl, revealItemInDir } from '@tauri-apps/plugin-opener';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { Rnd } from 'react-rnd';
import classes from './PreviewDialog.module.css';
import { commands } from '../lib/tauri';
import type { EngineKind, EntryFormat, UnreadableCharacter } from '../lib/tauri';
import {
  fileIssueUrl,
  formatBugPrompt,
  formatCodepoint,
  inlineIssueUrl,
} from '../lib/previewReport';
import { formatError } from '../lib/errors';
import { useT } from '../lib/i18n';
import { isSingleSourceToken } from '../lib/userDictionary';
import { useLocaleStore } from '../stores/locale';
import { previewTextFor } from '../lib/html';
import { detectFormat } from '../lib/detectFormat';

export interface PreviewDialogProps {
  /** Raw clipboard text to preview and optionally edit before synthesis. */
  text: string;
  opened: boolean;
  /**
   * 'add' (default): the Add/import flow — editing, the source-format
   * selector, and the opt-out checkbox are available. 'regenerate': opened
   * from «Перегенерировать аудио» — the entry text is immutable and
   * regeneration normalizes it directly, so the preview runs the plain path
   * (no detection, no HTML extraction) and the inapplicable controls are
   * hidden (preview-dialog spec, "Regeneration preview").
   */
  mode?: 'add' | 'regenerate';
  /**
   * The engine the normalizer will probe. Part of the preview request, so a
   * switch behind the non-modal dialog must re-run it (preview-dialog spec,
   * "Unreadable character").
   */
  engine?: EngineKind;
  /**
   * Format preselected in the selector instead of the auto mode. Imports set
   * it (the routed format — text-import spec); clipboard openings omit it so
   * the dialog starts in the auto-detect mode. Ignored in regenerate mode.
   */
  initialFormat?: EntryFormat;
  /**
   * Called when the user confirms synthesis.
   * `finalText` is either the original or the user-edited version.
   * `skipShortTexts` is true when the user checked the "skip for short texts" box.
   * `playWhenReady` reflects the dialog's "Read Now" toggle state.
   * `sourceFormat` is the effective source-format selection: the explicitly
   * chosen value, or the detected one while the selector is in auto mode.
   */
  onSynthesize: (
    finalText: string,
    skipShortTexts: boolean,
    playWhenReady: boolean,
    sourceFormat: EntryFormat,
  ) => void;
  /** Called when the user cancels the dialog. */
  onCancel: () => void;
  /** Quick-add to the user dictionary: called with the current single-token
   *  selection from either pane (user-dictionary spec, "Quick-add"). */
  onAddToDictionary?: (word: string) => void;
  /** Bumped by the owner whenever the user dictionary may have changed;
   *  re-runs normalization so the right pane reflects new entries without
   *  touching the text. */
  dictionaryRevision?: number;
  /** Temporarily hide the window without unmounting its state (the user
   *  dictionary editor opens at a top-level z-index; the webview composites
   *  the preview's scrollable through it). Unlike `opened`, flipping this
   *  does not reset text, geometry, or mode. */
  suppressed?: boolean;
}

const INITIAL_W = 900;
const INITIAL_H = 620;
const MIN_W = 560;
const MIN_H = 380;
const DEBOUNCE_MS = 300;

/** The footer controls the keyboard walk and activation operate on: buttons,
 *  checkboxes and the switch, all inside a `[data-preview-footer]` container.
 *  The source-format Select lives in the footer but is deliberately absent —
 *  Enter/Space belong to it natively. */
const FOOTER_CONTROL_SELECTOR =
  '[data-preview-footer] button, [data-preview-footer] input[type="checkbox"], [data-preview-footer] [role="switch"]';

/** One notification id, so a repeated attempt updates the hint in place. */
const REPORT_ATTACH_NOTIFICATION_ID = 'preview-report-attach';

/** Deep link targets for the help affordance — the README normalization
 *  section in the language matching the UI (see the README language policy:
 *  README.md is Russian, README.en.md is its English mirror). */
const README_HELP_URLS = {
  ru: 'https://github.com/xilec/RuVox#нормализация',
  en: 'https://github.com/xilec/RuVox#normalization',
} as const;

function centeredPosition(w: number, h: number) {
  if (typeof window === 'undefined') return { x: 40, y: 40 };
  return {
    x: Math.max(20, Math.floor((window.innerWidth - w) / 2)),
    y: Math.max(20, Math.floor((window.innerHeight - h) / 2)),
  };
}

function IconClose() {
  return (
    <svg width={16} height={16} viewBox="0 0 24 24" fill="currentColor" aria-hidden>
      <path d="M6.4 5 5 6.4 10.6 12 5 17.6 6.4 19 12 13.4 17.6 19 19 17.6 13.4 12 19 6.4 17.6 5 12 10.6z" />
    </svg>
  );
}

function IconHelp() {
  return (
    <svg width={16} height={16} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} aria-hidden>
      <circle cx="12" cy="12" r="9" />
      <path d="M9.3 9.5a2.7 2.7 0 1 1 3.9 2.4c-.8.4-1.2 1-1.2 1.9v.4" strokeLinecap="round" />
      <circle cx="12" cy="17.2" r="0.6" fill="currentColor" stroke="none" />
    </svg>
  );
}

/**
 * Preview dialog (FF 1.1).
 *
 * Non-modal floating window (react-rnd) rendered via a Mantine Portal so it
 * sits above the app but doesn't block the UI underneath.  The user can:
 *   - drag the window by its header,
 *   - resize from any edge / corner,
 *   - edit the original text (right pane live-renormalizes with a short debounce),
 *   - toggle synchronised scrolling between the two panes.
 * ESC closes (behaves like Cancel).
 *
 * Two modes (preview-dialog spec): 'add' gates the Add/import flows and
 * offers editing plus the source-format selector; 'regenerate' gates
 * «Перегенерировать аудио» — the stored entry text is shown as-is and the
 * inapplicable controls are hidden, so cancelling never touches the
 * existing audio.
 */
export function PreviewDialog({
  text,
  opened,
  mode = 'add',
  engine,
  initialFormat,
  onSynthesize,
  onCancel,
  onAddToDictionary,
  dictionaryRevision,
  suppressed = false,
}: PreviewDialogProps) {
  const tt = useT();
  // Guards the two report buttons: a double click must not write a second
  // dump or fire two toasts.
  const [reportBusy, setReportBusy] = useState(false);
  const isRegen = mode === 'regenerate';
  const [editedText, setEditedText] = useState<string>(text);
  // 'auto' is the selector state, not an entry format: the effective format
  // is detected from the content and re-detected while editing (preview-dialog
  // spec, "Source format selection").
  const [sourceFormat, setSourceFormat] = useState<EntryFormat | 'auto'>(
    initialFormat ?? 'auto',
  );
  const [skipShortTexts, setSkipShortTexts] = useState(false);
  const [playWhenReady, setPlayWhenReady] = useState(true);
  const [normalized, setNormalized] = useState<string>('');
  // Set when the active engine cannot read the normalized text: the right
  // pane shows the error card instead.
  const [unreadable, setUnreadable] = useState<UnreadableCharacter | null>(null);
  const [loading, setLoading] = useState(false);
  const [editMode, setEditMode] = useState(false);
  const [syncScroll, setSyncScroll] = useState(false);
  const [helpOpened, setHelpOpened] = useState(false);
  // Text selected in either pane; gates the quick-add dictionary action
  // (one Latin or Russian word — user-dictionary spec).
  const [selection, setSelection] = useState('');
  const locale = useLocaleStore((s) => s.locale);
  const [position, setPosition] = useState<{ x: number; y: number }>(() =>
    centeredPosition(INITIAL_W, INITIAL_H),
  );
  const [size, setSize] = useState<{ width: number; height: number }>({
    width: INITIAL_W,
    height: INITIAL_H,
  });


  // The primary action receives focus when the dialog opens, so Enter and the
  // arrow/Tab walk start from it (preview-dialog spec, "Floating non-modal
  // window").
  const confirmButtonRef = useRef<HTMLButtonElement>(null);

  // The «Редактировать» button: the fallback focus target while the confirm
  // button is blocked (unreadable card), so the user can fix the text.
  const editButtonRef = useRef<HTMLButtonElement>(null);
  const leftPaneRef = useRef<HTMLPreElement>(null);
  const rightPaneRef = useRef<HTMLPreElement>(null);
  // The last extracted source string — the text `previewNormalize` saw and
  // the one every position in the report refers to.
  const sourceRef = useRef('');
  // Ping-pong protection by value, not by timing: a scroll event echoed from
  // the pane we just wrote arrives on a different frame in WKWebView than in
  // Chromium, so an rAF-cleared flag can miss it and drift both panes back.
  const syncedTopRef = useRef<{ left: number | null; right: number | null }>({
    left: null,
    right: null,
  });
  // Tracks whether the first `previewNormalize` request of the current dialog
  // open has been fired already. The initial request must not wait out the
  // edit debounce (startup latency for every open); once it has fired,
  // later changes — text edits, format/engine switches, dictionary
  // revisions — keep the debounce so typing stays cheap.
  const initialPreviewStartedRef = useRef(false);

  // Bumped when the first normalization for this open settles: the focus
  // claim below keys on it, so later settles (an edit, a dictionary change)
  // never re-claim. Declared before the open-reset effect, which clears it.
  const [focusClaim, setFocusClaim] = useState(0);

  // Reset per-dialog-open state (including floating-window geometry: centre
  // each time the dialog is opened so it never appears off-screen after a
  // window resize between invocations).
  useEffect(() => {
    if (!opened) return;
    setEditMode(false);
    setSkipShortTexts(false);
    setPlayWhenReady(true);
    setSourceFormat(initialFormat ?? 'auto');
    setHelpOpened(false);
    syncedTopRef.current = { left: null, right: null };
    // A fresh open may fire its first normalization request immediately
    // (initial-preview-latency fix); remember that for this open only.
    initialPreviewStartedRef.current = false;
    setSize({ width: INITIAL_W, height: INITIAL_H });
    setPosition(centeredPosition(INITIAL_W, INITIAL_H));
    // Reset the preview state too: a stale `normalized`/`unreadable` from the
    // previous open would let the focus effect claim before this open's first
    // normalization settles (and render the old error card).
    setNormalized('');
    setUnreadable(null);
    setLoading(false);
    setFocusClaim(0);
  }, [opened, text, initialFormat]);

  // The text synthesis will actually use: the edited version, falling back
  // to the original when the edit is empty (preview-dialog spec, "Synthesis
  // confirmation"). Detection runs on that same text so the auto label and
  // the ingest decision always match what will be sent. Regeneration never
  // detects: the entry text is stored synthesis-ready, so the preview (and
  // the later regeneration) normalize it as-is.
  const synthesisText = (editMode ? editedText.trim() : text) || text;
  // Memoized: react-rnd emits position/size updates on every drag/resize
  // frame, and detection runs several regex passes over the full text.
  const effectiveFormat: EntryFormat = useMemo(() => {
    if (isRegen) return 'plain';
    return sourceFormat === 'auto' ? detectFormat(synthesisText) : sourceFormat;
  }, [isRegen, sourceFormat, synthesisText]);
  const formatLabels: Record<EntryFormat, string> = {
    plain: tt('preview.source_format.plain'),
    markdown: tt('preview.source_format.markdown'),
    html: tt('preview.source_format.html'),
  };

  // Debounced (re-)normalization.  Runs whenever the text under consideration
  // changes — the initial clipboard text on open, or the edited text once
  // the user enters edit mode.  With the `html` source format the markup is
  // sanitized and extracted first, so the preview shows what will actually
  // be narrated (preview-dialog spec).
  useEffect(() => {
    if (!opened) return;
    // Source of the preview request. On a fresh open the dialog is not in
    // edit mode, so the authoritative text is the `text` prop; reading the
    // `editedText` mirror here instead would lag one commit behind a re-open
    // that changes `text` in the same batch as `opened` (the parent sets both
    // together), firing the first request with the previous clipboard text
    // and pushing the new one behind the debounce (reported bug). Match
    // `synthesisText`: edited buffer while editing, prop otherwise.
    const source = previewTextFor(editMode ? editedText : text, effectiveFormat);
    // The report needs the exact string the positions refer to, which is the
    // extracted text, not the raw clipboard/edited text.
    sourceRef.current = source;
    if (!source.trim()) {
      setNormalized('');
      setUnreadable(null);
      setLoading(false);
      return;
    }
    setLoading(true);
    // Guard against out-of-order responses: a slow preview_normalize for a
    // previous input/format must not overwrite a newer result.
    let stale = false;
    // The first request of an open fires immediately: waiting out the edit
    // debounce for the initial text would add its full duration of startup
    // latency to every dialog open. Later changes (edits, format/engine
    // switches, dictionary revisions) keep the debounce.
    const firstForOpen = !initialPreviewStartedRef.current;
    initialPreviewStartedRef.current = true;
    const run = () => {
      commands
        .previewNormalize(source)
        .then((result) => {
          if (!stale) {
            setNormalized(result.normalized);
            setUnreadable(result.unreadable ?? null);
          }
        })
        .catch((err) => {
          if (!stale) {
            setNormalized(tt('preview.normalize_error', [formatError(err)]));
            setUnreadable(null);
          }
        })
        .finally(() => {
          if (!stale) setLoading(false);
        });
    };
    if (firstForOpen) {
      run();
      return () => {
        stale = true;
      };
    }
    const timer = window.setTimeout(run, DEBOUNCE_MS);
    return () => {
      stale = true;
      window.clearTimeout(timer);
    };
    // dictionaryRevision re-runs normalization after user-dictionary changes
    // (quick-add + editor close) — the text itself is unchanged, but entries
    // now rewrite it differently. `engine` is in the deps for the same
    // reason: the probe follows the active engine, and the dialog is
    // non-modal, so the settings behind it can switch engines.
  }, [opened, editMode, editedText, text, effectiveFormat, tt, dictionaryRevision, engine]);

  // Focus the primary action once the dialog (re)opens and its first
  // normalization settles. While normalization is in flight or the
  // unreadable card blocks the confirm button, it cannot take focus (browsers
  // ignore focus() on disabled buttons), so the claim falls back to the
  // «Редактировать» button — the user can fix the text from there — and is
  // re-claimed once the confirm button becomes enabled. The claim happens once
  // per open and only while the dialog itself holds no focus, so a user typing
  // in the edit textarea or walking the controls is never yanked back
  // (preview-dialog spec, "Floating non-modal window").
  const confirmDisabled = loading || (unreadable !== null && !isRegen);
  useEffect(() => {
    if (!opened) return;
    if (!loading && normalized !== '') {
      setFocusClaim((n) => n + 1);
    }
  }, [opened, loading, normalized]);
  useEffect(() => {
    if (!opened || suppressed || focusClaim === 0) return;
    const timer = window.setTimeout(() => {
      const active = document.activeElement;
      // Never steal focus from a control the user already reached: the footer
      // walk, the edit textarea, or anything else inside the panel.
      if (
        active instanceof HTMLElement &&
        (active.closest('[data-preview-footer]') !== null ||
          active.closest('[data-preview-panel]') !== null)
      ) {
        return;
      }
      if (!confirmDisabled) {
        confirmButtonRef.current?.focus();
        return;
      }
      // Confirm blocked (unreadable card): focus «Редактировать» so the text
      // can be fixed; fall back to any enabled footer control when it is not
      // rendered (regeneration mode hides it).
      // Confirm blocked (unreadable card): focus «Редактировать» so the text
      // can be fixed; fall back to the first enabled footer control when it is
      // not rendered (regeneration mode hides it).
      const fallback =
        editButtonRef.current ??
        Array.from(
          document.querySelectorAll<HTMLElement>(FOOTER_CONTROL_SELECTOR),
        ).find((el) => !el.hasAttribute('disabled'));
      fallback?.focus();
    }, 0);
    return () => window.clearTimeout(timer);
    // `confirmDisabled` and the refs are read at claim time; re-running on
    // every render would steal focus back from the user mid-walk.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [opened, suppressed, focusClaim]);

  // ESC closes the floating window (mantine Modal used to handle this; non-modal
  // react-rnd has no built-in handler, so we bind one manually while opened).
  // With the help popover open, ESC closes it first and only a second ESC
  // cancels the dialog. Enter activates the focused footer control (the primary
  // action confirms synthesis; «Отмена»/«Редактировать» cancel/edit; a focused
  // checkbox or switch toggles), and Space toggles a focused checkbox/switch.
  // Arrow Left/Right walk the footer controls (buttons, checkboxes, the switch)
  // so the user can pick an action without the mouse; Tab/Shift+Tab keep the
  // native focus order.
  useEffect(() => {
    if (!opened || suppressed) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        if (helpOpened) {
          setHelpOpened(false);
          return;
        }
        onCancel();
        return;
      }
      const active = document.activeElement;
      // The walk/activation operate on footer controls only: a focused Select
      // (the source-format picker) or anything else keeps its native keys.
      const isFooterControl =
        active instanceof HTMLElement &&
        active.matches(FOOTER_CONTROL_SELECTOR);
      if (e.key === 'Enter' || e.key === ' ') {
        if (helpOpened) return;
        // The key activates the focused footer control — nothing else. With the
        // confirm button focused on open, Enter therefore confirms through the
        // button's own click; a focused «Отмена»/«Редактировать» activates
        // itself; a checkbox/switch toggles on Enter or Space.
        if (!isFooterControl) return;
        e.preventDefault();
        active.click();
        return;
      }
      if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
      if (helpOpened) return;
      if (!isFooterControl) return;
      const controls = Array.from(
        document.querySelectorAll<HTMLElement>(FOOTER_CONTROL_SELECTOR),
      ).filter((el) => !el.hasAttribute('disabled'));
      if (controls.length === 0) return;
      const index = controls.indexOf(active);
      if (index === -1) return;
      e.preventDefault();
      const delta = e.key === 'ArrowRight' ? 1 : -1;
      const next = controls[(index + delta + controls.length) % controls.length];
      next.focus();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [opened, suppressed, onCancel, helpOpened]);

  function handleSynthesize() {
    onSynthesize(synthesisText, skipShortTexts, playWhenReady, effectiveFormat);
  }

  /** Dump the preview source to `bug-reports/`, reporting a failure itself. */
  async function dumpSource(text: string): Promise<string | null> {
    try {
      return await commands.savePreviewSource(text);
    } catch (err) {
      notifications.show({
        title: tt('errors.title'),
        message: tt('preview.report.failed', [formatError(err)]),
        color: 'red',
      });
      return null;
    }
  }

  /** «Скопировать промпт ошибки»: dump the source, copy the prompt. */
  async function handleCopyReport() {
    if (!unreadable || reportBusy) return;
    setReportBusy(true);
    try {
      const path = await dumpSource(sourceRef.current);
      if (!path) return;
      const prompt = formatBugPrompt(unreadable, path);
      try {
        await writeText(prompt);
        notifications.show({
          title: tt('preview.report.title'),
          message: tt('preview.report.copied', [path]),
          color: 'green',
        });
      } catch (err) {
        // The dump exists even when the clipboard does not accept it, so say
        // where it is instead of claiming the report failed.
        notifications.show({
          title: tt('errors.title'),
          message: tt('preview.report.copy_failed', [path, formatError(err)]),
          color: 'red',
        });
      }
    } finally {
      setReportBusy(false);
    }
  }

  /** Reveal the dumped file in the platform file manager, file selected. */
  async function revealReportFile(path: string) {
    try {
      await revealItemInDir(path);
      notifications.hide(REPORT_ATTACH_NOTIFICATION_ID);
    } catch (err) {
      notifications.show({
        title: tt('errors.title'),
        message: tt('preview.report.reveal_failed', [formatError(err)]),
        color: 'red',
      });
    }
  }

  /**
   * Long-source branch of «Сообщить об ошибке»: the form URL cannot carry the
   * file, so keep the path and the reveal action on screen while the reporter
   * is in the browser.
   */
  function showAttachHint(path: string) {
    notifications.show({
      id: REPORT_ATTACH_NOTIFICATION_ID,
      title: tt('preview.report.title'),
      color: 'blue',
      autoClose: false,
      message: (
        <Stack gap="xs">
          <Text size="sm">{tt('preview.report.attach_hint', [path])}</Text>
          <Button
            size="xs"
            variant="light"
            onClick={() => void revealReportFile(path)}
          >
            {tt('preview.report.show_file')}
          </Button>
        </Stack>
      ),
    });
  }

  /**
   * «Сообщить об ошибке»: inline the source when the form URL fits, otherwise
   * save it and hand the reporter a drag-and-drop attachment.
   */
  async function handleReportIssue() {
    if (!unreadable || reportBusy) return;
    setReportBusy(true);
    // A previous attempt's hint points at a file saved for older text.
    notifications.hide(REPORT_ATTACH_NOTIFICATION_ID);
    try {
      const source = sourceRef.current;
      const inline = inlineIssueUrl(unreadable, source);
      if (inline) {
        try {
          await openUrl(inline);
          return;
        } catch {
          // The form URL did not open (no browser handler, or an OS-side URL
          // limit). Fall through to the saved file so the reporter still
          // gets the source and the attach hint.
        }
      }
      const path = await dumpSource(source);
      if (!path) return;
      // Show the hint before opening the form: when the opener fails, the
      // path and the reveal action are already on screen.
      showAttachHint(path);
      await openUrl(fileIssueUrl(unreadable, path));
    } catch (err) {
      notifications.show({
        title: tt('errors.title'),
        message: tt('preview.report.open_failed', [formatError(err)]),
        color: 'red',
      });
    } finally {
      setReportBusy(false);
    }
  }

  function handleEdit() {
    // Seed the edit buffer from the current prop text. `editedText` is no
    // longer mirrored on every open (that extra commit re-entered the
    // normalization effect and re-fired the same text a second later), so it
    // is initialised here instead — the only moment it starts mattering.
    setEditedText(text);
    setEditMode(true);
  }

  const openHelpReadme = useCallback(async () => {
    setHelpOpened(false);
    try {
      await openUrl(README_HELP_URLS[locale]);
    } catch (err) {
      notifications.show({
        title: tt('errors.title'),
        message: formatError(err),
        color: 'red',
      });
    }
  }, [locale, tt]);

  const mirrorPaneScroll = useCallback((side: 'left' | 'right') => {
    const src = (side === 'left' ? leftPaneRef : rightPaneRef).current;
    const dst = (side === 'left' ? rightPaneRef : leftPaneRef).current;
    if (!src || !dst) return;
    const srcRange = src.scrollHeight - src.clientHeight;
    const dstRange = dst.scrollHeight - dst.clientHeight;
    if (srcRange <= 0 || dstRange <= 0) return;
    const echoed = syncedTopRef.current[side];
    if (echoed !== null) {
      syncedTopRef.current[side] = null;
      if (Math.abs(src.scrollTop - echoed) <= 1) return;
    }
    const target = (src.scrollTop / srcRange) * dstRange;
    if (Math.abs(dst.scrollTop - target) < 1) return;
    dst.scrollTop = target;
    // Browsers round scrollTop to whole pixels: remember the value actually
    // written so its echo is recognised regardless of event ordering.
    syncedTopRef.current[side === 'left' ? 'right' : 'left'] = dst.scrollTop;
  }, []);

  const handlePaneScroll = useCallback(
    (side: 'left' | 'right') => {
      if (!syncScroll) return;
      mirrorPaneScroll(side);
    },
    [syncScroll, mirrorPaneScroll],
  );

  // Suppressed renders nothing but keeps every hook's state — the reset
  // effect above keys on `opened`, so the session survives the hide.
  if (!opened || suppressed) return null;

  return (
    <Portal>
      {/* Viewport-sized, transparent, click-through container.  Rnd's
          internal `position: absolute` is measured from its nearest
          positioned ancestor — if that's <body> with document-level scroll,
          the dialog drifts off-screen.  Anchoring Rnd inside a fixed,
          inset-0 container makes its (x, y) equal to viewport coordinates
          regardless of body overflow. */}
      <div className={classes.viewportContainer}>
        <Rnd
          position={position}
          size={size}
          onDragStop={(_, d) => setPosition({ x: d.x, y: d.y })}
          onResizeStop={(_, __, ref, ___, newPos) => {
            setSize({
              width: ref.offsetWidth,
              height: ref.offsetHeight,
            });
            setPosition(newPos);
          }}
          minWidth={MIN_W}
          minHeight={MIN_H}
          bounds="parent"
          dragHandleClassName={classes.dragHandle}
          enableResizing
          className={classes.rnd}
        >
        <div className={classes.panel} data-preview-panel>
          <header className={`${classes.header} ${classes.dragHandle}`}>
            <Text className={classes.title}>{tt('preview.title')}</Text>
            <Group gap="xs" wrap="nowrap">
              <Popover
                opened={helpOpened}
                onChange={setHelpOpened}
                position="bottom-end"
                width={420}
                withArrow
                shadow="md"
                transitionProps={{ duration: 0 }}
              >
                <Popover.Target>
                  <ActionIcon
                    variant="subtle"
                    size="sm"
                    onClick={() => setHelpOpened((o) => !o)}
                    aria-label={tt('preview.explain.help_aria')}
                  >
                    <IconHelp />
                  </ActionIcon>
                </Popover.Target>
                <Popover.Dropdown>
                  <Text size="sm" className={classes.helpText}>
                    {tt('preview.explain.details')}
                  </Text>
                  <Anchor
                    size="sm"
                    href={README_HELP_URLS[locale]}
                    target="_blank"
                    rel="noreferrer"
                    onClick={(e) => {
                      e.preventDefault();
                      void openHelpReadme();
                    }}
                  >
                    {tt('preview.explain.readme_link')}
                  </Anchor>
                </Popover.Dropdown>
              </Popover>
              <ActionIcon
                variant="subtle"
                size="sm"
                onClick={onCancel}
                aria-label={tt('preview.close')}
              >
                <IconClose />
              </ActionIcon>
            </Group>
          </header>

          <div className={classes.body}>
            <Text size="sm" className={classes.explainer}>
              {tt('preview.explain.line')}
            </Text>
            <div className={classes.panes}>
              <div className={classes.paneCol}>
                <Text className={classes.paneLabel}>{tt('preview.original')}</Text>
                {editMode ? (
                  <Textarea
                    classNames={{
                      root: classes.editTextareaRoot,
                      wrapper: classes.editTextareaWrapper,
                      input: classes.editTextareaInput,
                    }}
                    value={editedText}
                    onChange={(e) => setEditedText(e.currentTarget.value)}
                  />
                ) : (
                  <pre
                    ref={leftPaneRef}
                    className={classes.textPane}
                    onScroll={() => handlePaneScroll('left')}
                    onMouseUp={() => setSelection(window.getSelection()?.toString() ?? '')}
                  >
                    {text}
                  </pre>
                )}
              </div>

              <div className={classes.paneCol}>
                <Text className={classes.paneLabel}>{tt('preview.normalized')}</Text>
                {loading ? (
                  <div className={classes.loaderPane}>
                    <Loader size="sm" />
                  </div>
                ) : unreadable ? (
                  <div
                    id="preview-unreadable"
                    role="alert"
                    className={classes.unreadablePane}
                    data-testid="preview-unreadable"
                  >
                    <Text fw={600} c="red" size="sm">
                      {tt('preview.unreadable.title')}
                    </Text>
                    <Text size="sm">
                      {tt('preview.unreadable.character', [
                        unreadable.character,
                        formatCodepoint(unreadable.codepoint),
                        unreadable.source_line,
                        unreadable.source_column,
                      ])}
                    </Text>
                    <Text
                      size="xs"
                      ff="monospace"
                      className={classes.unreadableSnippet}
                    >
                      {unreadable.source_snippet}
                    </Text>
                    <Group gap="xs" mt="xs">
                      <Button
                        size="xs"
                        variant="light"
                        color="red"
                        onClick={handleCopyReport}
                        disabled={reportBusy}
                      >
                        {tt('preview.report.copy')}
                      </Button>
                      <Button
                        size="xs"
                        variant="default"
                        onClick={handleReportIssue}
                        disabled={reportBusy}
                      >
                        {tt('preview.report.issue')}
                      </Button>
                    </Group>
                  </div>
                ) : (
                  <pre
                    ref={rightPaneRef}
                    className={classes.textPane}
                    onScroll={() => handlePaneScroll('right')}
                    onMouseUp={() => setSelection(window.getSelection()?.toString() ?? '')}
                  >
                    {normalized}
                  </pre>
                )}
              </div>
            </div>

            <Group
              className={classes.footer}
              data-preview-footer
              gap="sm"
              wrap="wrap"
            >
              <Group gap="md" wrap="wrap">
                <Tooltip label={isSingleSourceToken(selection) ? '' : tt('dictionary.quickadd.hint')} disabled={isSingleSourceToken(selection)}>
                  <Button
                    data-preview-footer
                    variant="default"
                    size="xs"
                    data-quick-add-dictionary
                    disabled={!isSingleSourceToken(selection)}
                    onClick={() => {
                      const word = selection.trim();
                      setSelection('');
                      onAddToDictionary?.(word);
                    }}
                  >
                    {tt('dictionary.quickadd.button')}
                  </Button>
                </Tooltip>
                {!isRegen && (
                  <Select
                    size="xs"
                    aria-label={tt('preview.source_format.aria')}
                    data={[
                      {
                        value: 'auto',
                        label: tt('preview.source_format.auto_detected', [
                          formatLabels[effectiveFormat],
                        ]),
                      },
                      { value: 'plain', label: formatLabels.plain },
                      { value: 'markdown', label: formatLabels.markdown },
                      { value: 'html', label: formatLabels.html },
                    ]}
                    value={sourceFormat}
                    onChange={(v) => {
                      if (v === 'auto' || v === 'plain' || v === 'markdown' || v === 'html') {
                        setSourceFormat(v);
                      }
                    }}
                    allowDeselect={false}
                  />
                )}
                {!isRegen && (
                  <Checkbox
                    data-preview-footer
                    label={tt('preview.dont_show_again')}
                    checked={skipShortTexts}
                    onChange={(e) =>
                      setSkipShortTexts(e.currentTarget.checked)
                    }
                  />
                )}
                <Checkbox
                  data-preview-footer
                  label={tt('preview.sync_scroll')}
                  checked={syncScroll}
                  onChange={(e) => {
                    const enabled = e.currentTarget.checked;
                    setSyncScroll(enabled);
                    syncedTopRef.current = { left: null, right: null };
                    if (enabled) mirrorPaneScroll('left');
                  }}
                />
              </Group>

              <Group className={classes.footerActions} data-preview-footer gap="sm" align="center">
                <Switch
                  data-preview-footer
                  label={tt('preview.read_now')}
                  checked={playWhenReady}
                  onChange={(e) => setPlayWhenReady(e.currentTarget.checked)}
                />
                <Button variant="default" data-preview-footer onClick={onCancel}>
                  {tt('common.cancel')}
                </Button>
                {!editMode && !isRegen && (
                  <Button ref={editButtonRef} variant="outline" data-preview-footer onClick={handleEdit}>
                    {tt('preview.edit')}
                  </Button>
                )}
                {/* Regeneration cannot edit the text: the card warns, but
                    blocking the only action would leave the entry
                    unregenerable (preview-dialog spec, "Unreadable
                    character"). */}
                <Button
                  ref={confirmButtonRef}
                  data-preview-footer
                  onClick={handleSynthesize}
                  disabled={confirmDisabled}
                  aria-describedby={
                    unreadable && !isRegen ? 'preview-unreadable' : undefined
                  }
                >
                  {isRegen ? tt('preview.regenerate') : tt('preview.synthesize')}
                </Button>
              </Group>
            </Group>
          </div>
        </div>
        </Rnd>
      </div>
    </Portal>
  );
}
