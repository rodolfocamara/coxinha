import { commands } from '../../lib/bindings';
import { flushPendingSaves } from '../../lib/lifecycle';
import { useAppStore } from '../../lib/store';
import { copyContextText, type ContextAction } from '../../components/ui/ContextMenu';

export function noteContextActions(
  id: string,
  label: (key: string) => string,
  open: (id: string) => unknown
): ContextAction[] {
  const note = useAppStore.getState().notes.find((entry) => entry.id === id);
  if (!note) return [];
  return [
    { id: `note:${id}:open`, label: label('open'), run: () => open(id) },
    { id: `note:${id}:title`, label: label('copyTitle'), run: () => copyContextText(note.title) },
    {
      id: `note:${id}:link`,
      label: label('copyLink'),
      run: () => copyContextText(`coxinha://notes/${id}`),
    },
    {
      id: `note:${id}:contents`,
      label: label('copyMarkdown'),
      run: async () => {
        await flushPendingSaves();
        const result = await commands.getNote(id);
        if (result.status === 'error') throw new Error(String(result.error));
        await copyContextText(result.data.markdown);
      },
    },
    {
      id: `note:${id}:duplicate`,
      label: label('duplicateNote'),
      run: async () => {
        await flushPendingSaves();
        const copy = await useAppStore.getState().duplicateNote(id);
        await open(copy.id);
      },
    },
  ];
}
