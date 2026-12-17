import { useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useContextActions } from '../../components/ui/ContextMenu';
import { noteContextActions } from '../context/noteActions';
import { useState } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import type { NoteContent } from '../../lib/bindings';
import type { EditorFocusRequest } from './editorFocusRequest';
import { CanvasNoteContent } from '../board/editor/CanvasNote';
/** Keep canvas color markup intact when the same note opens outside the board. */
export function ColoredNoteEditor({
  noteId,
  content,
  focusRequest,
  embedded = false,
}: {
  noteId: string;
  embedded?: boolean;
  content: NoteContent;
  focusRequest?: EditorFocusRequest;
}) {
  const client = useQueryClient();
  const navigate = useNavigate();
  const { t } = useTranslation();
  const context = useContextActions(() =>
    noteContextActions(
      noteId,
      (key) => t(`contextMenu.${key}`),
      (id) => navigate({ to: '/workspace/$noteId', params: { noteId: id } })
    ).filter((action) => !embedded || !action.id.endsWith(':duplicate'))
  );
  const [editing, setEditing] = useState(true);
  return (
    <div {...context} className="contents">
      <CanvasNoteContent
        noteId={noteId}
        content={content}
        client={client}
        editing={editing}
        edit={() => setEditing(true)}
        close={() => setEditing(false)}
        activity={/^\s*#/.test(content.markdown)}
        focusRequest={focusRequest}
      />
    </div>
  );
}
