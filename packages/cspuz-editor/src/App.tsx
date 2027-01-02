import { useEffect, useRef, useState } from "react";
import type { MouseEvent, ReactNode } from "react";
import { useTranslation } from "react-i18next";
import "./i18n/configs.ts";
import { BoardView } from "./BoardView.tsx";
import { Icon } from "./Icon.tsx";
import type { Cell, Mode, Puzzle, Size } from "./editor.ts";
import { yajilin } from "./puzzles/yajilin.ts";
import { useSolver } from "./solver/useSolver.ts";

function preserveEditorFocus(event: MouseEvent) {
  if (event.button !== 0 || !(event.target instanceof Element)) return;
  if (!event.target.closest("button") || event.target.closest(".menu")) return;

  // Cancel mouse focus, keeping clicks and Tab navigation intact.
  event.preventDefault();
  // A menu still needs its blur event to close on an outside click.
  const active = document.activeElement;
  if (active instanceof HTMLElement && active.closest(".menu")) active.blur();
}

function Menu({
  label,
  compact = false,
  children,
}: {
  label: string;
  compact?: boolean;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  return (
    <div
      className="menu"
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget)) setOpen(false);
      }}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          setOpen(false);
          trigger.current?.focus();
        }
      }}
    >
      <button
        ref={trigger}
        aria-label={compact ? label : undefined}
        title={compact ? label : undefined}
        aria-expanded={open}
        onClick={(e) => {
          e.currentTarget.focus({ preventScroll: true });
          setOpen(!open);
        }}
      >
        {!compact && label}
        <Icon name="chevron" size={13} />
      </button>
      {open && (
        <div
          className="dropdown"
          onClick={(e) => {
            if (e.target instanceof Element && e.target.closest("button"))
              setOpen(false);
          }}
        >
          {children}
        </div>
      )}
    </div>
  );
}

type Snapshot<S> = { state: S; cursor: Cell; mode: Mode };

