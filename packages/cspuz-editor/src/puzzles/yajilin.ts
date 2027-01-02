import type { Board, BoardItem, Item } from "puzzle-board";
import { isClick } from "../editor.ts";
import type { Cell, Direction, Mode, Puzzle, Size, Stroke } from "../editor.ts";
import { yajilinSolver } from "./yajilinSolver.ts";

type Clue = { direction: Direction; count: number } | "?";
type Mark = "black" | "white";
// Each segment belongs to its left or upper endpoint.
type Answer = { mark?: Mark; right?: boolean; down?: boolean };
export type Yajilin = Size & { clues: (Clue | null)[]; answer: Answer[] };
type Tool = "standard" | "arrow" | "number" | "erase" | "line" | Mark;

const directions: Direction[] = ["up", "right", "down", "left"];
const marks: (Mark | undefined)[] = [undefined, "black", "white"];
const arrows: Record<Direction, Item> = {
  up: "sideArrowUp",
  right: "sideArrowRight",
  down: "sideArrowDown",
  left: "sideArrowLeft",
};

function maxCount({ width, height }: Size) {
  return Math.floor(Math.max(width, height) / 2);
}

function create({ width, height }: Size): Yajilin {
  return {
    width,
    height,
    clues: Array(width * height).fill(null),
    answer: Array.from({ length: width * height }, () => ({})),
  };
}

function index({ width }: Size, cell: Cell) {
  return cell.y * width + cell.x;
}

function clearCell(answer: Answer[], width: number, i: number) {
  const left = i % width !== 0 && answer[i - 1].right;
  const above = i >= width && answer[i - width].down;
  const cell = answer[i];
  if (!left && !above && !cell.mark && !cell.right && !cell.down) return answer;

  const next = answer.slice();
  next[i] = {};
  if (left) next[i - 1] = { ...next[i - 1], right: false };
  if (above) next[i - width] = { ...next[i - width], down: false };
  return next;
}

function setClue(state: Yajilin, i: number, clue: Clue | null): Yajilin {
  const old = state.clues[i];
  if (old === clue) return state;
  if (
    old &&
    old !== "?" &&
    clue &&
    clue !== "?" &&
    old.direction === clue.direction &&
    old.count === clue.count
  )
    return state;

  const clues = state.clues.slice();
  clues[i] = clue;
  return { ...state, clues };
}

function setMark(state: Yajilin, i: number, mark?: Mark): Yajilin {
  if (state.clues[i] || state.answer[i].mark === mark) return state;
  const answer =
    mark === "black" ? clearCell(state.answer, state.width, i) : state.answer;
  const next = answer.slice();
  next[i] = { ...answer[i], mark };
  return { ...state, answer: next };
}

function cycle<T>(values: T[], current: T, reverse = false) {
  const step = reverse ? values.length - 1 : 1;
  return values[(values.indexOf(current) + step) % values.length];
}

function editClue(
  state: Yajilin,
  tool: Tool,
  { path, direction, rightButton }: Stroke,
) {
  const i = index(state, path[0]);
  const clue = state.clues[i];
  const current =
    clue && clue !== "?" ? clue : { direction: "up" as const, count: 0 };
  if (direction && tool !== "number")
    return setClue(state, i, { ...current, direction });
  if (tool === "arrow") {
    const next =
      clue && clue !== "?"
        ? cycle(directions, clue.direction, rightButton)
        : rightButton
          ? "left"
          : "up";
    return setClue(state, i, { ...current, direction: next });
  }
  const max = maxCount(state);
  if (!clue) return setClue(state, i, rightButton ? "?" : current);
  if (clue === "?")
    return setClue(state, i, rightButton ? { ...current, count: max } : null);
  const count = clue.count + (rightButton ? -1 : 1);
  if (count < 0) return setClue(state, i, null);
  if (count > max) return setClue(state, i, "?");
  return setClue(state, i, { ...clue, count });
}

function drawLine(state: Yajilin, path: Cell[]) {
  const answer = state.answer.slice();
  let draw: boolean | undefined;
  for (let j = 1; j < path.length; j++) {
    const a = index(state, path[j - 1]);
    const b = index(state, path[j]);
    if (
      state.clues[a] ||
      state.clues[b] ||
      answer[a].mark === "black" ||
      answer[b].mark === "black"
    )
      break;
    const i = Math.min(a, b);
    const side = path[j - 1].y === path[j].y ? "right" : "down";
    draw ??= !answer[i][side];
    answer[i] = { ...answer[i], [side]: draw };
  }
  return draw === undefined ? state : { ...state, answer };
}

function editAnswer(state: Yajilin, tool: Tool, { path, rightButton }: Stroke) {
  const i = index(state, path[0]);
  if (state.clues[i]) return state;
  if (tool === "line" || (tool === "standard" && path.length > 1))
    return drawLine(state, path);

  const old = state.answer[i].mark;
  if (tool === "standard")
    return setMark(state, i, cycle(marks, old, rightButton));
  if (tool === "black" || tool === "white") {
    const mark = old === tool ? undefined : tool;
    return path.reduce((s, cell) => setMark(s, index(s, cell), mark), state);
  }
  return state;
}

