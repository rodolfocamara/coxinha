import { describe, expect, it } from 'vitest';
import { findDate, weekOf, isoDay } from './dates';
import { extract, merge, splitNames } from './extract';

// Saturday 2026-12-05.
const today = new Date(2026, 11, 5);

const notes = `# Minha semana

## Contexto

- O material é bom para a segunda quinzena e fraco antes disso.
- **Confiança alta:** conferido contra a transcrição.

| Arquivo | O que tem |
|---|---|
| notas.md | Resumo da semana |

### 04/12 14:00 · Comitê de dados (\`ab12cd\`) · confiança alta
Participantes: Ana Souza, Bruno Lima, Carla.

| Quem | O quê | Prazo |
|---|---|---|
| Ana Souza | Publicar o painel de vendas | seg 07/12 |
| Bruno Lima (remoto) | Revisar o contrato **do fornecedor** | — |
| Todos | Próxima reunião | 10/12 |

### 03/12 · Conversa com Diego

- Carla: mandar a planilha de custos até sexta.
- Discutimos o orçamento do trimestre.
- Aberto: definir o fornecedor de nuvem

**Pendências:**
- Agendar a revisão com o jurídico

## Solto

- [ ] Renovar o certificado 15/12
- [x] Fechar a nota fiscal
Amanhã vou ligar para o banco. Choveu muito na quarta.
Preciso revisar o contrato do fornecedor.
`;

describe('extract', () => {
  const found = extract(notes, today, ['Diego Alves']);
  const byTitle = (title: string) => found.activities.find((a) => a.title === title);

  it('reads task tables with owner and due date, and skips reference tables', () => {
    expect(byTitle('Publicar o painel de vendas')).toMatchObject({
      owner: 'Ana Souza',
      due: '2026-12-07',
      context: 'Comitê de dados',
      contextDate: '2026-12-04',
    });
    expect(byTitle('Revisar o contrato do fornecedor')).toMatchObject({
      owner: 'Bruno Lima',
      due: null,
    });
    expect(byTitle('Próxima reunião')).toMatchObject({ owner: '', due: '2026-12-10' });
    expect(byTitle('Resumo da semana')).toBeUndefined();
  });

  it('takes Name: bullets of known people, task lists and open checkboxes', () => {
    expect(byTitle('Mandar a planilha de custos até sexta.')).toMatchObject({
      owner: 'Carla',
      due: '2026-12-11',
      context: 'Conversa com Diego',
      contextDate: '2026-12-03',
    });
    expect(byTitle('Agendar a revisão com o jurídico')).toBeDefined();
    expect(byTitle('Renovar o certificado 15/12')).toMatchObject({ due: '2026-12-15' });
    expect(byTitle('Fechar a nota fiscal')).toBeUndefined();
    // Bullets under a dated (meeting) heading are proposed; the review drops noise.
    expect(byTitle('Discutimos o orçamento do trimestre.')).toBeDefined();
    expect(byTitle('Definir o fornecedor de nuvem')).toBeDefined();
    expect(found.activities.some((a) => a.title.startsWith('Confiança'))).toBe(false);
    expect(found.activities.some((a) => a.title.startsWith('O material'))).toBe(false);
  });

  it('keeps sentences with a commitment, once per title', () => {
    expect(byTitle('Amanhã vou ligar para o banco.')).toBeDefined();
    expect(byTitle('Choveu muito na quarta.')).toBeUndefined();
    expect(byTitle('Preciso revisar o contrato do fornecedor.')).toBeDefined();
    const titles = found.activities.map((a) => a.title.toLowerCase());
    expect(new Set(titles).size).toBe(titles.length);
  });

  it('finds people in participant lines and owners, never "Todos"', () => {
    expect(found.people).toEqual(['Ana Souza', 'Bruno Lima', 'Carla']);
  });

  it('returns nothing for empty text', () => {
    expect(extract('  \n', today)).toEqual({ activities: [], people: [] });
  });
});

describe('dates', () => {
  it('resolves explicit, ISO and relative dates against today', () => {
    expect(findDate('até 07/12', today)).toBe('2026-12-07');
    expect(findDate('para 02/01', today)).toBe('2027-01-02');
    expect(findDate('reunião do dia 20/11', today, true)).toBe('2026-11-20');
    // When something happened is not a deadline; a later date still is.
    expect(findDate('aberto desde 03/11', today)).toBeNull();
    expect(findDate('falamos em 01/12, entregar 10/12', today)).toBe('2026-12-10');
    expect(findDate('since 2026-11-03', today)).toBeNull();
    expect(findDate('2026-12-31', today)).toBe('2026-12-31');
    expect(findDate('31/02', today)).toBeNull();
    expect(findDate('entregar até amanhã', today)).toBe('2026-12-06');
    expect(findDate('mandar até sexta', today)).toBe('2026-12-11');
    expect(findDate('vou ter que ver', today)).toBeNull();
    expect(findDate('reunião de segunda', today)).toBeNull();
    expect(findDate('seg', today, true)).toBe('2026-12-07');
    expect(findDate('baixa', today, true)).toBeNull();
  });

  it('gives the ISO week around today', () => {
    const { start, end } = weekOf(today);
    expect([isoDay(start), isoDay(end)]).toEqual(['2026-11-30', '2026-12-06']);
  });
});

describe('merge and names', () => {
  it('adds only new model proposals', () => {
    const local = extract('- [ ] Ligar para o banco', today);
    const merged = merge(local, {
      activities: [
        { title: 'ligar para o banco', owner: null, due: null, context: null },
        { title: 'Enviar o relatório', owner: 'Ana', due: '2026-12-09', context: 'Diretoria' },
      ],
      people: ['Ana', 'Bruno Lima'],
    });
    expect(merged.activities.map((a) => [a.title, a.origin])).toEqual([
      ['Ligar para o banco', 'local'],
      ['Enviar o relatório', 'model'],
    ]);
    expect(merged.people).toEqual(['Ana', 'Bruno Lima']);
  });

  it('splits owner lists', () => {
    expect(splitNames('Alexandre, Mario e Pedro (thread)')).toEqual([
      'Alexandre',
      'Mario',
      'Pedro',
    ]);
    expect(splitNames('todos, eu')).toEqual([]);
  });
});
