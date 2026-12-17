import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { SearchBar } from '../components/AppShell/SearchBar';
import { expect, it, vi } from 'vitest';
import { RootLayout } from './__root';
import { useCalendarHome } from '../features/meetingsHub/calendarHomeModel';
const mocks = vi.hoisted(() => ({
  navigate: vi.fn(),
  loadNotes: vi.fn().mockResolvedValue(undefined),
  newNote: vi.fn(),
  toggle: vi.fn(),
  invoke: vi.fn(),
  start: vi.fn(),
  toggleCapture: vi.fn(),
  handler: undefined as undefined | ((event: { payload: { route: string } }) => Promise<void>),
}));
vi.mock('@tanstack/react-router', () => ({
  Outlet: () => null,
  useNavigate: () => mocks.navigate,
}));
vi.mock('react-i18next', () => ({ useTranslation: () => ({ t: (key: string) => key }) }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: mocks.invoke, isTauri: () => false }));
vi.mock('../features/meetings/library', () => ({ library: { start: mocks.start } }));
vi.mock('../features/shell/CommandPalette', () => ({
  CommandPalette: ({ open }: { open: boolean }) => (open ? <div role="dialog">palette</div> : null),
}));
vi.mock('../components/Shell/Shell', () => ({
  Shell: ({ children }: { children: React.ReactNode }) => <>{children}</>,
}));
vi.mock('../features/capture/CaptureController', () => ({ CaptureController: () => null }));
vi.mock('../features/capture/captureActions', () => ({ toggleCapture: mocks.toggleCapture }));
vi.mock('../lib/store', () => ({
  useAppStore: (select: (state: unknown) => unknown) => select(mocks),
}));
vi.mock('../lib/theme', () => ({
  followThemePreference: () => () => {},
  getThemePreference: () => 'system',
  THEME_PREF_EVENT: 'theme-preference',
}));
vi.mock('../lib/bindings', () => ({
  events: {
    navigate: {
      listen: async (handler: typeof mocks.handler) => {
        mocks.handler = handler;
        return () => {};
      },
    },
  },
}));
it('toggles capture through the single controller from the desktop shortcut', async () => {
  render(<RootLayout />);
  await waitFor(() => expect(mocks.handler).toBeTypeOf('function'));
  await act(async () => {
    await mocks.handler!({ payload: { route: 'toggle-recording' } });
  });
  // Spec 0096 P1: the shortcut starts or stops through captureActions, never library directly.
  expect(mocks.toggleCapture).toHaveBeenCalledOnce();
  expect(mocks.toggleCapture.mock.calls[0][0]).toMatch(/^shell\.record\.quickTitle /);
  expect(mocks.start).not.toHaveBeenCalled();
  expect(mocks.invoke).not.toHaveBeenCalledWith('library_start', expect.anything());
  expect(mocks.navigate).not.toHaveBeenCalled();
});
it("the agenda and meetings chords open different views: today's day view and the remembered one", async () => {
  mocks.navigate.mockClear();
  useCalendarHome.getState().setAnchor(new Date(2020, 0, 1));
  render(<RootLayout />);
  await waitFor(() => expect(mocks.handler).toBeTypeOf('function'));
  await act(async () => {
    await mocks.handler!({ payload: { route: 'agenda' } });
    await mocks.handler!({ payload: { route: 'meetings' } });
  });
  expect(mocks.navigate.mock.calls).toEqual([
    [{ to: '/meetings', search: { view: 'day', days: 1 } }],
    [{ to: '/meetings' }],
  ]);
  expect(useCalendarHome.getState().anchor).toBeNull();
});
it('returns to Hoje when asked to open the map, without starting capture', async () => {
  mocks.navigate.mockClear();
  render(<RootLayout />);
  await act(async () => {
    window.dispatchEvent(new Event('coxinha:open-map'));
  });
  expect(mocks.navigate).toHaveBeenCalledWith({ to: '/' });
  expect(mocks.start).not.toHaveBeenCalled();
});
it('opens the week step when Hoje or Ajustes ask for it (spec 0138)', async () => {
  mocks.navigate.mockClear();
  render(<RootLayout />);
  await act(async () => {
    window.dispatchEvent(new Event('coxinha:open-week'));
  });
  expect(mocks.navigate).toHaveBeenCalledWith({ to: '/week' });
});
it('opens one search palette from Ctrl+K, Cmd+K and the shell search bar (spec 0122)', async () => {
  render(
    <>
      <SearchBar />
      <RootLayout />
    </>
  );
  expect(screen.queryByRole('dialog')).toBeNull();
  fireEvent.keyDown(window, { key: 'k', ctrlKey: true });
  expect(screen.getByRole('dialog')).toBeInTheDocument();
  fireEvent.keyDown(window, { key: 'K', metaKey: true });
  expect(screen.queryByRole('dialog')).toBeNull();
  fireEvent.keyDown(window, { key: 'k' });
  expect(screen.queryByRole('dialog')).toBeNull();
  fireEvent.click(screen.getByRole('button', { name: 'search.bar' }));
  expect(screen.getByRole('dialog')).toBeInTheDocument();
});
