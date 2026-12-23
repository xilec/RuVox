// The unreadable-character card shared by the normalization preview dialog
// and the paste-validation modal: the same facts (character, code point,
// position, snippet) and the same two report actions, so a paste that the
// engine refuses reports exactly what the dialog would report.

import { useState } from 'react';
import { Button, Group, Stack, Text } from '@mantine/core';
import { notifications } from '@mantine/notifications';
import { openUrl, revealItemInDir } from '@tauri-apps/plugin-opener';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import classes from './UnreadableReportCard.module.css';
import { commands } from '../lib/tauri';
import type { UnreadableCharacter } from '../lib/tauri';
import {
  fileIssueUrl,
  formatBugPrompt,
  formatCodepoint,
  inlineIssueUrl,
} from '../lib/previewReport';
import { formatError } from '../lib/errors';
import { useT } from '../lib/i18n';

/** One notification id, so a repeated attempt updates the hint in place. */
const REPORT_ATTACH_NOTIFICATION_ID = 'preview-report-attach';

export interface UnreadableReportCardProps {
  unreadable: UnreadableCharacter;
  /** The exact source string the positions refer to — the extracted text the
   *  probe saw, never the raw markup. */
  source: string;
  /** `pane` fills the preview dialog's right column; `card` is the compact
   *  modal form. */
  variant?: 'pane' | 'card';
}

export function UnreadableReportCard({
  unreadable,
  source,
  variant = 'card',
}: UnreadableReportCardProps) {
  const tt = useT();
  // Guards the two report buttons: a double click must not write a second
  // dump or fire two toasts.
  const [reportBusy, setReportBusy] = useState(false);

  /** Dump the source to `bug-reports/`, reporting a failure itself. */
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
    if (reportBusy) return;
    setReportBusy(true);
    try {
      const path = await dumpSource(source);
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
    if (reportBusy) return;
    setReportBusy(true);
    // A previous attempt's hint points at a file saved for older text.
    notifications.hide(REPORT_ATTACH_NOTIFICATION_ID);
    try {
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

  return (
    <div
      id="preview-unreadable"
      role="alert"
      className={variant === 'pane' ? classes.pane : classes.card}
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
      <Text size="xs" ff="monospace" className={classes.snippet}>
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
  );
}
