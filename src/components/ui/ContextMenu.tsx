import { createPortal } from 'react-dom';
import {
  Fragment,
  createContext,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
  type ReactNode,
  type MouseEvent,
} from 'react';
import * as Menu from '@radix-ui/react-context-menu';
import { ChevronRight, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { isMac, pressEscape, useEscapeLayer } from '../../lib/shortcuts';
import './contextMenu.css';

export type ContextAction = {
  id: string;
  label: string;
  run?: () => unknown | Promise<unknown>;
  disabled?: boolean;
  danger?: boolean;
  children?: ContextAction[];
};
export type ContextInvocation = { target: Element; point: { x: number; y: number } };
type Actions = (context: ContextInvocation) => ContextAction[];
type Registry = Map<string, { current: Actions }>;
const RegistryContext = createContext<Registry | null>(null);

/** Attach to an existing DOM element. No wrapper, selection change or primary click. */
export function useContextActions(actions: Actions) {
  const registry = useContext(RegistryContext);
  const id = useId();
  const latest = useRef(actions);
  latest.current = actions;
  useEffect(() => {
    registry?.set(id, latest);
    return () => {
      registry?.delete(id);
    };
  }, [id, registry]);
  return { 'data-context-target': id };
}

export const copyContextText = (value: string) => navigator.clipboard.writeText(value);

export function keepNativeContext(target: Element, point?: { x: number; y: number }) {
  if (
    target.closest(
      'input:not([type="checkbox"]):not([type="radio"]):not([type="range"]):not([type="color"]):not([type="button"]):not([type="submit"]):not([type="reset"]):not([type="file"]):not([type="image"]):not([type="hidden"]), textarea, [contenteditable="true"], [contenteditable=""], audio, video, a[href]'
    )
  )
    return true;
  const selection = window.getSelection();
  if (!selection || selection.isCollapsed || !selection.rangeCount) return false;
  const range = selection.getRangeAt(0);
  if (!range.intersectsNode(target)) return false;
  const rectangles = range.getClientRects?.();
  if (point && (point.x || point.y) && rectangles?.length)
    return [...rectangles].some(
      (rect) =>
        point.x >= rect.left &&
        point.x <= rect.right &&
        point.y >= rect.top &&
        point.y <= rect.bottom
    );
  return true;
}

/** A Ctrl-click on macOS is a secondary gesture even though its button is zero. */
export function isPrimaryPress(event: { button: number; ctrlKey: boolean }) {
  return event.button === 0 && !(event.ctrlKey && isMac());
}

export function ContextMenuProvider({ children }: { children: ReactNode }) {
  const { t } = useTranslation();
  const [registry] = useState<Registry>(() => new Map());
  const [open, setOpen] = useState(false);
  const [actions, setActions] = useState<ContextAction[]>([]);
  const [container, setContainer] = useState<HTMLElement | null>(null);
  const [failed, setFailed] = useState(false);
  const invocation = useRef<{ id: string; context: ContextInvocation; opener: HTMLElement } | null>(
    null
  );
  const selected = useRef(false);
  useEscapeLayer(open, () => setOpen(false), { modal: true, scope: 'context-menu' });

  useEffect(() => {
    if (!container) return;
    const owner = container;
    const detached = () => {
      if (!owner.isConnected) setContainer((current) => (current === owner ? null : current));
    };
    detached();
    // Radix Presence may remove its portal after this provider's layout phase.
    const observer = new MutationObserver(detached);
    observer.observe(document.body, { childList: true, subtree: true });
    return () => observer.disconnect();
  }, [container]);

  function prepare(event: MouseEvent<HTMLDivElement>) {
    if (!(event.target instanceof Element)) return;
    const target = event.target;
    if (keepNativeContext(target, { x: event.clientX, y: event.clientY })) {
      // Stop Radix's trigger while leaving the browser's editing/media menu intact.
      event.stopPropagation();
      setOpen(false);
      return;
    }
    if (
      target.closest(
        '[role="menu"], [data-select-popup], .bn-toolbar, .bn-side-menu, .bn-suggestion-menu'
      )
    ) {
      event.preventDefault();
      return;
    }
    const owner = target.closest<HTMLElement>('[data-context-target]');
    const id = owner?.dataset.contextTarget;
    const context = { target, point: { x: event.clientX, y: event.clientY } };
    const next = id ? (registry.get(id)?.current(context) ?? []) : [];
    if (!id || !next.length) {
      event.preventDefault(); // Suppress WebView Reload/Back on non-editable app surfaces.
      setOpen(false);
      return;
    }
    if (!event.clientX && !event.clientY) {
      // Keyboard contextmenu events may have no pointer coordinates.
      event.preventDefault();
      const rect = (
        document.activeElement instanceof HTMLElement ? document.activeElement : owner!
      ).getBoundingClientRect();
      queueMicrotask(() =>
        target.dispatchEvent(
          new globalThis.MouseEvent('contextmenu', {
            bubbles: true,
            cancelable: true,
            clientX: Math.max(1, rect.left),
            clientY: Math.max(1, rect.bottom),
            button: 2,
          })
        )
      );
      return;
    }
    selected.current = false;
    invocation.current = {
      id,
      context,
      opener: target.closest<HTMLElement>('button, [tabindex], [role="button"]') ?? owner!,
    };
    setContainer(target.closest<HTMLElement>('[role="dialog"]'));
    setActions([
      ...next.filter((action) => !action.danger),
      ...next.filter((action) => action.danger),
    ]);
  }

  function execute(id: string) {
    const current = invocation.current;
    if (!current || !current.context.target.isConnected) return;
    const find = (items: ContextAction[]): ContextAction | undefined => {
      for (const item of items) {
        if (item.id === id) return item;
        const nested = item.children && find(item.children);
        if (nested) return nested;
      }
    };
    // Resolve again: an object may disappear or become busy while the menu is open.
    const action = find(registry.get(current.id)?.current(current.context) ?? []);
    if (!action || action.disabled || !action.run) return;
    selected.current = true;
    setFailed(false);
    void Promise.resolve()
      .then(action.run)
      .catch(() => setFailed(true));
  }

  function items(list: ContextAction[]): ReactNode {
    return list.map((action, index) => (
      <Fragment key={action.id}>
        {action.danger && index > 0 && !list[index - 1].danger && (
          <Menu.Separator className="cx-context-separator" />
        )}
        {action.children ? (
          <Menu.Sub>
            <Menu.SubTrigger className="cx-context-item" disabled={action.disabled}>
              <span>{action.label}</span>
              <ChevronRight size={14} aria-hidden="true" />
            </Menu.SubTrigger>
            <Menu.Portal container={container ?? undefined}>
              <Menu.SubContent
                className="cx-context-menu"
                sideOffset={4}
                collisionPadding={8}
                onContextMenu={(event) => event.preventDefault()}
              >
                {items(action.children)}
              </Menu.SubContent>
            </Menu.Portal>
          </Menu.Sub>
        ) : (
          <Menu.Item
            className="cx-context-item"
            data-danger={action.danger || undefined}
            disabled={action.disabled}
            onSelect={() => execute(action.id)}
          >
            {action.label}
          </Menu.Item>
        )}
      </Fragment>
    ));
  }

  return (
    <RegistryContext.Provider value={registry}>
      <Menu.Root open={open} modal={false} onOpenChange={setOpen}>
        <Menu.Trigger asChild>
          <div className="contents" onContextMenuCapture={prepare}>
            {children}
          </div>
        </Menu.Trigger>
        <Menu.Portal container={container ?? undefined}>
          <Menu.Content
            onContextMenu={(event) => event.preventDefault()}
            className="cx-context-menu"
            collisionPadding={8}
            onEscapeKeyDown={(event) => {
              event.preventDefault();
              pressEscape(event);
            }}
            onCloseAutoFocus={(event) => {
              event.preventDefault();
              if (!selected.current && invocation.current?.opener.isConnected)
                invocation.current.opener.focus({ preventScroll: true });
            }}
          >
            {items(actions)}
          </Menu.Content>
        </Menu.Portal>
      </Menu.Root>
      {failed &&
        createPortal(
          <div role="alert" className="cx-context-error">
            {t('contextMenu.failed')}
            <button
              type="button"
              onClick={() => setFailed(false)}
              aria-label={t('contextMenu.dismiss')}
            >
              <X size={14} />
            </button>
          </div>,
          container?.isConnected ? container : document.body
        )}
    </RegistryContext.Provider>
  );
}
