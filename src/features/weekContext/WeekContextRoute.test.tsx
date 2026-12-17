import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import i18n from '../../lib/i18n';
import { calendar } from '../agenda/calendar';
import { resetBoardSessionForTests } from '../board/persistence';
import { WeekContextRoute } from './WeekContextRoute';

const navigate = vi.fn();
vi.mock('@tanstack/react-router', () => ({ useNavigate: () => navigate }));
vi.mock('@tauri-apps/api/core', async (original) => ({
  ...(await original<object>()),
  invoke: vi.fn(),
}));
vi.mock('../agenda/calendar', () => ({ calendar: { status: vi.fn() } }));

const WRITES = [
  'create_note',
  'update_note',
  'board_save',
  'library_import_people',
  'library_create_person',
  'library_create_session',
  'links_add',
];
const today = new Date(2026, 11, 5);
const text = `### 04/12 14:00 · Comitê de dados
Participantes: Ana Souza, Bruno Lima.

| Quem | O quê | Prazo |
|---|---|---|
| Ana Souza | Publicar o painel de vendas | seg 07/12 |
| Bruno Lima | Revisar o contrato | — |
| Ana Souza | Trocar a senha do servidor | 09/12 |
`;
let modelTarget: string | null;
let notes = 0;

beforeEach(async () => {
  await i18n.changeLanguage('pt-BR');
  navigate.mockReset();
  resetBoardSessionForTests();
  modelTarget = null;
  notes = 0;
  vi.mocked(calendar.status).mockResolvedValue({
    account: 'me@x.com',
    syncedAt: null,
    events: [
      {
        id: 'ev1',
        title: 'Comitê de Dados',
        startsAt: new Date(2026, 11, 4, 14).toISOString(),
        endsAt: new Date(2026, 11, 4, 15).toISOString(),
        cancelled: false,
        allDay: false,
        attendees: [],
      },
    ],
  });
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command: string, args?: unknown) => {
    const a = (args ?? {}) as Record<string, unknown>;
    switch (command) {
      case 'week_context_status':
        return { offered: true, modelTarget };
      case 'library_voice_profiles':
        return {
          profileGeneration: 1,
          profiles: [{ personId: 'p1', name: 'Bruno Lima', spaces: [] }],
        };
      case 'library_sessions':
        return [];
      case 'create_note': {
        notes += 1;
        const id = `00000000-0000-4000-8000-00000000000${notes}`;
        return { id, title: '', path: `n${notes}.md`, tags: [], created_at: '', updated_at: '' };
      }
      case 'update_note':
        return { id: a.id, title: '', path: 'x.md', tags: [], created_at: '', updated_at: '' };
      case 'board_load':
        return { version: 3, revision: 0, items: [], edges: [] };
      case 'board_save':
        return { ...(a.board as object), revision: 1 };
      case 'library_import_people':
        return { created: 1, skipped: 0 };
      case 'library_create_session':
        return { id: 'session-1', title: 'Comitê de Dados' };
      case 'links_add':
        return null;
      case 'week_context_model_extract':
        return { activities: [], people: [] };
      default:
        throw new Error(`unexpected ${command}`);
    }
  });
});

const writes = () => vi.mocked(invoke).mock.calls.filter(([c]) => WRITES.includes(c));
const called = (command: string) =>
  vi
    .mocked(invoke)
    .mock.calls.filter(([c]) => c === command)
    .map(([, a]) => a as never);

async function organize(input = text) {
  render(<WeekContextRoute today={today} />);
  fireEvent.change(screen.getByLabelText('Sua semana'), { target: { value: input } });
  fireEvent.click(screen.getByRole('button', { name: 'Organizar' }));
  await screen.findByRole('heading', { name: '3 atividades' });
}

it('"Pular" saves nothing and returns to Hoje', async () => {
  render(<WeekContextRoute today={today} />);
  fireEvent.change(screen.getByLabelText('Sua semana'), { target: { value: text } });
  fireEvent.click(screen.getByRole('button', { name: 'Pular' }));
  expect(navigate).toHaveBeenCalledWith({ to: '/' });
  expect(writes()).toEqual([]);
});

