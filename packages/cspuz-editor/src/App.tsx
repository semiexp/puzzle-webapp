import { useRef, useState } from "react";
import type { MouseEvent, ReactNode } from "react";
import { BoardView } from "./BoardView.tsx";
import { Icon } from "./Icon.tsx";
import type { Cell, Mode, Puzzle, Size } from "./editor.ts";
import { yajilin } from "./puzzles/yajilin.ts";
import { useSolver } from "./solver/useSolver.ts";

function preserveEditorFocus(event: MouseEvent) {
  if (event.button !== 0 || !(event.target instanceof Element)) return;
  if (!event.target.closest("button, .solver-options label")) return;

  // Cancel mouse focus, keeping clicks and Tab navigation intact.
  event.preventDefault();
  // A menu still needs its blur event to close on an outside click.
  const active = document.activeElement;
  if (active instanceof HTMLElement && active.closest(".menu")) active.blur();
}

function Menu({ label, children }: { label: string; children: ReactNode }) {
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
      <button ref={trigger} aria-expanded={open} onClick={() => setOpen(!open)}>
        {label}
        <Icon name="chevron" size={13} />
      </button>
      {open && (
        <div className="dropdown" onClick={() => setOpen(false)}>
          {children}
        </div>
      )}
    </div>
  );
}

const modes = { problem: "問題", answer: "解答" } as const;
const solveOnceLabel = "1 回だけ解く";
const solverMessages = {
  working: "計算中…",
  unique: "唯一解",
  multiple: "複数解（確定部分のみ）",
  unsatisfiable: "解なし",
  error: "解答に失敗しました",
};
type Snapshot<S> = { state: S; cursor: Cell; mode: Mode };

