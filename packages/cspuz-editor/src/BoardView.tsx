import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { PointerEvent } from "react";
import { useTranslation } from "react-i18next";
import { renderBoardItems } from "puzzle-board";
import type { BoardItem } from "puzzle-board";
import {
  applyPointerStroke,
  edgeNeighbor,
  extendPath,
  inside,
  isClick,
  steps,
} from "./editor.ts";
import type { Cell, Direction, Mode, Puzzle, Size, Stroke } from "./editor.ts";

const unitSize = 60;
const arrowKeys: Record<string, Direction> = {
  ArrowUp: "up",
  ArrowRight: "right",
  ArrowDown: "down",
  ArrowLeft: "left",
};

type Drag = Stroke & { pointerId: number; origin: Cell };

function canHandleKey(event: KeyboardEvent) {
  if (event.defaultPrevented || event.isComposing || event.altKey) return false;
  if (document.querySelector('dialog[open], .menu [aria-expanded="true"]'))
    return false;

  const { target, key } = event;
  if (!(target instanceof HTMLElement)) return true;
  if (target.matches('input[type="checkbox"]'))
    return key !== " " && key !== "Enter";
  if (target.isContentEditable || target.matches("input, textarea, select"))
    return false;
  if (key === " " || key === "Enter")
    return !target.closest("button, a[href], summary, [role=button]");
  return true;
}

function point(event: PointerEvent<SVGSVGElement>, size: Size) {
  const rect = event.currentTarget.getBoundingClientRect();
  return {
    x: ((event.clientX - rect.left) * size.width) / rect.width,
    y: ((event.clientY - rect.top) * size.height) / rect.height,
  };
}

function cellAt(p: Cell) {
  return { x: Math.floor(p.x), y: Math.floor(p.y) };
}

function move(drag: Drag, p: Cell, size: Size): Drag {
  const dx = p.x - drag.origin.x;
  const dy = p.y - drag.origin.y;
  // Small movements across a grid line should still count as an edge click.
  if (drag.edgeNeighbor && drag.path.length === 1 && Math.hypot(dx, dy) < 0.1)
    return drag;
  let direction: Direction | undefined;
  if (Math.max(Math.abs(dx), Math.abs(dy)) > 0.25) {
    direction =
      Math.abs(dx) > Math.abs(dy)
        ? dx > 0
          ? "right"
          : "left"
        : dy > 0
          ? "down"
          : "up";
  }
  const cell = cellAt(p);
  const last = drag.path[drag.path.length - 1];
  if (inside(size, cell) && (last.x !== cell.x || last.y !== cell.y)) {
    return { ...drag, direction, path: extendPath(drag.path, cell) };
  }
  return direction === drag.direction ? drag : { ...drag, direction };
}

type Props<S extends Size, T extends string> = {
  puzzle: Puzzle<S, T>;
  state: S;
  scale: number;
  mode: Mode;
  tool: T;
  cursor: Cell;
  solverItems?: BoardItem[];
  onEdit: (state: S, cursor: Cell) => void;
  onUndo: () => void;
  onRedo: () => void;
};

