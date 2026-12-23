import { ActionIcon, Button, Group, Modal, Stack, Text, Tooltip } from '@mantine/core';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { notifications } from '@mantine/notifications';
import type {
  GenerationParams,
  ImportAssetMode,
  ModelParams,
  TextEntry,
} from '../lib/tauri';
import { formatDuration, formatMb, formatSeconds } from '../lib/format';
import { useT } from '../lib/i18n';
import type { MessageKey } from '../i18n/ru';
import { formatError } from '../lib/errors';
import { useLocaleStore } from '../stores/locale';
import { IconCopy } from '../components/icons';
import {
  ABSENT,
  displayEngine,
  displayVoice,
} from '../lib/generationDisplay';
import { formatNaiveUtcDateTime } from '../lib/datetime';

export interface GenerationParamsDialogProps {
  entry: TextEntry | null;
  opened: boolean;
  onClose: () => void;
}

type T = (key: MessageKey, params?: readonly (string | number)[]) => string;

/** Short display form of a sha256 checksum. */
const SHA_DISPLAY_LEN = 12;

function displayCodeBlockMode(mode: string, tt: T): string {
  switch (mode) {
    case 'read':
      return tt('generation.code_block.read');
    // Snapshots written before the rename may carry the legacy value; it
    // meant the same as brief.
    case 'skip':
    case 'brief':
      return tt('generation.code_block.brief');
    default:
      return mode;
  }
}

function displayImageMode(mode: string, tt: T): string {
  switch (mode) {
    case 'describe_link':
      return tt('generation.image_mode.describe_link');
    case 'skip':
      return tt('generation.image_mode.skip');
    case 'describe':
      return tt('generation.image_mode.describe');
    default:
      return mode;
  }
}

function displayAssetMode(mode: ImportAssetMode, tt: T): string {
  switch (mode) {
    case 'hardlink':
      return tt('generation.asset_mode.hardlink');
    case 'copy':
      return tt('generation.asset_mode.copy');
    case 'absolute':
      return tt('generation.asset_mode.absolute');
  }
}

function displayModel(model: ModelParams): string {
  return model.sha256
    ? `${model.name} (sha256: ${model.sha256.slice(0, SHA_DISPLAY_LEN)}…)`
    : model.name;
}

function shortSha(sha: string): string {
  return `${sha.slice(0, SHA_DISPLAY_LEN)}…`;
}

function displayAudio(g: GenerationParams, tt: T): string {
  const parts: Array<string | null> = [g.audio_codec];
  if (g.audio_bytes != null) {
    // Short clips sit far below a megabyte — show KiB rather than «0.0 МБ».
    parts.push(
      g.audio_bytes >= 512 * 1024
        ? `${formatMb(g.audio_bytes)} ${tt('common.mb')}`
        : `${Math.max(1, Math.round(g.audio_bytes / 1024))} ${tt('common.kb')}`,
    );
  }
  return parts.filter((p) => p != null).join(', ') || ABSENT;
}

/**
 * Stage cost for the params dialog: `"0,8 с"` under a minute, `"1:36"` above it.
 * The unit lives in the i18n template so both languages keep their separator.
 */
function displayTiming(ms: number, tt: T, locale: string): string {
  // Decide on the same rounded tenth the formatter prints, so a 59 960 ms pass
  // reads "1:00" instead of a "60 с" that looks like a minute without one.
  const tenths = Math.round(ms / 100);
  return tenths < 600
    ? tt('generation.timing.seconds', [formatSeconds(tenths / 10, locale)])
    : formatDuration(tenths / 10);
}

function displaySource(source: NonNullable<TextEntry['source']>, tt: T): string {
  switch (source) {
    case 'clipboard':
      return tt('generation.source.clipboard');
    case 'file':
      return tt('generation.source.file');
    case 'url':
      return tt('generation.source.url');
  }
}

/**
 * Read-only details of an entry's generation snapshot (spec `ui`,
 * "Voiceover parameters dialog"). Values absent from the snapshot render as
 * a dash; entries with audio but no snapshot (synthesized by older builds)
 * show an explanatory line.
 */
