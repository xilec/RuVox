// The paste-validation modal (preview-dialog spec, "Add flow gating"): what
// the fast `Ctrl+V` path shows when the active engine refuses the pasted text.
// It carries the same unreadable-character card as the normalization preview
// dialog — the message, the source snippet and the two report actions — so a
// paste that would have opened the dialog reports exactly the same facts.

import { Modal } from '@mantine/core';
import { useT } from '../lib/i18n';
import type { UnreadableCharacter } from '../lib/tauri';
import { UnreadableReportCard } from './UnreadableReportCard';

export interface PasteErrorDialogProps {
  opened: boolean;
  /** The first character the engine cannot read. */
  unreadable: UnreadableCharacter;
  /** The exact source string the positions refer to. */
  source: string;
  onClose: () => void;
}

export function PasteErrorDialog({
  opened,
  unreadable,
  source,
  onClose,
}: PasteErrorDialogProps) {
  const tt = useT();

  return (
    <Modal
      opened={opened}
      onClose={onClose}
      title={tt('preview.unreadable.title')}
      centered
      size="lg"
    >
      <UnreadableReportCard unreadable={unreadable} source={source} />
    </Modal>
  );
}
