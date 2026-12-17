import { useContextActions, isPrimaryPress } from '../ui/ContextMenu';
import {
  createContext,
  useContext,
  type ComponentProps,
  type MouseEvent,
  type ReactNode,
} from 'react';
import { Copy, Minus, Square, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useWindowChrome } from './useWindowChrome';

type ChromeState = ReturnType<typeof useWindowChrome>;
export const ChromeContext = createContext<ChromeState | null>(null);

/** One native subscription shared by the title bar, controls and frame. */
export function WindowChromeProvider({ children }: { children: ReactNode }) {
  const state = useWindowChrome();
  return <ChromeContext.Provider value={state}>{children}</ChromeContext.Provider>;
}

export function WindowDragRegion(props: ComponentProps<'div'>) {
  const state = useContext(ChromeContext);
  const { t } = useTranslation();
  const context = useContextActions(() =>
    state?.native
      ? [
          {
            id: 'window:minimize',
            label: t('windowChrome.minimize'),
            run: () => state.run('minimize'),
          },
          {
            id: 'window:maximize',
            label: t(state.maximized ? 'windowChrome.restore' : 'windowChrome.maximize'),
            run: () => state.run('toggleMaximize'),
          },
          { id: 'window:close', label: t('windowChrome.close'), run: () => state.run('close') },
        ]
      : []
  );
  return <div {...props} {...context} onMouseDown={useWindowDrag(true)} />;
}

function useWindowDrag(blankOnly = false) {
  const state = useContext(ChromeContext);
  if (!state?.native) return undefined;
  return (event: MouseEvent<HTMLElement>) => {
    if (!isPrimaryPress(event) || event.defaultPrevented) return;
    const target = event.target;
    if (!(target instanceof Element) || !event.currentTarget.contains(target)) return;
    if (blankOnly && target !== event.currentTarget) return;
    if (
      target.closest(
        'button, a, input, textarea, select, label, [contenteditable], [role="button"], [role="menu"], [data-no-drag]'
      )
    )
      return;
    event.preventDefault();
    event.stopPropagation();
    event.nativeEvent.stopImmediatePropagation();
    // Native dragging may consume mouseup. Use Tauri's mousedown click count.
    if (event.detail === 1) void state.run('startDragging');
    else if (event.detail === 2) void state.run('toggleMaximize');
  };
}

export function WindowTitleBar(props: ComponentProps<'header'>) {
  return <header {...props} onMouseDown={useWindowDrag()} />;
}

/** Standalone callers get a provider; AppShell shares its existing provider. */
export function WindowChrome({ children }: { children?: ReactNode }) {
  const state = useContext(ChromeContext);
  const { t } = useTranslation();
  if (!state)
    return (
      <WindowChromeProvider>
        <WindowChrome>{children}</WindowChrome>
      </WindowChromeProvider>
    );
  const { native, maximized, failed, run, retry } = state;
  return (
    <>
      <WindowDragRegion
        data-testid="window-drag-region"
        className="self-stretch flex-1 min-w-4 select-none"
      />
      {children}
      {native && (
        <div className="flex items-center self-stretch shrink-0 ml-1">
          {failed && (
            <span role="alert" className="text-xs text-destructive px-2 max-w-48">
              {t('windowChrome.failed')}
              <button
                type="button"
                onClick={() => void retry()}
                className="ml-1 underline focus-visible:outline focus-visible:outline-ring"
              >
                {t('windowChrome.retry')}
              </button>
            </span>
          )}
          {(
            [
              ['minimize', Minus, 'minimize'],
              ['toggleMaximize', maximized ? Copy : Square, maximized ? 'restore' : 'maximize'],
              ['close', X, 'close'],
            ] as const
          ).map(([action, Icon, label]) => (
            <button
              key={action}
              type="button"
              aria-label={t(`windowChrome.${label}`)}
              title={t(`windowChrome.${label}`)}
              onClick={() => void run(action)}
              className={`h-full w-10 flex items-center justify-center text-muted-foreground focus-visible:outline focus-visible:outline-2 focus-visible:outline-ring focus-visible:-outline-offset-2 ${action === 'close' ? 'hover:bg-destructive hover:text-white' : 'hover:bg-secondary hover:text-foreground'}`}
            >
              <Icon size={14} aria-hidden="true" />
            </button>
          ))}
        </div>
      )}
    </>
  );
}