export function GenerationParamsDialog({ entry, opened, onClose }: GenerationParamsDialogProps) {
  const tt = useT();
  const locale = useLocaleStore((s) => s.locale);

  if (!entry) return null;

  const g = entry.generation;
  const legacy = g === null && entry.audio_generated_at !== null;

  const fallbackRows: Array<[string, string]> =
    entry.asset_mode === 'hardlink' && entry.asset_fallback_count > 0
      ? [[tt('generation.asset_fallback'), String(entry.asset_fallback_count)]]
      : [];

  // Measured stage costs. Engines that encode while they synthesize report no
  // separate save time, and then the total equals the synthesis number, so the
  // total row is only worth showing when there is something to add up.
  const timingRows: Array<[string, string]> = [];
  if (g?.timings) {
    const { synthesis_ms: synthesisMs, saving_ms: savingMs, total_ms: totalMs } = g.timings;
    timingRows.push([tt('generation.timing.synthesis'), displayTiming(synthesisMs, tt, locale)]);
    if (savingMs != null) {
      timingRows.push([tt('generation.timing.saving'), displayTiming(savingMs, tt, locale)]);
      timingRows.push([tt('generation.timing.total'), displayTiming(totalMs, tt, locale)]);
    }
  }

  const rows: Array<[label: string, value: string]> = [
    [tt('generation.source'), entry.source ? displaySource(entry.source, tt) : ABSENT],
    [tt('generation.engine'), g ? displayEngine(g.engine, tt) : ABSENT],
    [tt('generation.voice'), g ? displayVoice(g.engine, g.voice, tt) : ABSENT],
    [
      tt('generation.sample_rate'),
      g?.sample_rate != null ? tt('generation.sample_rate.value', [g.sample_rate]) : ABSENT,
    ],
    [tt('generation.model'), g?.model ? displayModel(g.model) : ABSENT],
    [tt('generation.app_version'), g?.app_version ?? ABSENT],
    [
      tt('generation.code_block'),
      g?.code_block_mode != null ? displayCodeBlockMode(g.code_block_mode, tt) : ABSENT,
    ],
    [
      tt('generation.image_mode'),
      g?.image_mode != null ? displayImageMode(g.image_mode, tt) : ABSENT,
    ],
    [
      tt('generation.asset_mode'),
      entry.asset_mode ? displayAssetMode(entry.asset_mode, tt) : ABSENT,
    ],
    ...fallbackRows,
    [
      tt('generation.normalized_sha'),
      g?.normalized_text_sha256 ? shortSha(g.normalized_text_sha256) : ABSENT,
    ],
    [tt('generation.audio'), g ? displayAudio(g, tt) : ABSENT],
    ...timingRows,
    [tt('generation.duration'), entry.duration_sec != null ? formatDuration(entry.duration_sec) : ABSENT],
    [
      tt('generation.generated_at'),
      entry.audio_generated_at
        ? formatNaiveUtcDateTime(entry.audio_generated_at, locale)
        : ABSENT,
    ],
    [tt('generation.count'), String(entry.generation_count)],
  ];

  /**
   * Copy the entry UUID for bug reports and debugging: it names the audio
   * and timestamps files and is the only stable reference to one history
   * entry. Failures surface as the standard error notification.
   */
  const copyEntryId = async (): Promise<void> => {
    try {
      await writeText(entry.id);
    } catch (err) {
      notifications.show({
        title: tt('errors.title'),
        message: formatError(err),
        color: 'red',
      });
    }
  };

  return (
    <Modal
      opened={opened}
      onClose={onClose}
      title={tt('generation.title')}
      centered
      size="sm"
    >
      <Stack gap="sm">
        {legacy && (
          <Text size="sm" c="dimmed">
            {tt('generation.legacy')}
          </Text>
        )}
        {/* The entry UUID first: the reference key for bug reports and logs,
            rendered on one line with a copy-icon action. */}
        <Group justify="space-between" gap="sm" wrap="nowrap">
          <Text size="sm" c="dimmed" style={{ flexShrink: 0 }}>
            {tt('generation.entry_id')}
          </Text>
          <Group gap="xs" wrap="nowrap">
            <Text size="sm" ta="right" style={{ whiteSpace: 'nowrap' }}>
              {entry.id}
            </Text>
            <Tooltip label={tt('common.copy')} withArrow position="left">
              <ActionIcon
                variant="subtle"
                size="sm"
                aria-label={tt('common.copy')}
                onClick={copyEntryId}
              >
                <IconCopy size={14} />
              </ActionIcon>
            </Tooltip>
          </Group>
        </Group>
        {rows.map(([label, value]) => (
          <Group key={label} justify="space-between" gap="sm" wrap="nowrap">
            <Text size="sm" c="dimmed" style={{ flexShrink: 0 }}>
              {label}
            </Text>
            <Text size="sm" ta="right" style={{ wordBreak: 'break-word' }}>
              {value}
            </Text>
          </Group>
        ))}
        <Group justify="flex-end">
          <Button variant="default" onClick={onClose}>
            {tt('common.close')}
          </Button>
        </Group>
      </Stack>
    </Modal>
  );
}
