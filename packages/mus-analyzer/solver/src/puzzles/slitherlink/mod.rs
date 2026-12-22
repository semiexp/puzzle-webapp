mod display;
use super::{number_clue, single_loop_rule};
use crate::display::{HIGHLIGHT_FILL, REASON};
use crate::loop_puzzle::LoopGeometry;
use crate::model::{ModelBuilder, Point, PuzzleModel, SolveOptions, Trace};
use cspuz_rs::graph::{GridNeighborhood, grid_graph};
use cspuz_solver_backend::Uniqueness;
use cspuz_solver_backend::board::{Board, BoardKind, ItemKind};

pub fn solve(full: bool, clues: &[Vec<Option<i32>>]) -> Result<Trace, String> {
    solve_with_options(full, clues, SolveOptions::default())
}

pub fn solve_with_options(
    full: bool,
    clues: &[Vec<Option<i32>>],
    options: SolveOptions,
) -> Result<Trace, String> {
    build(full, clues, &options)?.solve(options.search)
}

pub fn build(
    full: bool,
    clues: &[Vec<Option<i32>>],
    options: &SolveOptions,
) -> Result<PuzzleModel, String> {
    let h = clues.len();
    let w = clues.first().map_or(0, Vec::len);
    if w == 0 || clues.iter().any(|row| row.len() != w) {
        return Err("clues には空でない長方形の配列を指定してください。".into());
    }
    if clues
        .iter()
        .flatten()
        .flatten()
        .any(|n| !(-1..=4).contains(n))
    {
        return Err("数字は 0〜4、? は -1、空きマスは null で指定してください。".into());
    }
    let graph = grid_graph((h + 1, w + 1), GridNeighborhood::Orthogonal);
    let grid = LoopGeometry::new(graph, w + 1, 0);
    let mut model = ModelBuilder::new(grid.edges.len())?;
    let mut cells = vec![Vec::new(); h * w];
    for i in 0..grid.graph.n_edges() {
        let (u, v) = grid.graph[i];
        let (y, x) = (u / (w + 1), u % (w + 1));
        if y < h && x < w {
            cells[y * w + x].push(i);
        }
        if v == u + 1 && y > 0 {
            cells[(y - 1) * w + x].push(i);
        } else if v != u + 1 && x > 0 {
            cells[y * w + x - 1].push(i);
        }
    }
    let mut board = Board::new(BoardKind::DotGrid, h, w, Uniqueness::NotApplicable);
    for (y, row) in clues.iter().enumerate() {
        for (x, clue) in row.iter().enumerate() {
            if let Some(n) = clue {
                let at = Point {
                    y: 2 * y + 1,
                    x: 2 * x + 1,
                };
                board.push(number_clue(y, x, *n));
                if *n == -1 {
                    continue;
                }
                let adjacent = &cells[y * w + x];
                model.add_rule(
                    format!("{} 行 {} 列の「{n}」の周りには線が {n} 本。", y + 1, x + 1),
                    Some(at.item(HIGHLIGHT_FILL, ItemKind::Fill)),
                    adjacent.clone(),
                    model.count(adjacent).eq(*n),
                );
            }
        }
    }
    for i in 0..(h + 1) * (w + 1) {
        let (y, x) = (i / (w + 1), i % (w + 1));
        let description = if full {
            "2 本（全頂点を通るルール）"
        } else {
            "0 本か 2 本"
        };
        let adjacent = &grid.incident[i];
        let count = model.count(adjacent);
        let expr = if full {
            count.eq(2)
        } else {
            count.eq(0) | count.eq(2)
        };
        model.add_rule(
            format!(
                "上から {}、左から {} 番目の頂点に接する線は {description}。",
                y + 1,
                x + 1
            ),
            Some(Point { y: 2 * y, x: 2 * x }.item(REASON, ItemKind::Circle)),
            adjacent.clone(),
            expr,
        );
    }

    let presentation = display::presentation(full, &grid.edges);
    grid.finish(model, single_loop_rule(), presentation, board, options)
}