function Editor<S extends Size, T extends string>({
  puzzle,
  initial,
}: {
  puzzle: Puzzle<S, T>;
  initial: S;
}) {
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
        <nav aria-label="メインメニュー">
          <Menu label="ファイル">
            <button onClick={openNewBoard}>新規作成…</button>
          </Menu>
          <Menu label="表示">
            <button disabled={zoom >= 150} onClick={() => setZoom(zoom + 10)}>
              拡大
            </button>
            <button disabled={zoom <= 60} onClick={() => setZoom(zoom - 10)}>
              縮小
            </button>
            <button onClick={() => setZoom(100)}>
              標準に戻す <small>{zoom}%</small>
            </button>
          </Menu>
          <Menu label="編集">
            <button disabled={!past.length} onClick={undo}>
              元に戻す <small>Ctrl Z</small>
            </button>
            <button disabled={!future.length} onClick={redo}>
              やり直す <small>Ctrl Y</small>
            </button>
            <hr />
            <button onClick={() => edit(puzzle.clear(state, mode), cursor)}>
              {modes[mode]}を消去
            </button>
          </Menu>
        </nav>
        <div className="actions" onMouseDown={preserveEditorFocus}>
          <button
            aria-label="元に戻す"
            title="元に戻す (Ctrl+Z)"
            disabled={!past.length}
            onClick={undo}
          >
            <Icon name="undo" />
          </button>
          <button
            aria-label="やり直す"
            title="やり直す (Ctrl+Y)"
            disabled={!future.length}
            onClick={redo}
          >
            <Icon name="redo" />
          </button>
          <button
            aria-label="操作方法"
            title="操作方法"
            onClick={() => help.current?.showModal()}
          >
            <Icon name="help" />
          </button>
        </div>
      </header>

      <main>
        <div className="workspace" onMouseDown={preserveEditorFocus}>
          <div className="controls">
            <h1>{puzzle.name}</h1>
            <button
              className="size"
              title="盤面サイズを指定して新規作成"
              onClick={openNewBoard}
            >
              {state.width} × {state.height}
              <Icon name="chevron" size={14} />
            </button>
            <div role="group" aria-label="編集モード" className="modes">
              {(["problem", "answer"] as const).map((id) => (
                <button
                  key={id}
                  aria-pressed={mode === id}
                  onClick={() => setCurrent({ ...current, mode: id })}
                >
                  <Icon name={id} size={17} />
                  {modes[id]}
                </button>
              ))}
              <button disabled>
                <Icon name="analyze" size={17} />
                解析
              </button>
            </div>
            <button
              aria-label="自動解答"
              title="自動解答"
              className="solver"
              aria-pressed={autoSolve}
              onClick={() => (autoSolve ? stop() : start("auto"))}
            >
              <Icon name="computer" size={21} />
            </button>
          </div>
          <div className="solver-options">
            {solution.status === "off" && (
              <button onClick={() => start("once")}>
                <Icon name="play" size={16} />
                {solveOnceLabel}
              </button>
            )}
            {!autoSolve && solution.status !== "off" && (
              <button onClick={stop}>
                <Icon name="close" size={16} />
                {solution.status === "working" ? "中断" : "結果を消す"}
              </button>
            )}
            {solution.status !== "off" && (
              <span role="status" data-status={solution.status}>
                {solverMessages[solution.status]}
              </span>
            )}
            <label
              onClick={(e) => {
                // Native label activation would also focus the checkbox.
                if (e.detail > 0 && e.target === e.currentTarget) {
                  e.preventDefault();
                  e.currentTarget.control?.click();
                }
              }}
            >
              <input
                type="checkbox"
                checked={includeAnswer}
                onChange={(e) => setIncludeAnswer(e.target.checked)}
              />
              手入力の解答を条件に含める
            </label>
          </div>
          <div className="canvas">
            <div
              className="toolbox"
              role="group"
              aria-label={`${modes[mode]}ツール`}
            >
              {puzzle.tools[mode].map((t) => (
                <button
                  key={t.id}
                  aria-pressed={active.id === t.id}
                  onClick={() => setTools({ ...tools, [mode]: t.id })}
                >
                  <Icon name={t.icon} size={24} />
                  {t.name}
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
              {mode === "problem" ? "再クリック" : "クリック"}で{active.click}
            </span>
            {active.drag && (
              <span>
                <Icon name="drag" size={17} />
                ドラッグで{active.drag}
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
          <h2 id="new-title">新規作成</h2>
          <p>{puzzle.name}の空の盤面を作成します。</p>
          <div className="dimensions">
            <label>
              列数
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
              行数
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
              キャンセル
            </button>
            <button className="primary">作成</button>
          </footer>
        </form>
      </dialog>
      <dialog ref={help} aria-labelledby="help-title">
        <form method="dialog">
          <button className="close" aria-label="閉じる">
            <Icon name="close" />
          </button>
          <h2 id="help-title">操作方法</h2>
          <h3>問題</h3>
          <p>{puzzle.instructions.problem}</p>
          <h3>解答</h3>
          <p>{puzzle.instructions.answer}</p>
          <h3>ソルバー</h3>
          <p>
            「{solveOnceLabel}」の結果は、問題や解答条件を変更すると消えます。
            パソコンのボタンで自動解答をオンにすると、変更のたびに解き直します。
          </p>
          <p>
            すべての解に共通する部分を緑で表示します。×は線が通らない場所です。青い手入力の解答も条件に含めるには、チェックを入れてください。
          </p>
          <h3>
            <Icon name="keyboard" size={18} />
            キーボードとマウス
          </h3>
          <dl>
            <dt>矢印キー</dt>
            <dd>選択マスを移動</dd>
            <dt>Shift + 矢印キー</dt>
            <dd>標準ツールでドラッグ</dd>
            <dt>Ctrl / ⌘ + Shift + 矢印キー</dt>
            <dd>解答モードで×を切替</dd>
            <dt>スペース</dt>
            <dd>左クリックと同じ操作</dd>
            <dt>右ドラッグ</dt>
            <dd>問題は消去、解答は×を切替</dd>
            <dt>Delete / Backspace</dt>
            <dd>選択したマスを消去</dd>
            <dt>Ctrl / ⌘ + Z</dt>
            <dd>元に戻す</dd>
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
