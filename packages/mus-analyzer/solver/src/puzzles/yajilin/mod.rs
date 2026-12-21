mod display;
use super::{number_clue, single_loop_rule};
use crate::display::{CLUE_COLOR, HIGHLIGHT_FILL, REASON};
use crate::loop_puzzle::LoopGeometry;
use crate::model::{ModelBuilder, Point, PuzzleModel, SolveOptions, Trace};
use cspuz_rs::graph::{Graph, GridNeighborhood, grid_graph};
use cspuz_rs::items::Arrow;
use cspuz_rs::solver::FALSE;
use cspuz_solver_backend::Uniqueness;
use cspuz_solver_backend::board::{Board, BoardKind, Item, ItemKind};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(remote = "Arrow", rename_all = "snake_case")]
enum Direction {
    Unspecified,
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Clue {
    #[serde(with = "Direction")]
    pub direction: Arrow,
    /// -1 is a question mark (a blocked clue cell without a count).
    pub count: i32,
}

pub fn solve(clues: &[Vec<Option<Clue>>]) -> Result<Trace, String> {
    solve_with_options(clues, SolveOptions::default())
}

pub fn solve_with_options(
    clues: &[Vec<Option<Clue>>],
    options: SolveOptions,
) -> Result<Trace, String> {
    build(clues, &options)?.solve(options.search)
}

fn center(y: usize, x: usize) -> Point {
    Point {
        y: 2 * y + 1,
        x: 2 * x + 1,
    }
}

pub fn build(clues: &[Vec<Option<Clue>>], options: &SolveOptions) -> Result<PuzzleModel, String> {
    let h = clues.len();
    let w = clues.first().map_or(0, Vec::len);
    if w == 0 || clues.iter().any(|row| row.len() != w) {
        return Err("clues には空でない長方形の配列を指定してください。".into());
    }
    let grid = grid_graph((h, w), GridNeighborhood::Orthogonal);
    let mut graph = Graph::new(h * w);
    for i in 0..grid.n_edges() {
        let (u, v) = grid[i];
        if clues[u / w][u % w].is_none() && clues[v / w][v % w].is_none() {
            graph.add_edge(u, v);
        }
    }
    let grid = LoopGeometry::new(graph, w, 1);
    let mut model = ModelBuilder::new(grid.edges.len())?;
    // Edge IDs come first. Each ordinary cell then gets a single answer ID
    // whose value is true for black and false for a cell visited by the loop.
    let mut black = vec![vec![None; w]; h];
    let mut cells = Vec::new();
    for (y, row) in clues.iter().enumerate() {
        for (x, clue) in row.iter().enumerate() {
            if clue.is_none() {
                black[y][x] = Some(model.answers.len());
                model.answers.push(model.solver.bool_var());
                cells.push(center(y, x));
            }
        }
    }

    let mut board = Board::new(BoardKind::Grid, h, w, Uniqueness::NotApplicable);
    for (y, row) in clues.iter().enumerate() {
        for (x, clue) in row.iter().enumerate() {
            let at = center(y, x);
            let pos = format!("{} 行 {} 列", y + 1, x + 1);
            if let Some(clue) = clue {
                let n = clue.count;
                if n < -1 || (n >= 0 && clue.direction == Arrow::Unspecified) {
                    return Err(format!(
                        "{pos}のヒントには矢印と 0 以上の数字、または ?（-1）を指定してください。"
                    ));
                }
                let (dy, dx, arrow, kind) = match clue.direction {
                    Arrow::Up => (-1, 0, "↑", Some(ItemKind::SideArrowUp)),
                    Arrow::Down => (1, 0, "↓", Some(ItemKind::SideArrowDown)),
                    Arrow::Left => (0, -1, "←", Some(ItemKind::SideArrowLeft)),
                    Arrow::Right => (0, 1, "→", Some(ItemKind::SideArrowRight)),
                    Arrow::Unspecified => (0, 0, "", None),
                };
                if let Some(kind) = kind {
                    board.push(Item::cell(y, x, CLUE_COLOR, kind));
                }
                board.push(number_clue(y, x, n));
                if n >= 0 {
                    let mut scope = Vec::new();
                    let (mut cy, mut cx) = (y, x);
                    while let (Some(ny), Some(nx)) =
                        (cy.checked_add_signed(dy), cx.checked_add_signed(dx))
                    {
                        if ny >= h || nx >= w {
                            break;
                        }
                        if let Some(id) = black[ny][nx] {
                            scope.push(id);
                        }
                        (cy, cx) = (ny, nx);
                    }
                    let expr = if n as usize > scope.len() {
                        FALSE
                    } else {
                        model.count(&scope).eq(n)
                    };
                    model.add_rule(
                        format!("{pos}の「{arrow}{n}」が指す方向には黒マスが {n} 個。"),
                        Some(at.item(HIGHLIGHT_FILL, ItemKind::Fill)),
                        scope,
                        expr,
                    );
                }
            } else {
                let id = black[y][x].unwrap();
                let mut scope = grid.incident[y * w + x].clone();
                let degree = model.count(&scope);
                let expr = (!&model.answers[id]).imp(degree.eq(2));
                scope.push(id);
                model.add_rule(
                    format!("{pos}のマスが白なら、線がちょうど 2 本接する。"),
                    Some(at.item(HIGHLIGHT_FILL, ItemKind::Fill)),
                    scope,
                    expr,
                );
            }
        }
    }
    for edge in 0..grid.graph.n_edges() {
        let (u, v) = grid.graph[edge];
        let a = black[u / w][u % w].unwrap();
        let b = black[v / w][v % w].unwrap();
        // A line makes both endpoints white even when no rule is selected.
        model
            .solver
            .add_expr(model.answers[edge].imp(!&model.answers[a] & !&model.answers[b]));
        model.add_rule(
            format!(
                "{} 行 {} 列と {} 行 {} 列のマスを両方黒くはできない。",
                u / w + 1,
                u % w + 1,
                v / w + 1,
                v % w + 1
            ),
            Some(grid.edges[edge].item(REASON, ItemKind::Circle)),
            vec![a, b],
            !(&model.answers[a] & &model.answers[b]),
        );
    }
    let presentation = display::presentation(&grid.edges, cells);
    grid.finish(model, single_loop_rule(), presentation, board, options)
}
