import { useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import {
  useContextActions,
  copyContextText,
  type ContextAction,
} from '../../components/ui/ContextMenu';
import { calendar } from '../agenda/calendar';
import { useCaptureStore } from '../capture/captureStore';
import { recordMeetingTarget } from './useMeetingActions';
import { panelState } from './meetingDetailModel';
import type { MeetingRow } from './meetingRows';
import type { DetailPanel } from './meetingsSearch';

/** The same meeting commands for a calendar block, a row, the peek and Hoje. */
export function useMeetingContext(row: MeetingRow | null, beforeNavigate?: () => void) {
  const navigate = useNavigate();
  const { t } = useTranslation();
  const label = (key: string) => t(`contextMenu.${key}`);
  return useContextActions(() => {
    if (!row) return [];
    const event = row.kind === 'recording' ? null : row.event;
    const session = row.kind === 'session' ? row.session : null;
    const meetingId = session?.meeting_id ?? (row.kind === 'recording' ? row.recording.id : null);
    const open = (panel?: DetailPanel) => {
      beforeNavigate?.();
      return session
        ? navigate({
            to: '/meetings/$sessionId',
            params: { sessionId: session.id },
            search: { panel },
          })
        : navigate({
            to: '/meetings',
            search: {
              panel,
              ...(row.kind === 'event'
                ? { event: row.event.id }
                : row.kind === 'recording'
                  ? { recording: row.recording.id }
                  : {}),
            },
          });
    };
    const capture = useCaptureStore.getState();
    const busy = !!capture.status?.active || !!capture.busy;
    const actions: ContextAction[] = [
      { id: `${row.key}:open`, label: label('open'), run: () => open() },
      { id: `${row.key}:notes`, label: label('notes'), run: () => open('notes') },
      { id: `${row.key}:title`, label: label('copyTitle'), run: () => copyContextText(row.title) },
    ];
    if (meetingId)
      actions.push({
        id: `${row.key}:media`,
        label: label('transcript'),
        children: [
          {
            id: `${row.key}:transcript`,
            label: label('transcript'),
            run: () => open('transcript'),
          },
          { id: `${row.key}:people`, label: label('people'), run: () => open('people') },
          { id: `${row.key}:files`, label: label('files'), run: () => open('files') },
        ],
      });
    if (
      panelState(row, new Date(), !!meetingId) !== 'past' &&
      !event?.cancelled &&
      row.kind !== 'recording'
    )
      actions.push({
        id: `${row.key}:record`,
        label: label('record'),
        disabled: busy,
        run: async () => {
          beforeNavigate?.();
          const createdId = await recordMeetingTarget(session, event);
          if (createdId)
            await navigate({ to: '/meetings/$sessionId', params: { sessionId: createdId } });
        },
      });
    if (event) {
      if (event.joinUrl && !event.cancelled && (!row.end || row.end > new Date()))
        actions.push({
          id: `${row.key}:join`,
          label: label('join'),
          run: () => calendar.openLink(event.id, 'join'),
        });
      actions.push({
        id: `${row.key}:outlook`,
        label: label('outlook'),
        run: () => calendar.openLink(event.id, 'outlook'),
      });
    }
    return actions;
  });
}
