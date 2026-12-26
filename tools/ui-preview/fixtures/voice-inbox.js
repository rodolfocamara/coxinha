// Spec 0149: unnamed voices of several synthetic recordings.
(() => {
  const f = (window.__cxFixtures = window.__cxFixtures || {});
  const now = Math.floor(new Date('2026-11-03T12:00:00Z').getTime() / 1000);
  const voice = (n, title, createdAt, minutes, days) => ({
    meetingId: `m-inbox-${n}`, title, createdAt, job: `job-inbox-${n}`, track: 'output', speaker: `speaker-${n}`,
    speechMs: minutes * 60_000, startMs: 11_000, endMs: 23_000, removeAfter: days == null ? null : now + days * 86_400,
  });
  let groups = [
    [voice(1, 'Vendor call', '2026-10-27 14:00:00', 9, 1), voice(2, 'Roadmap review', '2026-10-29 13:00:00', 21, 3), voice(3, 'Weekly planning', '2026-11-02 17:00:00', 4, 6)],
    [voice(4, 'Interview with a very long title that has to be cut before the edge of the card', '2026-10-28 12:30:00', 32, 2)],
    [voice(5, 'Platform alignment', '2026-11-02 18:00:00', 0.4, 6)],
    [voice(6, 'Quarterly review', '2026-10-12 12:00:00', 12, null)],
  ];
  const named = ({ job }) => {
    groups = groups.map((g) => g.filter((v) => v.job !== job)).filter((g) => g.length);
    return null;
  };
  const people = [{ id: 'p-rita', name: 'Rita Souza' }, { id: 'p-tiago', name: 'Tiago Prado' }];
  f.library_voice_inbox = () => ({ groups, skipped: 0, people });
  const context = f.library_participant_context;
  f.library_participant_context = (args) =>
    args.meetingId === 'm-inbox-1' ? [{ name: 'Bruno Example', email: 'bruno@example.test' }] : (context?.(args) ?? []);
  f.library_confirm_speaker = named;
  f.library_reject_speaker = named;
})();
