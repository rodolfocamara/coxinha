import { useTranslation } from 'react-i18next';
import {
  copyContextText,
  useContextActions,
  type ContextAction,
} from '../../components/ui/ContextMenu';
import { boardSession } from '../board/persistence';
import type { BoardItem, Color } from '../board/model';
import { noteContextActions } from '../context/noteActions';
import type { Workspace } from './useWorkspace';

export function useWorkspaceContext(
  ws: Workspace,
  detach: (item: BoardItem) => unknown,
  trash: (id: string, title: string) => unknown
) {
  const { t } = useTranslation();
  const label = (key: string) => t(`contextMenu.${key}`);
  return useContextActions(({ target, point }) => {
    if (target.closest('.react-flow__handle, .board-resize-handle, .board-resize-line')) return [];
    const board = boardSession.get();
    if (!board) return [];
    if (target.closest('.react-flow__minimap'))
      return [
        { id: 'minimap:fit', label: label('fitView'), run: ws.viewport.fitAll },
        { id: 'minimap:zoom', label: label('resetZoom'), run: ws.viewport.resetZoom },
      ];
    const node = target.closest<HTMLElement>('.react-flow__node, [data-context-item]');
    const id = node?.dataset.id ?? node?.dataset.contextItem;
    const item = board.items.find((entry) => entry.id === id);
    if (item) {
      const actions: ContextAction[] = [
        { id: `${item.id}:open`, label: label('open'), run: () => ws.selectById(item.id, true) },
        {
          id: `${item.id}:title`,
          label: label('copyTitle'),
          run: () => copyContextText(ws.title(item)),
        },
      ];
      if (item.kind === 'area') {
        actions.push({
          id: `${item.id}:properties`,
          label: label('rename'),
          run: () => ws.selectById(item.id, true),
        });
        actions.push({
          id: `${item.id}:color`,
          label: label('color'),
          children: (['neutral', 'orange', 'green', 'blue', 'purple'] as Color[]).map((color) => ({
            id: `${item.id}:color:${color}`,
            label: t(`workspace.colors.${color}`),
            run: () => ws.patch(item.id, { color }),
          })),
        });
      } else {
        const note = ws.notes.find((entry) => entry.id === item.noteId);
        if (note)
          actions.push({
            id: `${item.id}:note`,
            label: label('note'),
            children: noteContextActions(note.id, label, ws.openNote).filter(
              (entry) => !entry.id.endsWith(':open') && !entry.id.endsWith(':title')
            ),
          });
        if (item.kind === 'card')
          actions.push({
            id: `${item.id}:progress`,
            label: t('workspace.progress'),
            children: [0, 25, 50, 75, 100].map((progress) => ({
              id: `${item.id}:progress:${progress}`,
              label: `${progress}%`,
              run: () => ws.patch(item.id, { progress }),
            })),
          });
        actions.push({
          id: `${item.id}:kind`,
          label: label(item.kind === 'card' ? 'toNote' : 'toActivity'),
          run: () => (item.kind === 'card' ? ws.demote(item.id) : ws.promote(item.id)),
        });
        actions.push({
          id: `${item.id}:area`,
          label: label('moveToArea'),
          children: [
            {
              id: `${item.id}:area:none`,
              label: label('noArea'),
              run: () => ws.assignArea(item.id, null),
            },
            ...board.items
              .filter((entry) => entry.kind === 'area')
              .map((area) => ({
                id: `${item.id}:area:${area.id}`,
                label: ws.title(area),
                run: () => ws.assignArea(item.id, area.id),
              })),
          ],
        });
        if (note)
          actions.push({
            id: `${item.id}:trash`,
            label: label('trashNote'),
            danger: true,
            run: () => trash(note.id, note.title),
          });
      }
      actions.push({
        id: `${item.id}:arrange`,
        label: label('arrange'),
        children: (['front', 'back'] as const).map((direction) => ({
          id: `${item.id}:layer:${direction}`,
          label: label(direction),
          run: () => ws.layer(item.id, direction),
        })),
      });
      actions.push({
        id: `${item.id}:detach`,
        label: label(item.kind === 'area' ? 'removeArea' : 'removeCard'),
        danger: true,
        run: () => detach(item),
      });
      const organized = actions.filter((entry) => /:(kind|area|arrange)$/.test(entry.id));
      const primary = actions.filter((entry) => !organized.includes(entry) && !entry.danger);
      if (organized.length)
        primary.push({
          id: `${item.id}:organize`,
          label: label('arrange'),
          children: organized.flatMap((entry) =>
            entry.id.endsWith(':arrange') ? (entry.children ?? []) : [entry]
          ),
        });
      return [...primary, ...actions.filter((entry) => entry.danger)];
    }
    const edgeId = target.closest<HTMLElement>('.react-flow__edge')?.dataset.id;
    const edge = board.edges.find((entry) => entry.id === edgeId);
    if (edge)
      return [
        {
          id: `${edge.id}:source`,
          label: label('openSource'),
          run: () => ws.selectById(edge.source, true),
        },
        {
          id: `${edge.id}:target`,
          label: label('openTarget'),
          run: () => ws.selectById(edge.target, true),
        },
        {
          id: `${edge.id}:remove`,
          label: label('removeDependency'),
          danger: true,
          run: () => ws.disconnect(edge.id),
        },
      ];
    const noteId = target.closest<HTMLElement>('[data-context-note]')?.dataset.contextNote;
    if (noteId)
      return [
        ...noteContextActions(noteId, label, ws.openNote),
        { id: `${noteId}:place`, label: label('placeOnBoard'), run: () => ws.place(noteId) },
        {
          id: `${noteId}:trash`,
          label: label('trashNote'),
          danger: true,
          run: () => trash(noteId, ws.notes.find((entry) => entry.id === noteId)?.title ?? ''),
        },
      ];
    if (!target.closest('.react-flow__pane, .ws-canvas') || target.closest('button')) return [];
    const at = ws.viewport.screenPosition(point);
    return [
      {
        id: 'board:new-note',
        label: label('newNoteHere'),
        disabled: ws.creating === 'busy',
        run: () => ws.createNote(at),
      },
      {
        id: 'board:new-activity',
        label: label('newActivityHere'),
        disabled: ws.creating === 'busy',
        run: () => ws.createActivity(at),
      },
      { id: 'board:new-area', label: label('newAreaHere'), run: () => ws.addArea(at) },
      { id: 'board:fit', label: label('fitView'), run: ws.viewport.fitAll },
      { id: 'board:zoom', label: label('resetZoom'), run: ws.viewport.resetZoom },
      { id: 'board:notes', label: label('showNotes'), run: () => ws.setDrawerOpen(true) },
    ];
  });
}
