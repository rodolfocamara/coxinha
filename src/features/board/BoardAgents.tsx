import { useMemo, type MouseEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { Panel, useReactFlow } from '@xyflow/react';
import { Bot, ExternalLink, GitPullRequest, Hand, X } from 'lucide-react';
import type { AgentEntry, Note } from '../../lib/bindings';
import { resolveNote } from '../workspace/workspaceModel';
import { clearAgentStatus, openAgentLink, useAgentStatus } from './agentStatus';
import type { Board } from './model';
import { boardFit } from './useBoardViewport';

const icon = { size: 12, strokeWidth: 1.75, 'aria-hidden': true } as const;

/** Spec 0140 P3: the assistant's status on an activity card, always labelled as a suggestion. */
export function AgentChip({ noteId }: { noteId: string | null }) {
  const { t } = useTranslation();
  const entry = useAgentStatus((s) => (noteId ? s.entries[noteId] : undefined));
  if (!noteId || !entry) return null;
  const status = t(`workspace.agent.status.${entry.status}`, { defaultValue: entry.status });
  const open = (target: 'thread' | 'pr') => (event: MouseEvent) => {
    event.stopPropagation();
    void openAgentLink(noteId, target).catch(() => undefined);
  };
  return (
    <div
      className="ws-agent nodrag"
      data-status={entry.status}
      role="group"
      aria-label={t('workspace.agent.label', { status })}
      title={entry.note ?? undefined}
    >
      <span className="ws-agent-status">
        <Bot {...icon} />
        {status}
      </span>
      {entry.agent && <span className="ws-agent-name">{entry.agent}</span>}
      {entry.thread && (
        <button
          type="button"
          className="ws-agent-link"
          onClick={open('thread')}
          aria-label={t('workspace.agent.openThread', {
            title: entry.threadTitle ?? entry.agent ?? '',
          })}
          title={t('workspace.agent.openThread', { title: entry.threadTitle ?? '' })}
        >
          <ExternalLink {...icon} />
          <span>{entry.threadTitle ?? t('workspace.agent.thread')}</span>
        </button>
      )}
      {entry.pr && (
        <button
          type="button"
          className="ws-agent-link"
          onClick={open('pr')}
          aria-label={t('workspace.agent.openPr')}
          title={t('workspace.agent.openPr')}
        >
          <GitPullRequest {...icon} />
        </button>
      )}
      <button
        type="button"
        className="ws-agent-clear"
        onClick={(event) => {
          event.stopPropagation();
          void clearAgentStatus(noteId).catch(() => undefined);
        }}
        aria-label={t('workspace.agent.clear')}
        title={t('workspace.agent.clear')}
      >
        <X {...icon} />
      </button>
    </div>
  );
}

/** Card item ids whose activity waits on the owner. */
export function waitingCards(
  board: Board,
  notes: Note[],
  entries: Record<string, AgentEntry | undefined>
) {
  return board.items
    .filter((i) => i.kind === 'card')
    .filter((i) => {
      const id = resolveNote(notes, i)?.id;
      return !!id && entries[id]?.status === 'waiting';
    })
    .map((i) => i.id);
}

/** "N waiting on you": a click fits the view to those cards. */
export function WaitingPanel({ board, notes }: { board: Board; notes: Note[] }) {
  const { t } = useTranslation();
  const flow = useReactFlow();
  const entries = useAgentStatus((s) => s.entries);
  const ids = useMemo(() => waitingCards(board, notes, entries), [board, notes, entries]);
  if (!ids.length) return null;
  return (
    <Panel position="top-right" className="ws-island ws-waiting">
      <button
        type="button"
        className="ws-tool ws-waiting-button"
        onClick={() =>
          void flow.fitView({ nodes: ids.map((id) => ({ id })), ...boardFit, duration: 200 })
        }
        title={t('workspace.agent.waitingHint')}
      >
        <Hand size={14} strokeWidth={1.75} aria-hidden="true" />
        {t('workspace.agent.waiting', { count: ids.length })}
      </button>
    </Panel>
  );
}