function erase(state: Yajilin, mode: Mode, path: Cell[]) {
  return path.reduce((s, cell) => {
    const i = index(s, cell);
    if (mode === "problem") return setClue(s, i, null);
    const answer = clearCell(s.answer, s.width, i);
    return answer === s.answer ? s : { ...s, answer };
  }, state);
}

function board(state: Yajilin): Board {
  const { width, height, clues, answer } = state;
  const data: BoardItem[] = [];
  const hints: BoardItem[] = [];
  const ink = "#192337";
  const blue = "#285be0";
  const overlap = "#acc2fa";
  for (let i = 0; i < clues.length; i++) {
    const x = 2 * (i % width) + 1;
    const y = 2 * Math.floor(i / width) + 1;
    const clue = clues[i];
    // Both layers stay visible and editable independently. Draw clues last
    // so that even a line from the cell above cannot cover a number.
    const { mark, right, down } = answer[i];
    if (mark === "black")
      data.push({ x, y, item: "fill", color: clue ? "#bdc7d7" : ink });
    if (mark === "white")
      data.push({
        x,
        y,
        item: "smallFilledCircle",
        color: clue ? overlap : blue,
      });
    if (right)
      data.push({
        x: x + 1,
        y,
        item: "line",
        color: clue || clues[i + 1] ? overlap : blue,
      });
    if (down)
      data.push({
        x,
        y: y + 1,
        item: "line",
        color: clue || clues[i + width] ? overlap : blue,
      });
    if (clue) {
      const text = clue === "?" ? "?" : String(clue.count);
      if (clue !== "?")
        hints.push({ x, y, item: arrows[clue.direction], color: ink });
      hints.push({
        x,
        y,
        item: { kind: "text", data: text, size: text.length > 1 ? 0.55 : 0.78 },
        color: ink,
      });
    }
  }
  return {
    kind: "grid",
    width,
    height,
    defaultStyle: "grid",
    data: [...data, ...hints],
  };
}

const eraser = {
  id: "erase",
  icon: "eraser",
  name: "消去",
  click: "マスを消去",
  drag: "まとめて消去",
} as const;

export const yajilin: Puzzle<Yajilin, Tool> = {
  name: "ヤジリン",
  solver: yajilinSolver,
  instructions: {
    problem:
      "マスを選択し、左クリックで数字を1つ進め、右クリックで1つ戻します。数字キーや「?」でも入力できます。矢印ツールでは左クリックで時計回り、右クリックで反時計回りに回転します。ドラッグで矢印の向きを決めます。解答にヒントを重ねると、その部分の解答が薄く表示されます。",
    answer:
      "マスの中心をつなぐようにドラッグして線を引きます。線をなぞると消せます。標準ツールでは左クリックで空白→黒マス→白マス（点）→空白、右クリックで逆順に切り替わります。",
  },
  tools: {
    problem: [
      {
        id: "standard",
        icon: "wand",
        name: "標準",
        click: "数字を変更",
        drag: "矢印の向きを指定",
      },
      {
        id: "arrow",
        icon: "arrows",
        name: "矢印",
        click: "矢印を回転",
        drag: "矢印の向きを指定",
      },
      { id: "number", icon: "number", name: "数字", click: "数字を変更" },
      eraser,
    ],
    answer: [
      {
        id: "standard",
        icon: "wand",
        name: "標準",
        click: "黒マス・白マス・空白を切替",
        drag: "線を引く・消す",
      },
      {
        id: "line",
        icon: "line",
        name: "線",
        click: "マスを選択",
        drag: "線を引く・消す",
      },
      {
        id: "black",
        icon: "black",
        name: "黒マス",
        click: "黒マスを切替",
        drag: "連続入力",
      },
      {
        id: "white",
        icon: "dot",
        name: "白マス",
        click: "白マスを切替",
        drag: "連続入力",
      },
      eraser,
    ],
  },
  create,
  clear(state, mode) {
    const empty = create(state);
    return mode === "problem"
      ? { ...state, clues: empty.clues }
      : { ...state, answer: empty.answer };
  },
  board,
  stroke(state, mode, tool, stroke) {
    const { path } = stroke;
    const cursor = path[path.length - 1];
    if (
      stroke.erase ||
      tool === "erase" ||
      (stroke.rightButton && !isClick(mode, stroke))
    )
      return { state: erase(state, mode, path), cursor };
    if (mode === "problem")
      return { state: editClue(state, tool, stroke), cursor: path[0] };
    return { state: editAnswer(state, tool, stroke), cursor };
  },
  input(state, mode, cursor, key) {
    const i = index(state, cursor);
    if (mode === "answer") {
      if (key === "x") return editAnswer(state, "black", { path: [cursor] });
      if (key === ".") return editAnswer(state, "white", { path: [cursor] });
      return state;
    }
    if (key === "?") return setClue(state, i, "?");
    if (!/^[0-9]$/.test(key)) return state;
    const old = state.clues[i];
    const clue = old && old !== "?" ? old : null;
    const digit = Number(key);
    const max = maxCount(state);
    if (digit > max) return state;
    const count = clue?.count === 1 && 10 + digit <= max ? 10 + digit : digit;
    return setClue(state, i, { direction: clue?.direction ?? "up", count });
  },
};

export function example() {
  const state = create({ width: 6, height: 6 });
  state.clues[5] = { direction: "down", count: 2 };
  state.clues[7] = { direction: "up", count: 0 };
  return state;
}
