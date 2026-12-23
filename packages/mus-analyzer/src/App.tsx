import { useEffect, useRef, useState } from "react";
import type { CSSProperties, FormEvent } from "react";
import { renderBoardItems } from "puzzle-board";
import type { BoardItem } from "puzzle-board";
import type { Fact, Reasons, Step, Trace } from "./trace";
import type { SolverResult } from "./solver.worker";

const emptyReasons: Reasons = { rules: [], known: [] };

function PuzzleBoard({
  trace,
  facts,
  step,
  reasons,
}: {
  trace: Trace;
  facts: Fact[];
  step?: Step;
  reasons: Reasons;
}) {
  const highlights: BoardItem[] = reasons.rules.flatMap((id) => {
    const mark = trace.rules[id].highlight;
    return mark ? [mark] : [];
  });
  const latest = new Set(step?.conclusions.map((f) => f.id));
  const evidence = new Set(reasons.known);
  const colors = trace.display.colors;
  const markings: BoardItem[] = facts.map(({ id, value }) => {
    const target = trace.targets[id];
    return {
      ...target.at,
      item: target[value ? "on" : "off"].item,
      color: latest.has(id)
        ? colors.current
        : evidence.has(id)
          ? colors.reason
          : colors.previous,
    };
  });
  const markers =
    step?.premises.flatMap((p) => (p.marker ? [p.marker] : [])) ?? [];
  const board = {
    ...trace.board,
    data: [...highlights, ...trace.board.data, ...markings, ...markers],
  };
  const { svgHeight, svgWidth, component } = renderBoardItems([board], {
    margin: 18,
    unitSize: 40,
  });
  return (
    <svg
      role="img"
      aria-label={`${trace.display.title}の盤面、確定 ${facts.length} ${trace.display.unit}`}
      viewBox={`0 0 ${svgWidth} ${svgHeight}`}
      width={svgWidth * 1.6}
      height={svgHeight * 1.6}
    >
      {component}
    </svg>
  );
}

export default function App() {
  const [trace, setTrace] = useState<Trace>();
  const [position, go] = useState(0);
  const worker = useRef<Worker | null>(null);
  const helpDialog = useRef<HTMLDialogElement>(null);
  const [running, setRunning] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => () => worker.current?.terminate(), []);

  function stop(message = "") {
    worker.current?.terminate();
    worker.current = null;
    setRunning(false);
    setError(message);
  }

  function analyze(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const url = String(new FormData(event.currentTarget).get("url")).trim();
    if (worker.current || !url) return;
    try {
      const task = new Worker(new URL("./solver.worker.ts", import.meta.url), {
        type: "module",
      });
      worker.current = task;
      setError("");
      setRunning(true);
      task.onmessage = ({ data }: MessageEvent<SolverResult>) => {
        if (worker.current !== task) return;
        if ("error" in data) return stop(data.error);
        stop();
        setTrace(data.trace);
        go(0);
      };
      task.onerror = task.onmessageerror = () => {
        if (worker.current === task) stop("ソルバーを実行できませんでした。");
      };
      task.postMessage(url);
    } catch {
      stop("ソルバーを起動できませんでした。");
    }
  }

  const musAnalyzerWebappVersion = document
    .querySelector('meta[name="revision-mus-analyzer"]')
    ?.getAttribute("content");
  const cspuzCoreVersion = document
    .querySelector('meta[name="revision-cspuz-core"]')
    ?.getAttribute("content");
  const buildDate = document
    .querySelector('meta[name="build-date"]')
    ?.getAttribute("content");

  return (
    <>
      <main>
        <form className="url-form" onSubmit={analyze}>
          <label htmlFor="puzzle-url">問題 URL</label>
          <input
            id="puzzle-url"
            name="url"
            type="url"
            required
            spellCheck={false}
            readOnly={running}
            placeholder="https://puzz.link/p?…"
            onChange={() => setError("")}
          />
          {running ? (
            <>
              <span role="status">解析中…</span>
              <button type="button" onClick={() => stop()}>
                中止
              </button>
            </>
          ) : (
            <button type="submit" className="primary">
              解析する
            </button>
          )}
          <button
            type="button"
            className="help-button"
            aria-label="ヘルプ"
            aria-haspopup="dialog"
            onClick={() => helpDialog.current?.showModal()}
          >
            ?
          </button>
        </form>
        <dialog
          ref={helpDialog}
          className="help-dialog"
          aria-labelledby="help-title"
        >
          <div className="panel-head">
            <h2 id="help-title">MUS Analyzer の使い方</h2>
            <form method="dialog">
              <button type="submit">閉じる</button>
            </form>
          </div>
          <div className="details">
            <h3>問題を解析する</h3>
            <p>
              puzz.link の問題 URL を入力し、「解析する」を押します。
              スリザーリンク、ヤジリン、へやわけに対応しています。
            </p>
            <h3>解答過程をたどる</h3>
            <p>
              「次へ」「前へ」で一手ずつ進んだり戻ったりできます。
              スライダーで好きなステップに移動できます。
            </p>
            <h3>推論の根拠を確認する</h3>
            <p>
              「今回の結論」には、その手で新たに確定した内容が表示されます。
              「根拠となる制約」と「使った確定事項」を見ると、なぜその結論になるのかを確認できます。
            </p>
            <h3>免責事項</h3>
            <p>
              このツールを使用することによって生じたいかなる問題についても、作者は責任を負わないものとします。
            </p>
            <p className="note">
              <a href="licenses.txt">ライセンス情報</a>
              <br />
              <a href="https://github.com/semiexp/puzzle-webapp">
                MUS Analyzer
              </a>{" "}
              バージョン: {musAnalyzerWebappVersion ?? "不明"}
              <br />
              <a href="https://github.com/semiexp/cspuz_core">
                cspuz-core
              </a>{" "}
              バージョン: {cspuzCoreVersion ?? "不明"}
              <br />
              ビルド日時: {buildDate ?? "不明"}
            </p>
          </div>
        </dialog>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        {trace && <TraceView trace={trace} position={position} go={go} />}
      </main>
    </>
  );
}

