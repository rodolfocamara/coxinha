import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import i18n from '../../lib/i18n';
import { initialCaptureState, useCaptureStore } from '../../features/capture/captureStore';
import { toggleCapture } from '../../features/capture/captureActions';
import { openSearch } from '../AppShell/SearchBar';
import { NavRail } from './NavRail';

const navigate = vi.fn();
let path: string;
vi.mock('@tanstack/react-router', () => ({
  useNavigate: () => navigate,
  useRouterState: () => path,
}));
vi.mock('../AppShell/SearchBar', () => ({ openSearch: vi.fn() }));
vi.mock('../../features/capture/captureActions', () => ({ toggleCapture: vi.fn() }));

beforeEach(async () => {
  path = '/workspace/example';
  await i18n.changeLanguage('en');
  useCaptureStore.setState(initialCaptureState);
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

it('keeps icon buttons named and ordered, including the current nested route', () => {
  render(<NavRail />);
  const buttons = screen.getAllByRole('button');
  expect(buttons.map((button) => button.getAttribute('aria-label'))).toEqual([
    'Today',
    'Meetings',
    'Workspace',
    'People',
    'Search',
    'Record now',
    'Settings',
  ]);
  expect(buttons.every((button) => !button.textContent)).toBe(true);
  expect(screen.getByRole('button', { current: 'page' })).toBe(buttons[2]);
  fireEvent.click(screen.getByRole('button', { name: 'Search' }));
  expect(openSearch).toHaveBeenCalledOnce();
  fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
  expect(navigate).toHaveBeenCalledWith(expect.objectContaining({ to: '/settings' }));
  expect(toggleCapture).not.toHaveBeenCalled();
});

it('names the live action in the current language and keeps it disabled while busy', async () => {
  await i18n.changeLanguage('pt-BR');
  const meter = { peak: 0, lastBlockMs: null, error: null };
  useCaptureStore.setState({
    busy: 'stop',
    status: {
      active: { meetingId: 'example', paused: false, elapsedMs: 1000, mic: meter, output: meter },
      error: null,
    },
  });
  render(<NavRail />);
  const stop = screen.getByRole('button', { name: i18n.t('shell.record.stop'), pressed: true });
  expect(stop.hasAttribute('disabled')).toBe(true);
  fireEvent.click(stop);
  expect(toggleCapture).not.toHaveBeenCalled();
});

it('tracks the bottom settings button on resize and stops observing after navigation', () => {
  path = '/settings';
  let resize: () => void;
  const disconnect = vi.fn();
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(callback: () => void) {
        resize = callback;
      }
      observe() {}
      disconnect = disconnect;
    }
  );
  const { rerender } = render(<NavRail />);
  const settings = screen.getByRole('button', { current: 'page' });
  const indicator = screen.getByRole('navigation').querySelector<HTMLElement>('.cx-nav-indicator');
  Object.defineProperty(settings, 'offsetTop', { value: 520 });
  resize!();
  expect(indicator?.style.transform).toBe('translateY(520px)');
  path = '/people';
  rerender(<NavRail />);
  expect(disconnect).toHaveBeenCalledOnce();
});
