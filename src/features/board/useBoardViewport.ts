import { useCallback, useLayoutEffect, useRef, useState } from 'react';
import type { ReactFlowInstance } from '@xyflow/react';
import type { BoardItem } from './model';

// Leave the top tools and bottom zoom controls clear when fitting a board.
export const boardFit = { maxZoom: 1, padding: { x: '28px', y: '72px' } } as const;

type Viewport = Pick<ReactFlowInstance, 'setViewport' | 'screenToFlowPosition'> &
  Partial<Pick<ReactFlowInstance, 'fitView' | 'zoomTo' | 'getViewport'>>;
/** Center explicit item opens using rendered canvas bounds, including panel composition. */
export function useBoardViewport(ready: boolean, panelId: string | null) {
  const canvas = useRef<HTMLDivElement>(null);
  const editor = useRef<HTMLElement>(null);
  const [editorSide, setEditorSide] = useState<'right' | 'left'>('right');
  const flow = useRef<Viewport | null>(null);
  const target = useRef<BoardItem | null>(null);
  const [request, setRequest] = useState(0);
  const center = useCallback(() => {
    const bounds = canvas.current?.getBoundingClientRect();
    const item = target.current;
    if (!bounds?.width || !bounds.height || !item || !flow.current) return;
    // An outline selection deliberately centers in the space beside the editor.
    const panel = editor.current?.getBoundingClientRect();
    const width =
      panel && !editor.current?.hasAttribute('data-expanded')
        ? Math.max(panel.left - bounds.left, bounds.right - panel.right)
        : bounds.width;
    const zoom = Math.min(
      1,
      Math.max(0.1, (width - 48) / item.width),
      Math.max(0.1, (bounds.height - 48) / item.height)
    );
    // setCenter reads ReactFlow's asynchronously updated dimensions. setViewport
    // uses the actual rendered bounds directly, without waiting for its observer.
    void flow.current.setViewport(
      {
        x: width / 2 - (item.x + item.width / 2) * zoom,
        y: bounds.height / 2 - (item.y + item.height / 2) * zoom,
        zoom,
      },
      { duration: 0 }
    );
  }, []);
  useLayoutEffect(() => {
    if (!ready || !canvas.current) return;
    // Prefer the right, then try the left. Only pan when neither side fits.
    // Do this once on selection, never in response to manual pan or zoom.
    const panel = editor.current?.getBoundingClientRect();
    const node =
      panelId &&
      canvas.current.querySelector(`.react-flow__node[data-id="${CSS.escape(panelId)}"]`);
    if (target.current || !panel || !node || editor.current?.hasAttribute('data-expanded')) {
      setEditorSide('right');
    } else {
      const board = canvas.current.getBoundingClientRect();
      const card = node.getBoundingClientRect();
      const inset = Math.min(panel.left - board.left, board.right - panel.right);
      const needed = panel.width + inset + 12;
      const left = card.left - board.left;
      const right = board.right - card.right;
      const useLeft = right < needed && left > right;
      setEditorSide(useLeft ? 'left' : 'right');
      const offset = needed - Math.max(left, right);
      const current = flow.current?.getViewport?.();
      if (current && offset > 0 && card.width + needed <= board.width) {
        void flow.current?.setViewport({ ...current, x: current.x + (useLeft ? offset : -offset) });
      }
    }
    center();
    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(center);
    observer.observe(canvas.current);
    return () => observer.disconnect();
  }, [ready, panelId, request, center]);
  return {
    canvas,
    editor,
    editorSide,
    fitAll() {
      target.current = null;
      return flow.current?.fitView?.({ ...boardFit, duration: 200 });
    },
    resetZoom() {
      target.current = null;
      return flow.current?.zoomTo?.(1, { duration: 120 });
    },
    screenPosition(point: { x: number; y: number }) {
      return flow.current?.screenToFlowPosition(point);
    },
    creationPosition(width: number, height: number) {
      const bounds = canvas.current?.getBoundingClientRect();
      if (!bounds || !flow.current?.screenToFlowPosition) return { x: 80, y: 100 };
      const center = flow.current.screenToFlowPosition({
        x: bounds.left + bounds.width / 2,
        y: bounds.top + bounds.height / 2,
      });
      return { x: center.x - width / 2, y: center.y - height / 2 };
    },
    initialize(instance: Viewport) {
      flow.current = instance;
      center();
    },
    release() {
      target.current = null;
    },
    focus(item: BoardItem) {
      target.current = item;
      setRequest((previous) => previous + 1);
    },
  };
}
