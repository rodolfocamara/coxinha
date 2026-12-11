import { useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { copyContextText, useContextActions } from '../../components/ui/ContextMenu';
import { noteContextActions } from './noteActions';

export function useAppContext() {
  const navigate = useNavigate();
  const { t } = useTranslation();
  return useContextActions(({ target }) => {
    const label = (key: string) => t(`contextMenu.${key}`);
    const note = target.closest<HTMLElement>('[data-context-note], [data-note]');
    const noteId = note?.dataset.contextNote ?? note?.dataset.note;
    if (noteId)
      return noteContextActions(noteId, label, (id) =>
        navigate({ to: '/workspace/$noteId', params: { noteId: id } })
      );
    const person = target.closest<HTMLElement>('[data-context-person]');
    if (person?.dataset.contextPerson)
      return [
        {
          id: `person:${person.dataset.contextPerson}:open`,
          label: label('open'),
          run: () =>
            navigate({
              to: '/people',
              search: { person: person.dataset.contextPerson, name: person.dataset.contextName },
            }),
        },
        {
          id: `person:${person.dataset.contextPerson}:copy`,
          label: label('copyName'),
          run: () => copyContextText(person.dataset.contextName ?? ''),
        },
      ];
    const row = target.closest<HTMLElement>('.cx-settings-row');
    if (row) {
      const title = row.querySelector('[id$="-title"], h2, h3')?.textContent ?? '';
      const values = [
        ...row.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>(
          'input:not([type="password"]), textarea'
        ),
      ]
        .filter((input) => !input.matches('[type="checkbox"], [type="radio"]'))
        .map((input) => input.value);
      const switches = [...row.querySelectorAll('[role="switch"]')].map((input) =>
        input.getAttribute('aria-checked')
      );
      const selected = row.querySelector('[role="combobox"]')?.textContent;
      return [
        {
          id: `setting:${row.dataset.contextSetting ?? title}`,
          label: label('copyValue'),
          run: () =>
            copyContextText([title, ...values, ...switches, selected].filter(Boolean).join(': ')),
        },
      ];
    }
    const copy = target.closest<HTMLElement>('[data-context-copy]');
    if (copy)
      return [
        {
          id: 'copy:shown',
          label: label('copyText'),
          run: () =>
            copyContextText(copy.dataset.contextCopy || copy.innerText || copy.textContent || ''),
        },
      ];
    return [];
  });
}
