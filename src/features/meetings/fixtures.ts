export interface MeetingRow {
  id: string;
  title: string;
  startsAt: string;
  durationMin: number;
  participants: string[];
  summaryMd: string;
  transcriptMd: string;
  actionItemsMd: string;
  recordingPath: string | null;
}

export const __isFixture = true;

/**
 * Fixture-only meeting dataset. Matches the MeetingRow shape
 * proposed in spec 0057 so the useMeeting hook body can be rewritten
 * to hit SQLite later without touching any consumer.
 */
export const meetingFixtures: MeetingRow[] = [
  {
    id: 'it-weekly-status',
    title: 'IT Weekly Status Meeting',
    startsAt: '2026-01-15T10:00:00-03:00',
    durationMin: 45,
    participants: ['Tiago', 'Rita Souza', 'Ana Souza', 'Carla'],
    summaryMd:
      'Rita detalhou a proposta de acessos para a conta principal; decisão de consolidar fluxo ' +
      'de exceção em uma única tela no portal Atlas. Sofia assume o follow-up com jurídico.\n\n' +
      '- **Roadmap Atlas** para CRM entrar histórico e priorizar acessos automáticos\n' +
      '- **Primeira entrega em março** — Rita lidera com time de dúvidas dos usuários\n' +
      '- **Sofia prepara resumo da call anterior** — 2 pendências ainda em aberto\n' +
      '- **Release em abril** depende de validação jurídica — acesso antigo bloqueado',
    transcriptMd:
      '**Rita:** Bom dia, pessoal. Quero alinhar a proposta que mandei ontem.\n\n' +
      '**Tiago:** Peguei. Qual é o recorte que você quer atacar primeiro?\n\n' +
      '**Rita:** Foco em acessos automáticos. As equipes estão empurrando volume ' +
      'e a gente precisa consolidar — o fluxo atual passa por três sistemas.\n\n' +
      '**Ana:** A parte de histórico no CRM já tem protótipo. Posso trazer na semana que vem.',
    actionItemsMd:
      '- [ ] **Tiago** — alinha com jurídico sobre acesso antigo (até 25/abr)\n' +
      '- [ ] **Rita** — envia draft de UX pro painel de acessos (até 22/abr)\n' +
      '- [ ] **Ana** — traz protótipo do histórico no CRM (próxima reunião)',
    recordingPath: null,
  },
  {
    id: 'carla-api-contract',
    title: 'Reunião Carla — contrato da API',
    startsAt: '2026-04-21T14:00:00-03:00',
    durationMin: 14,
    participants: ['Tiago', 'Carla'],
    summaryMd:
      'Carla trouxe 3 decisões rápidas sobre contrato da API. 2 pendências atribuídas:\n\n' +
      '- Revisar cláusula de exceção (Tiago)\n' +
      '- Mapear equipes afetadas (Carla)',
    transcriptMd:
      '**Carla:** Rápido — o fornecedor fez contato sobre acessos antigos.\n\n' +
      '**Tiago:** Me manda o escopo que eu revisto. Já sei a cláusula.',
    actionItemsMd:
      '- [ ] **Tiago** — revisar cláusula de exceção\n' +
      '- [ ] **Carla** — mapear equipes afetadas',
    recordingPath: null,
  },
];

function logFixtureRead(id: string) {
  if (import.meta.env.DEV) {
    // eslint-disable-next-line no-console
    console.debug('[fixture] meetings.useMeeting', { id });
  }
}

export function useMeeting(meetingId: string): MeetingRow | null {
  logFixtureRead(meetingId);
  return meetingFixtures.find((m) => m.id === meetingId) ?? null;
}

export function useMeetingNotes(): Array<{ id: string; title: string }> {
  // For the fixture pass, the "AI meeting notes" rail list is just
  // the meetings themselves — when DB lands, this will become a
  // join against notes that contain at least one MeetingBlock.
  return meetingFixtures.map((m) => ({ id: m.id, title: m.title }));
}