function TraceView({
  trace,
  position,
  go,
}: {
  trace: Trace;
  position: number;
  go: (position: number) => void;
}) {
  const step = trace.steps[position - 1];
  const reasons = step?.reasons ?? trace.conflict ?? emptyReasons;
  const facts = trace.steps.slice(0, position).flatMap((s) => s.conclusions);
  const { title, unit, legend, colors } = trace.display;
  const total = trace.steps.length;
  const status = {
    solved: "一意解",
    multiple: "複数解",
    unsatisfiable: "解なし",
  }[trace.status];
  return (
    <div style={{ "--reason-color": colors.reason } as CSSProperties}>
      <div className="heading">
        <div>
          <h1>{title}</h1>
          <p>
            解析した解答過程 <span>／</span> {trace.board.height} 行 ×{" "}
            {trace.board.width} 列
          </p>
        </div>
        <div className="status">{status}</div>
      </div>
      <div className="workspace">
        <section className="panel board-panel" aria-labelledby="board-title">
          <div className="panel-head">
            <h2 id="board-title">盤面</h2>
            <span className="count">
              確定 {facts.length} / {trace.targets.length} {unit}
            </span>
          </div>
          <div className="board-paper">
            <PuzzleBoard
              trace={trace}
              facts={facts}
              step={step}
              reasons={reasons}
            />
          </div>
          <div className="legend">
            <span>
              <i style={{ backgroundColor: colors.current }} />
              今回の結論
            </span>
            <span>
              <i style={{ backgroundColor: colors.reason }} />
              根拠
            </span>
            <span>
              <i style={{ backgroundColor: colors.previous }} />
              確定済み
            </span>
          </div>
          <div className="navigation">
            <div className="nav-row">
              <button disabled={!position} onClick={() => go(position - 1)}>
                ← 前へ
              </button>
              <label htmlFor="step-range">
                ステップ <strong>{position}</strong> / {total}
              </label>
              <button
                disabled={position === total}
                onClick={() => go(position + 1)}
              >
                次へ →
              </button>
            </div>
            <input
              id="step-range"
              type="range"
              min="0"
              max={total}
              value={position}
              disabled={!total}
              onChange={(e) => go(Number(e.target.value))}
            />
          </div>
        </section>
        <section
          className="panel explanation"
          aria-labelledby="detail-title"
          aria-live="polite"
        >
          <div className="panel-head">
            <h2 id="detail-title">
              {step ? `ステップ ${position} の推論` : "初期盤面"}
            </h2>
          </div>
          <div className="details">
            {step ? (
              <>
                <h3>今回の結論</h3>
                <ul className="conclusions">
                  {step.conclusions.map(({ id, value }) => (
                    <li key={id}>
                      <b style={{ color: colors.current }}>
                        {trace.targets[id][value ? "on" : "off"].label}
                      </b>
                      <span>{trace.targets[id].label}</span>
                    </li>
                  ))}
                </ul>
              </>
            ) : (
              <p>
                {trace.status === "unsatisfiable"
                  ? "次の制約は同時に満たせません。"
                  : total
                    ? "「次へ」で最初の推論を表示します。"
                    : "すべての解に共通する確定事項はありません。"}
              </p>
            )}
            {(step || trace.conflict) && (
              <>
                <h3>{trace.conflict ? "矛盾する制約" : "根拠となる制約"}</h3>
                <ul className="reasons">
                  {reasons.rules.map((id) => (
                    <li key={id}>{trace.rules[id].label}</li>
                  ))}
                </ul>
                {step && step.premises.length > 0 && (
                  <>
                    <h3>使った確定事項</h3>
                    <ul className="reasons">
                      {step.premises.map((p, i) => (
                        <li key={i}>{p.label}</li>
                      ))}
                    </ul>
                  </>
                )}
                {step && (
                  <p className="note">
                    この根拠をすべて満たすと、今回の結論が確定します。
                  </p>
                )}
              </>
            )}
            {position === total && trace.status === "multiple" && (
              <p className="note">残りの値は解によって異なります。</p>
            )}
          </div>
        </section>
      </div>
      <footer>{legend}</footer>
    </div>
  );
}
