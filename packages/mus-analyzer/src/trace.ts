import { renderBoardItems } from "puzzle-board";
import type { Board, BoardItem, Item } from "puzzle-board";

type Point = { x: number; y: number };
type Appearance = { label: string; item: Item };
type Target = { at: Point; label: string; on: Appearance; off: Appearance };
export type Fact = { id: number; value: boolean };
export type Reasons = { rules: number[]; known: number[] };
type Premise = { label: string; marker?: BoardItem };
export type Step = {
  reasons: Reasons;
  conclusions: Fact[];
  premises: Premise[];
};
export type Trace = {
  version: 2;
  puzzle: string;
  display: {
    title: string;
    unit: string;
    legend: string;
    colors: { current: string; reason: string; previous: string };
  };
  board: Board;
  targets: Target[];
  rules: { label: string; highlight: BoardItem | null }[];
  steps: Step[];
  status: "solved" | "multiple" | "unsatisfiable";
  conflict?: Reasons;
};

function record(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function natural(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
}

function valid(condition: unknown, message: string): asserts condition {
  if (!condition) throw new Error(message);
}

export function readTrace(value: unknown): Trace {
  valid(
    record(value) && value.version === 2 && typeof value.puzzle === "string",
    "ソルバーの出力形式に対応していません。",
  );
  const { board, display, rules, targets, steps, status } = value;
  valid(
    record(display) &&
      typeof display.title === "string" &&
      typeof display.unit === "string" &&
      typeof display.legend === "string" &&
      record(display.colors) &&
      typeof display.colors.current === "string" &&
      typeof display.colors.reason === "string" &&
      typeof display.colors.previous === "string",
    "表示名・凡例・配色を確認してください。",
  );
  valid(
    record(board) &&
      board.kind === "grid" &&
      typeof board.defaultStyle === "string" &&
      ["dots", "grid", "outer_grid", "empty"].includes(board.defaultStyle),
    "盤面形式を確認してください。",
  );
  const { width, height } = board;
  valid(
    natural(width) && width > 0 && natural(height) && height > 0,
    "盤面サイズが正しくありません。",
  );
  const point = (p: unknown): p is Point =>
    record(p) &&
    natural(p.x) &&
    natural(p.y) &&
    p.x <= width * 2 &&
    p.y <= height * 2;
  const item = (v: unknown): v is Item => {
    if (typeof v === "string") return true;
    if (!record(v)) return false;
    if (v.kind === "lineTo") return point({ x: v.destX, y: v.destY });
    return (
      v.kind === "text" &&
      typeof v.data === "string" &&
      (v.size === undefined ||
        (typeof v.size === "number" && Number.isFinite(v.size))) &&
      (v.pos === undefined || typeof v.pos === "string")
    );
  };
  const appearance = (v: unknown): v is Appearance =>
    record(v) && typeof v.label === "string" && item(v.item);
  const mark = (p: unknown): p is BoardItem =>
    record(p) && typeof p.color === "string" && item(p.item) && point(p);
  valid(
    Array.isArray(board.data) && board.data.every(mark),
    "盤面の描画項目が正しくありません。",
  );
  valid(
    Array.isArray(targets) &&
      targets.every(
        (t) =>
          record(t) &&
          point(t.at) &&
          typeof t.label === "string" &&
          appearance(t.on) &&
          appearance(t.off),
      ),
    "解答対象の表示定義が正しくありません。",
  );
  valid(
    Array.isArray(rules) &&
      rules.every(
        (r) =>
          record(r) &&
          typeof r.label === "string" &&
          (r.highlight === null || mark(r.highlight)),
      ),
    "制約の表示定義が正しくありません。",
  );
  valid(Array.isArray(steps), "ステップ一覧がありません。");
  const known = new Set<number>();
  const reasons = (r: unknown) =>
    record(r) &&
    Array.isArray(r.rules) &&
    Array.isArray(r.known) &&
    r.rules.every((id) => natural(id) && id < rules.length) &&
    r.known.every((id) => natural(id) && known.has(id));
  for (const [i, step] of steps.entries()) {
    const message = `ステップ ${i + 1} の根拠または結論が正しくありません。`;
    valid(
      record(step) &&
        reasons(step.reasons) &&
        Array.isArray(step.conclusions) &&
        step.conclusions.length &&
        Array.isArray(step.premises) &&
        step.premises.every(
          (p) =>
            record(p) &&
            typeof p.label === "string" &&
            (p.marker === undefined || mark(p.marker)),
        ),
      message,
    );
    for (const fact of step.conclusions) {
      valid(
        record(fact) &&
          natural(fact.id) &&
          fact.id < targets.length &&
          !known.has(fact.id) &&
          typeof fact.value === "boolean",
        message,
      );
      known.add(fact.id);
    }
  }
  valid(
    (status === "solved" &&
      known.size === targets.length &&
      value.conflict === undefined) ||
      (status === "multiple" &&
        known.size < targets.length &&
        value.conflict === undefined) ||
      (status === "unsatisfiable" &&
        steps.length === 0 &&
        reasons(value.conflict)),
    "解析結果と確定数が一致しません。",
  );
  const trace = value as Trace;
  // Check even items used only in later steps before replacing the open trace.
  // The board library owns the list of symbols supported at each position.
  const data = [
    ...trace.board.data,
    ...trace.targets.flatMap((t) =>
      [t.on, t.off].map((a) => ({
        ...t.at,
        item: a.item,
        color: trace.display.colors.previous,
      })),
    ),
    ...trace.rules.flatMap((r) => (r.highlight ? [r.highlight] : [])),
    ...trace.steps.flatMap((s) =>
      s.premises.flatMap((p) => (p.marker ? [p.marker] : [])),
    ),
  ];
  try {
    renderBoardItems([{ ...trace.board, defaultStyle: "empty", data }], {
      margin: 0,
      unitSize: 1,
    });
  } catch {
    throw new Error("指定された座標に描画できない記号があります。");
  }
  return trace;
}