function Editor<S extends Size, T extends string>({
  puzzle,
  initial,
}: {
  puzzle: Puzzle<S, T>;
  initial: S;
}) {
  const { t, i18n } = useTranslation();
  const name = t(puzzle.name);
  useEffect(() => {
    document.documentElement.lang = i18n.language;
    document.title = `${name} | cspuz editor`;
  }, [i18n.language, name]);

  const [current, setCurrent] = useState<Snapshot<S>>({
    state: initial,
    cursor: { x: 0, y: 0 },
    mode: "problem",
  });
  const [past, setPast] = useState<Snapshot<S>[]>([]);
  const [future, setFuture] = useState<Snapshot<S>[]>([]);
  const [tools, setTools] = useState({
    problem: puzzle.tools.problem[0].id,
    answer: puzzle.tools.answer[0].id,
  });
  const [zoom, setZoom] = useState(100);
  const [includeAnswer, setIncludeAnswer] = useState(false);
  const newBoard = useRef<HTMLDialogElement>(null);
  const help = useRef<HTMLDialogElement>(null);
  const { state, cursor, mode } = current;
  const { autoSolve, solution, start, stop } = useSolver(
    puzzle.solver,
    state,
    includeAnswer,
  );
  const active = puzzle.tools[mode].find((t) => t.id === tools[mode])!;
  const solvingOnce = !autoSolve && solution.status !== "off";

  function edit(next: S, position: Cell, nextMode = mode) {
    if (state !== next) {
      setPast([...past.slice(-99), current]);
      setFuture([]);
    }
    setCurrent({ state: next, cursor: position, mode: nextMode });
  }

  function undo() {
    if (!past.length) return;
    setCurrent(past[past.length - 1]);
    setPast(past.slice(0, -1));
    setFuture([...future, current]);
  }

  function redo() {
    if (!future.length) return;
    setCurrent(future[future.length - 1]);
    setFuture(future.slice(0, -1));
    setPast([...past, current]);
  }

  function openNewBoard() {
    newBoard.current?.querySelector("form")?.reset();
    newBoard.current?.showModal();
  }

  return (
    <div className="editor">
      <header>
        <div className="brand">
          <span className="logo" aria-hidden="true">
            <i />
            <i />
            <i />
            <i />
          </span>
          <span>
            cspuz<span className="brand-sub"> Editor</span>
          </span>
        </div>
        <nav aria-label={t("ui.menu")}>
          <Menu label={t("ui.file")}>
            <button onClick={openNewBoard}>{t("ui.new")}</button>
          </Menu>
          <Menu label={t("ui.view")}>
            <button disabled={zoom >= 150} onClick={() => setZoom(zoom + 10)}>
              {t("ui.zoomIn")}
            </button>
            <button disabled={zoom <= 60} onClick={() => setZoom(zoom - 10)}>
              {t("ui.zoomOut")}
            </button>
            <button onClick={() => setZoom(100)}>
              {t("ui.resetZoom")} <small>{zoom}%</small>
            </button>
          </Menu>
          <Menu label={t("ui.edit")}>
            <button disabled={!past.length} onClick={undo}>
              {t("ui.undo")} <small>Ctrl Z</small>
            </button>
            <button disabled={!future.length} onClick={redo}>
              {t("ui.redo")} <small>Ctrl Y</small>
            </button>
            <hr />
            <button onClick={() => edit(puzzle.clear(state, mode), cursor)}>
              {t(`ui.clear.${mode}`)}
            </button>
          </Menu>
        </nav>
        <div className="actions" onMouseDown={preserveEditorFocus}>
          <button
            aria-label={t("ui.undo")}
            title={`${t("ui.undo")} (Ctrl+Z)`}
            disabled={!past.length}
            onClick={undo}
          >
            <Icon name="undo" />
          </button>
          <button
            aria-label={t("ui.redo")}
            title={`${t("ui.redo")} (Ctrl+Y)`}
            disabled={!future.length}
            onClick={redo}
          >
            <Icon name="redo" />
          </button>
          <select
            aria-label={t("ui.language")}
            value={i18n.language}
            onChange={(e) => i18n.changeLanguage(e.target.value)}
          >
            <option value="en" lang="en">
              English
            </option>
            <option value="ja" lang="ja">
              日本語
            </option>
          </select>
          <button
            aria-label={t("help.title")}
            title={t("help.title")}
            onClick={() => help.current?.showModal()}
          >
            <Icon name="help" />
          </button>
        </div>
      </header>

      <main>
        <div className="workspace" onMouseDown={preserveEditorFocus}>
          <div className="controls">
            <h1>{name}</h1>
            <button
              className="size"
              title={t("newBoard.size")}
              onClick={openNewBoard}
            >
              {state.width} × {state.height}
              <Icon name="chevron" size={14} />
            </button>
            <div role="group" aria-label={t("ui.mode")} className="modes">
              {(["problem", "answer"] as const).map((id) => (
                <button
                  key={id}
                  aria-pressed={mode === id}
                  onClick={() => setCurrent({ ...current, mode: id })}
                >
                  <Icon name={id} size={17} />
                  {t(`ui.${id}`)}
                </button>
              ))}
              <button disabled>
                <Icon name="analyze" size={17} />
                {t("ui.analyze")}
              </button>
            </div>
          </div>
          <div className="solver-row">
            <span role="status" data-status={solution.status}>
              {solution.status !== "off" && t(`solver.${solution.status}`)}
            </span>
            <div className="solver" role="group" aria-label={t("help.solver")}>
              <button
                disabled={autoSolve}
                onClick={() => (solvingOnce ? stop() : start("once"))}
              >
                <Icon name={solvingOnce ? "close" : "play"} size={16} />
                {!solvingOnce
                  ? t("solver.once")
                  : solution.status === "working"
                    ? t("solver.stop")
                    : t("solver.clear")}
              </button>
              <button
                aria-pressed={autoSolve}
                onClick={() => (autoSolve ? stop() : start("auto"))}
              >
                <Icon name="autoSolve" size={18} />
                {t("solver.auto")}
              </button>
              <Menu label={t("solver.options")} compact>
                {/* Keep the menu focused until the label activates its input. */}
                <label onMouseDown={(e) => e.preventDefault()}>
                  <input
                    type="checkbox"
                    checked={includeAnswer}
                    onChange={(e) => setIncludeAnswer(e.target.checked)}
                  />
                  {t("solver.includeAnswer")}
                </label>
              </Menu>
            </div>
          </div>
          <div className="canvas">
            <div
              className="toolbox"
              role="group"
              aria-label={t(`ui.tools.${mode}`)}
            >
              {puzzle.tools[mode].map((tool) => (
                <button
                  key={tool.id}
                  aria-pressed={active.id === tool.id}
                  onClick={() => setTools({ ...tools, [mode]: tool.id })}
                >
                  <Icon name={tool.icon} size={24} />
                  {t(tool.name)}
                </button>
              ))}
            </div>
            <div className="paper">
              <BoardView
                key={`${state.width}x${state.height}`}
                puzzle={puzzle}
                state={state}
                scale={zoom / 100}
                mode={mode}
                cursor={cursor}
                solverItems={solution.items}
                tool={active.id}
                onEdit={edit}
                onUndo={undo}
                onRedo={redo}
              />
            </div>
          </div>
          <div className="hints" aria-live="polite">
            <span>
              <Icon name="mouse" size={17} />
              {t(active.click)}
            </span>
            {active.drag && (
              <span>
                <Icon name="drag" size={17} />
                {t(active.drag)}
              </span>
            )}
          </div>
        </div>
      </main>

      <dialog ref={newBoard} aria-labelledby="new-title">
        <form
          method="dialog"
          onSubmit={(e) => {
            e.preventDefault();
            const data = new FormData(e.currentTarget);
            const size = {
              width: Number(data.get("width")),
              height: Number(data.get("height")),
            };
            if (!autoSolve) stop();
            edit(puzzle.create(size), { x: 0, y: 0 }, "problem");
            setTools({
              problem: puzzle.tools.problem[0].id,
              answer: puzzle.tools.answer[0].id,
            });
            setZoom(100);
            newBoard.current?.close();
          }}
        >
          <h2 id="new-title">{t("newBoard.title")}</h2>
          <p>{t("newBoard.description", { name })}</p>
          <div className="dimensions">
            <label>
              {t("newBoard.columns")}
              <input
                type="number"
                name="width"
                required
                min={2}
                max={30}
                defaultValue={state.width}
              />
            </label>
            <span>×</span>
            <label>
              {t("newBoard.rows")}
              <input
                type="number"
                name="height"
                required
                min={2}
                max={30}
                defaultValue={state.height}
              />
            </label>
          </div>
          <footer>
            <button type="button" onClick={() => newBoard.current?.close()}>
              {t("ui.cancel")}
            </button>
            <button className="primary">{t("newBoard.create")}</button>
          </footer>
        </form>
      </dialog>
      <dialog ref={help} aria-labelledby="help-title">
        <form method="dialog">
          <button className="close" aria-label={t("ui.close")}>
            <Icon name="close" />
          </button>
          <h2 id="help-title">{t("help.title")}</h2>
          <h3>{t("ui.problem")}</h3>
          <p>{t(puzzle.instructions.problem)}</p>
          <h3>{t("ui.answer")}</h3>
          <p>{t(puzzle.instructions.answer)}</p>
          <h3>{t("help.solver")}</h3>
          <p>{t("help.solving", { once: t("solver.once") })}</p>
          <p>{t("help.results")}</p>
          <h3>
            <Icon name="keyboard" size={18} />
            {t("help.shortcuts")}
          </h3>
          <dl>
            <dt>{t("help.arrows")}</dt>
            <dd>{t("help.move")}</dd>
            <dt>Shift + {t("help.arrows")}</dt>
            <dd>{t("help.drag")}</dd>
            <dt>Ctrl / ⌘ + Shift + {t("help.arrows")}</dt>
            <dd>{t("help.cross")}</dd>
            <dt>{t("help.space")}</dt>
            <dd>{t("help.click")}</dd>
            <dt>{t("help.rightDrag")}</dt>
            <dd>{t("help.eraseOrCross")}</dd>
            <dt>Delete / Backspace</dt>
            <dd>{t("help.erase")}</dd>
            <dt>Ctrl / ⌘ + Z</dt>
            <dd>{t("ui.undo")}</dd>
          </dl>
        </form>
      </dialog>
    </div>
  );
}

export default function App() {
  const initial = yajilin.create({ width: 10, height: 10 });
  return <Editor puzzle={yajilin} initial={initial} />;
}
