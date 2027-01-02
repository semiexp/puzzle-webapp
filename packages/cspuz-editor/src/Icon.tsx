const paths = {
  undo: "M9 5 4 10l5 5M4 10h10a6 6 0 0 1 6 6v2",
  redo: "m15 5 5 5-5 5m5-5H10a6 6 0 0 0-6 6v2",
  help: "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M9 9a3 3 0 1 1 4.8 2.4C12.6 12.2 12 12.4 12 14m0 3v.1",
  close: "M6 6l12 12M6 18 18 6",
  play: "M6 4v16l13-8z",
  chevron: "m6 9 6 6 6-6",
  problem: "m4 15 12-12a2 2 0 0 1 3 0l2 2a2 2 0 0 1 0 3L9 20l-6 1zM14 5l5 5",
  answer: "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M7.5 12l3 3 6-6",
  analyze: "M3 3v18h18M8 16v-5m5 5V4m5 12V8",
  autoSolve:
    "M3 10a9.2 9.2 0 0 1 15.5-4.5L21 8m0-5v5h-5M21 14a9.2 9.2 0 0 1-15.5 4.5L3 16m0 5v-5h5M12 7.5Q12.8 11.2 16.5 12Q12.8 12.8 12 16.5Q11.2 12.8 7.5 12Q11.2 11.2 12 7.5Z",
  wand: "m3 18 12-12 3 3L6 21zM12 9l3 3M5 3v6M2 6h6m10 8v6m-3-3h6M20 2v3m-1.5-1.5h3",
  arrows: "M7 20V3m-4 4 4-4 4 4m6-4v17m-4-4 4 4 4-4",
  number:
    "m1 9 2.5-2V17M7 9.5A2.6 2.6 0 1 1 12 11l-5 6h5.5M16 8a3.1 2.8 0 1 1 2.6 4 3.1 2.8 0 1 1-2.7 4.1",
  eraser:
    "m3 13 10-10a2 2 0 0 1 3 0l5 5a2 2 0 0 1 0 3L11 21H8l-5-5a2 2 0 0 1 0-3Zm5-5 8 8m-5 5h10",
  line: "M5 15V6h14v9m-11 3a3 3 0 1 1-6 0 3 3 0 1 1 6 0m14 0a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
  black: "M4 4h16v16H4z",
  dot: "M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0",
  mouse: "M5 9a7 7 0 1 1 14 0v6a7 7 0 1 1-14 0zM12 2v8m-7 0h14",
  drag: "M3 12h18m-4-4 4 4-4 4M7 8l-4 4 4 4M12 3v18M8 7l4-4 4 4M8 17l4 4 4-4",
  keyboard:
    "M2 5h20v14H2zM6 9h.1m3.9 0h.1m3.9 0h.1m3.9 0h.1M6 12h.1m3.9 0h.1m3.9 0h.1m3.9 0h.1M8 15h8",
};

export type IconName = keyof typeof paths;

export function Icon({ name, size = 20 }: { name: IconName; size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      aria-hidden="true"
      fill={name === "black" || name === "dot" ? "currentColor" : "none"}
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d={paths[name]} />
    </svg>
  );
}
