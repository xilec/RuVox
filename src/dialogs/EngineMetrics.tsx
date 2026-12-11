import { Group, Progress, Stack, Text, Tooltip } from '@mantine/core';
import { useT } from '../lib/i18n';
import { useLocaleStore } from '../stores/locale';
import {
  QUALITY_BAR_SEGMENTS,
  formatArticleSeconds,
  formatPhraseLatency,
  formatSpeedFactor,
  qualityBarValue,
  signalBarValue,
  type EngineMetric,
} from '../lib/engineMetrics';

/**
 * Benchmark-derived quality bar and speed line for one engine row. The numbers
 * come from the generated summary; an engine the benchmark has not measured
 * renders an explicit no-data state instead of a zero bar.
 */
export function EngineMetrics({
  metric,
}: {
  metric: EngineMetric | undefined;
}) {
  const t = useT();
  const locale = useLocaleStore((state) => state.locale);

  if (!metric) {
    return (
      <Stack gap={2} mt={4}>
        <Group gap="xs" wrap="nowrap" align="center">
          <Text size="xs" c="dimmed" w={62}>
            {t('settings.models.quality_label')}
          </Text>
          <Text size="xs" c="dimmed">
            {t('settings.models.quality_none')}
          </Text>
        </Group>
        <Group gap="xs" wrap="nowrap" align="center">
          <Text size="xs" c="dimmed" w={62}>
            {t('settings.models.signal_label')}
          </Text>
          <Text size="xs" c="dimmed">
            {t('settings.models.signal_none')}
          </Text>
        </Group>
        <Group gap="xs" wrap="nowrap" align="center">
          <Text size="xs" c="dimmed" w={62}>
            {t('settings.models.speed_label')}
          </Text>
          <Text size="xs" c="dimmed">
            {t('settings.models.speed_none')}
          </Text>
        </Group>
      </Stack>
    );
  }

  const filled = qualityBarValue(metric.quality);
  const qualityHint = t('settings.models.quality_hint');
  const qualityValue = t('settings.models.quality_value', [metric.quality]);

  const signalFilled = signalBarValue(metric.signal);
  const signalHint = t('settings.models.signal_hint');
  const signalValue = t('settings.models.signal_value', [metric.signal]);
  const latency = formatPhraseLatency(metric.short_ms, locale);
  const phrase = t(
    latency.unit === 's'
      ? 'settings.models.speed_phrase_s'
      : 'settings.models.speed_phrase_ms',
    [latency.value],
  );
  const speedHint = t('settings.models.speed_hint', [
    formatSpeedFactor(metric.speed_x, locale),
    formatArticleSeconds(metric.speed_x, locale),
    phrase,
  ]);

  return (
    <Stack gap={2} mt={4}>
      <Group gap="xs" wrap="nowrap" align="center">
        <Text size="xs" c="dimmed" w={62}>
          {t('settings.models.quality_label')}
        </Text>
        <Tooltip
          label={qualityHint}
          withArrow
          multiline
          maw={300}
          zIndex={600}
          events={{ hover: true, focus: true, touch: true }}
        >
          <Progress.Root
            size="sm"
            radius="xl"
w={110}
            style={{ gap: 2 }}
            role="img"
            aria-label={`${qualityValue}. ${qualityHint}`}
            tabIndex={0}
            data-quality-bar
            data-quality-value={filled}
          >
            {Array.from({ length: QUALITY_BAR_SEGMENTS }, (_, index) => (
              <Progress.Section
                key={index}
                value={100 / QUALITY_BAR_SEGMENTS}
                color={index < filled ? 'teal.5' : 'gray.6'}
                style={{ flex: '1 1 0' }}
              />
            ))}
          </Progress.Root>
        </Tooltip>
<Text size="sm" fw={700} style={{ whiteSpace: 'nowrap' }}>
          {qualityValue}
        </Text>
      </Group>
      <Group gap="xs" wrap="nowrap" align="center">
        <Text size="xs" c="dimmed" w={62}>
          {t('settings.models.signal_label')}
        </Text>
        <Tooltip
          label={signalHint}
          withArrow
          multiline
          maw={300}
          zIndex={600}
          events={{ hover: true, focus: true, touch: true }}
        >
          <Progress.Root
            size="sm"
            radius="xl"
w={110}
            style={{ gap: 2 }}
            role="img"
            aria-label={`${signalValue}. ${signalHint}`}
            tabIndex={0}
            data-signal-bar
            data-signal-value={signalFilled}
          >
            {Array.from({ length: QUALITY_BAR_SEGMENTS }, (_, index) => (
              <Progress.Section
                key={index}
                value={100 / QUALITY_BAR_SEGMENTS}
                color={index < signalFilled ? 'blue.5' : 'gray.6'}
                style={{ flex: '1 1 0' }}
              />
            ))}
          </Progress.Root>
        </Tooltip>
<Text size="sm" fw={700} style={{ whiteSpace: 'nowrap' }}>
          {signalValue}
        </Text>
      </Group>
      <Group gap="xs" wrap="nowrap" align="center">
        <Text size="xs" c="dimmed" w={62}>
          {t('settings.models.speed_label')}
        </Text>
        <Tooltip
          label={speedHint}
          withArrow
          multiline
          maw={300}
          zIndex={600}
          events={{ hover: true, focus: true, touch: true }}
        >
          <Text size="xs" tabIndex={0} aria-label={speedHint}>
            <Text span fw={700}>
              {t('settings.models.speed_article', [
                formatSpeedFactor(metric.speed_x, locale),
              ])}
            </Text>
            <Text span c="dimmed">
              {' · '}
              {phrase}
            </Text>
          </Text>
        </Tooltip>
      </Group>
    </Stack>
  );
}
