import { useContextActions } from '../ui/ContextMenu';
import { useLayoutEffect, useRef } from 'react';
import { useNavigate, useRouterState } from '@tanstack/react-router';
import {
  CalendarDays,
  LayoutGrid,
  Mic,
  Search,
  Settings,
  Square,
  Sun,
  Users,
  type LucideIcon,
} from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { toggleCapture } from '../../features/capture/captureActions';
import { useCaptureStore } from '../../features/capture/captureStore';
import { formatChord, shortcutAria, shortcutHint, useSystemChord } from '../../lib/shortcuts';
import { prepareRouteTransition, setZoomOrigin, type TransitionKind } from '../../lib/motion';
import { openSearch } from '../AppShell/SearchBar';
import { useAppearanceLayout } from '../../lib/appearance/useAppearanceLayout';
import './nav-rail.css';

export type NavArea = 'hoje' | 'meetings' | 'workspace' | 'people' | 'settings';

const AREA_PATH: Record<NavArea, string> = {
  hoje: '/',
  meetings: '/meetings',
  workspace: '/workspace',
  people: '/people',
  settings: '/settings',
};

/** Which rail item a path belongs to, including legacy paths that redirect. */
export function areaForPath(path: string): NavArea | null {
  if (path === '/' || path === '') return 'hoje';
  const first = path.split('/')[1];
  if (['meetings', 'sessions', 'calendar', 'agenda'].includes(first)) return 'meetings';
  if (['workspace', 'notes'].includes(first)) return 'workspace';
  if (first === 'people') return 'people';
  if (first === 'settings') return 'settings';
  return null;
}

/** Hoje sits "above" the Workspace: going between them zooms; the rest rises. */
export function transitionFor(from: NavArea | null, to: NavArea): TransitionKind {
  if (from === 'hoje' && to === 'workspace') return 'zoom';
  if (from === 'workspace' && to === 'hoje') return 'zoomout';
  return 'nav';
}

export function quickCaptureTitle(prefix: string, now = new Date()) {
  const time = now.toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' });
  return `${prefix} ${time}`;
}

export function NavRail() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const path = useRouterState({ select: (s) => s.location.pathname });
  const current = areaForPath(path);
  const live = useCaptureStore((s) => !!s.status?.active);
  const recordChord = useSystemChord('toggle_recording');
  const busy = useCaptureStore((s) => s.busy !== null);
  const layout = useAppearanceLayout();
  const indicator = useRef<HTMLSpanElement>(null);
  const items = useRef<Partial<Record<NavArea, HTMLButtonElement | null>>>({});

  useLayoutEffect(() => {
    const el = indicator.current;
    const target = current ? items.current[current] : null;
    if (!el) return;
    if (!target) {
      el.style.opacity = '0';
      return;
    }
    const first = el.style.opacity !== '1';
    if (first) el.style.transition = 'none';
    el.style.opacity = '1';
    const align = () => {
      el.style.transform = `translateY(${target.offsetTop}px)`;
    };
    align();
    if (first) {
      void el.offsetWidth;
      el.style.transition = '';
    }
    // Settings follows the bottom of the rail, even without a route change.
    if (current !== 'settings' || !el.parentElement || typeof ResizeObserver === 'undefined')
      return;
    const observer = new ResizeObserver(align);
    observer.observe(el.parentElement);
    return () => observer.disconnect();
  }, [current, layout]);

  const go = (area: NavArea) => {
    if (area === current) return;
    const kind = transitionFor(current, area);
    if (kind === 'zoom') setZoomOrigin(document.querySelector('[data-workspace-preview]'));
    void navigate({ to: AREA_PATH[area], viewTransition: prepareRouteTransition(kind) });
  };

  const context = useContextActions(({ target }) => {
    const button = target.closest<HTMLButtonElement>('button');
    if (!button) return [];
    return [
      {
        id: 'navigation:open',
        label: button.getAttribute('aria-label') ?? button.textContent ?? t('contextMenu.open'),
        disabled: button.disabled,
        run: () => button.click(),
      },
    ];
  });
  const item = (area: NavArea, Icon: LucideIcon, label: string) => (
    <button
      type="button"
      ref={(el) => {
        items.current[area] = el;
      }}
      className="cx-nav-item"
      aria-label={label}
      aria-current={current === area ? 'page' : undefined}
      onClick={() => go(area)}
    >
      <Icon size={20} aria-hidden="true" />
    </button>
  );

  return (
    <nav {...context} className="cx-nav" aria-label={t('a11y.mainNavigation')}>
      <span ref={indicator} className="cx-nav-indicator" aria-hidden="true" />
      {item('hoje', Sun, t('shell.nav.hoje'))}
      {item('meetings', CalendarDays, t('shell.nav.meetings'))}
      {item('workspace', LayoutGrid, t('shell.nav.workspace'))}
      {item('people', Users, t('shell.nav.people'))}
      <button
        type="button"
        className="cx-nav-item"
        onClick={openSearch}
        aria-label={t('shell.nav.search')}
        aria-keyshortcuts={shortcutAria('app.palette')}
        data-hint={`${t('shell.nav.search')} (${shortcutHint('app.palette')})`}
        aria-haspopup="dialog"
      >
        <Search size={20} aria-hidden="true" />
      </button>
      <span className="cx-nav-spacer" />
      <button
        type="button"
        className="cx-nav-item cx-rec-button"
        aria-pressed={live}
        disabled={busy}
        aria-label={t(live ? 'shell.record.stop' : 'shell.record.start')}
        data-hint={
          live
            ? t('shell.record.stop')
            : t('shell.record.startHint', { keys: formatChord(recordChord) })
        }
        onClick={() => void toggleCapture(quickCaptureTitle(t('shell.record.quickTitle')))}
      >
        {live ? (
          <Square size={16} fill="currentColor" aria-hidden="true" />
        ) : (
          <Mic size={20} aria-hidden="true" />
        )}
      </button>
      {item('settings', Settings, t('shell.nav.settings'))}
    </nav>
  );
}