it('reviews before saving: nothing is written until "Salvar", and edits are what gets saved', async () => {
  await organize();
  expect(writes()).toEqual([]);
  expect(screen.getByRole('heading', { name: '2 pessoas' })).toBeInTheDocument();
  expect(screen.getByText('já cadastrada')).toBeInTheDocument();

  const title = screen.getByDisplayValue('Publicar o painel de vendas');
  fireEvent.change(title, { target: { value: 'Publicar o painel de vendas no portal' } });
  fireEvent.click(screen.getByRole('checkbox', { name: 'Incluir: Trocar a senha do servidor' }));
  const row = title.closest('li')!;
  expect(within(row).getByLabelText('Prazo')).toHaveValue('2026-12-07');
  expect(within(row).getByLabelText('Dono')).toHaveValue('Ana Souza');

  // Back keeps the text; organizing again starts a fresh review.
  fireEvent.click(screen.getByRole('button', { name: 'Voltar' }));
  expect(screen.getByLabelText('Sua semana')).toHaveValue(text);
  fireEvent.click(screen.getByRole('button', { name: 'Organizar' }));
  await screen.findByRole('heading', { name: '3 atividades' });
  fireEvent.change(screen.getByDisplayValue('Publicar o painel de vendas'), {
    target: { value: 'Publicar o painel de vendas no portal' },
  });
  fireEvent.click(screen.getByRole('checkbox', { name: 'Incluir: Trocar a senha do servidor' }));
  expect(writes()).toEqual([]);

  // 2 activities + Ana (new; Bruno exists) + the week note.
  fireEvent.click(screen.getByRole('button', { name: 'Salvar 4 itens' }));
  await screen.findByText(/Salvas 2 atividades, 1 pessoas novas e 2 ligações/);

  expect(called('library_import_people')).toEqual([
    { names: ['Ana Souza'], consentOrigin: 'Citada por você no relato da semana' },
  ]);
  const bodies = called('update_note').map((a: { content: string }) => a.content);
  expect(bodies).toHaveLength(3);
  expect(bodies[0]).toContain('# Publicar o painel de vendas no portal');
  expect(bodies[0]).toContain('- Dono: Ana Souza');
  expect(bodies[0]).toContain('- Prazo: 2026-12-07');
  expect(bodies[0]).toContain('- Reunião: Comitê de Dados (2026-12-04)');
  const [listed] = bodies[2].split('## Texto original');
  expect([bodies[0], bodies[1], listed].join('\n')).not.toContain('Trocar a senha');
  expect(bodies[2]).toMatch(/^# Semana de 30\/11 a 06\/12/);
  expect(bodies[2]).toContain('## Texto original');

  const board = called('board_save')[0] as {
    board: { items: { kind: string; parentId?: string }[] };
  };
  const area = board.board.items.find((i) => i.kind === 'area')!;
  expect(board.board.items.filter((i) => i.kind === 'card' && i.parentId)).toHaveLength(2);
  expect(area).toBeDefined();

  // The calendar event had no session: it is created once, then both are linked.
  expect(called('library_create_session')).toHaveLength(1);
  expect(called('links_add')).toHaveLength(2);
});

it('"Descartar" in the review saves nothing', async () => {
  await organize();
  fireEvent.click(screen.getByRole('button', { name: 'Descartar' }));
  expect(navigate).toHaveBeenCalledWith({ to: '/' });
  expect(writes()).toEqual([]);
});

it('a failed save keeps what was saved and retries only the rest', async () => {
  await organize();
  const base = vi.mocked(invoke).getMockImplementation()!;
  let failOnce = true;
  vi.mocked(invoke).mockImplementation(async (command, args) => {
    if (command === 'board_save' && failOnce) {
      failOnce = false;
      throw new Error('board revision conflict');
    }
    return base(command, args);
  });
  fireEvent.click(screen.getByRole('button', { name: 'Salvar 5 itens' }));
  await screen.findByText(/Parte não foi salva/);
  expect(called('create_note')).toHaveLength(3);
  fireEvent.click(screen.getByRole('button', { name: 'Salvar 5 itens' }));
  await screen.findByText(/Salvas 3 atividades/);
  expect(called('create_note')).toHaveLength(4);
  expect(called('library_import_people')).toHaveLength(1);
});

it('offers the model only when it is on, unchecked, and asks it only when checked', async () => {
  render(<WeekContextRoute today={today} />);
  await waitFor(() => expect(called('week_context_status')).toHaveLength(1));
  expect(screen.queryByRole('checkbox', { name: /Usar o modelo/ })).toBeNull();
});

it('with the model on, the option starts unchecked and nothing is sent unless checked', async () => {
  modelTarget = 'me@mac';
  render(<WeekContextRoute today={today} />);
  const option = await screen.findByRole('checkbox', { name: /Usar o modelo em me@mac/ });
  expect(option).not.toBeChecked();
  fireEvent.change(screen.getByLabelText('Sua semana'), { target: { value: text } });
  fireEvent.click(screen.getByRole('button', { name: 'Organizar' }));
  await screen.findByRole('heading', { name: '3 atividades' });
  expect(called('week_context_model_extract')).toHaveLength(0);

  fireEvent.click(screen.getByRole('button', { name: 'Voltar' }));
  fireEvent.click(screen.getByRole('checkbox', { name: /Usar o modelo/ }));
  fireEvent.click(screen.getByRole('button', { name: 'Organizar' }));
  await screen.findByRole('heading', { name: '3 atividades' });
  expect(called('week_context_model_extract')).toEqual([{ text, today: '2026-12-05' }]);
});

it('reads .md and .txt files and refuses other types', async () => {
  render(<WeekContextRoute today={today} />);
  const input = screen.getByTestId('week-file-input');
  const files = [
    new File(['- [ ] Ligar para o banco'], 'semana.md', { type: 'text/markdown' }),
    new File(['%PDF'], 'ata.pdf', { type: 'application/pdf' }),
  ];
  fireEvent.change(input, { target: { files } });
  await waitFor(() =>
    expect(screen.getByLabelText('Sua semana')).toHaveValue(
      'Arquivo: semana.md\n\n- [ ] Ligar para o banco'
    )
  );
  expect(screen.getByText(/ata\.pdf: formato não suportado/)).toBeInTheDocument();
});