export function BoardView<S extends Size, T extends string>({
  puzzle,
  state,
  scale,
  mode,
  tool,
  cursor,
  solverItems,
  onEdit,
  onUndo,
  onRedo,
}: Props<S, T>) {
  const { t } = useTranslation();
  const [drag, setDrag] = useState<Drag>();
  const selection = useRef<SVGRectElement>(null);

  useLayoutEffect(() => {
    selection.current?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [cursor.x, cursor.y, scale]);

  function start(event: PointerEvent<SVGSVGElement>) {
    if (drag || !event.isPrimary || (event.button !== 0 && event.button !== 2))
      return;
    const origin = point(event, state);
    const cell = cellAt(origin);
    if (!inside(state, cell)) return;
    event.preventDefault();
    event.currentTarget.focus({ preventScroll: true });
    event.currentTarget.setPointerCapture(event.pointerId);
    setDrag({
      origin,
      path: [cell],
      edgeNeighbor: mode === "answer" ? edgeNeighbor(state, origin) : undefined,
      pointerId: event.pointerId,
      rightButton: event.button === 2,
    });
  }

  function finish(event: PointerEvent<SVGSVGElement>) {
    if (!drag || drag.pointerId !== event.pointerId) return;
    const stroke = move(drag, point(event, state), state);
    const result = applyPointerStroke(
      puzzle,
      state,
      mode,
      tool,
      cursor,
      stroke,
    );
    setDrag(undefined);
    onEdit(result.state, result.cursor);
  }

  function keyDown(event: KeyboardEvent) {
    if (drag || !canHandleKey(event)) return;
    const { key } = event;
    const direction = arrowKeys[key];
    const modified = event.ctrlKey || event.metaKey;
    const cross =
      mode === "answer" && event.shiftKey && modified && !!direction;
    if (modified && !cross) {
      const shortcut = key.toLowerCase();
      if (shortcut !== "z" && shortcut !== "y") return;
      event.preventDefault();
      if (event.shiftKey || shortcut === "y") onRedo();
      else onUndo();
      return;
    }

    if (direction) {
      const step = steps[direction];
      const cell = { x: cursor.x + step.x, y: cursor.y + step.y };
      if (!event.shiftKey) {
        if (inside(state, cell)) onEdit(state, cell);
      } else if (mode === "problem" || inside(state, cell)) {
        const path = mode === "problem" ? [cursor] : [cursor, cell];
        const result = puzzle.stroke(state, mode, puzzle.tools[mode][0].id, {
          path,
          direction,
          rightButton: cross,
        });
        onEdit(result.state, result.cursor);
      }
    } else if (["Backspace", "Delete", " ", "Enter"].includes(key)) {
      const erase = key === "Backspace" || key === "Delete";
      const result = puzzle.stroke(state, mode, tool, {
        path: [cursor],
        erase,
      });
      onEdit(result.state, result.cursor);
    } else {
      const next = puzzle.input(state, mode, cursor, key.toLowerCase());
      if (next === state) return;
      onEdit(next, cursor);
    }
    event.preventDefault();
  }

  useEffect(() => {
    window.addEventListener("keydown", keyDown);
    return () => window.removeEventListener("keydown", keyDown);
  });

  // Preview a gesture from the original state. Only pointer-up commits history.
  const preview =
    drag && !isClick(mode, drag)
      ? puzzle.stroke(state, mode, tool, drag)
      : null;
  const selected = preview?.cursor ?? drag?.path[0] ?? cursor;
  const board = puzzle.board(preview?.state ?? state, mode);
  const display =
    solverItems && !preview
      ? { ...board, data: [...solverItems, ...board.data] }
      : board;
  const { component, svgWidth, svgHeight } = renderBoardItems([display], {
    unitSize,
    margin: 0,
  });

  return (
    <svg
      className="board"
      tabIndex={0}
      role="application"
      aria-label={t("ui.board", {
        name: t(puzzle.name),
        row: selected.y + 1,
        column: selected.x + 1,
      })}
      width={svgWidth * scale}
      height={svgHeight * scale}
      viewBox={`0 0 ${svgWidth} ${svgHeight}`}
      onPointerDown={start}
      onPointerMove={(event) => {
        if (drag?.pointerId !== event.pointerId) return;
        const p = point(event, state);
        setDrag((previous) => previous && move(previous, p, state));
      }}
      onPointerUp={finish}
      onPointerCancel={() => setDrag(undefined)}
      onLostPointerCapture={() => setDrag(undefined)}
      onContextMenu={(event) => event.preventDefault()}
    >
      {component}
      <rect
        ref={selection}
        className="selection"
        x={selected.x * unitSize + 3}
        y={selected.y * unitSize + 3}
        width={unitSize - 6}
        height={unitSize - 6}
        rx="2"
      />
    </svg>
  );
}
