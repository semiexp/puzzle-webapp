mod chains;

use crate::display::{CLUE_COLOR, Colors, HIGHLIGHT_FILL, Premise, Presentation, REASON, Target};
use crate::model::{ModelBuilder, Point, PuzzleModel, SolveOptions, Trace};
use cspuz_rs::graph::{
    BoolInnerGridEdgesModel, GridNeighborhood, active_vertices_connected, borders_to_rooms,
    grid_graph,
};
use cspuz_rs::solver::{FALSE, any};
use cspuz_solver_backend::Uniqueness;
use cspuz_solver_backend::board::{Board, BoardKind, Item, ItemKind};

pub fn solve(borders: &BoolInnerGridEdgesModel, clues: &[Option<i32>]) -> Result<Trace, String> {
    build(borders, clues, &SolveOptions::default())?.solve(Default::default())
}

fn cell(id: usize, width: usize) -> Point {
    Point {
        y: 2 * (id / width) + 1,
        x: 2 * (id % width) + 1,
    }
}

fn position(id: usize, width: usize) -> String {
    format!("{} 行 {} 列", id / width + 1, id % width + 1)
}

fn chain_premise(target: &Target, length: usize) -> Premise {
    Premise {
        label: format!(
            "{}（○）を含む、斜めにつながる黒マス {length} 個の壁。",
            target.label
        ),
        marker: Some(target.at.item(REASON, ItemKind::SmallCircle)),
    }
}

// Two consecutive borders along a line delimit the shortest run of white
// cells that would cross both. The cells just outside both borders count.
fn add_border_runs(
    model: &mut ModelBuilder,
    width: usize,
    start: usize,
    stride: usize,
    borders: impl Iterator<Item = bool>,
) {
    let mut previous = None;
    for (i, border) in borders.enumerate() {
        if !border {
            continue;
        }
        if let Some(first) = previous {
            let scope: Vec<_> = (first..=i + 1).map(|j| start + j * stride).collect();
            let a = scope[0];
            let b = start + (i + 1) * stride;
            let expr = any(scope.iter().map(|&id| &model.answers[id]));
            let end = cell(b, width);
            let line = cell(a, width).item(REASON, ItemKind::LineTo(end.y as i32, end.x as i32));
            let label = format!(
                "{}から{}まで一直線に白マスが続くと部屋の境界を 2 回越えるので、この区間に黒マスが必要。",
                position(a, width),
                position(b, width)
            );
            model.add_rule(label, Some(line), scope, expr);
        }
        previous = Some(i);
    }
}

pub fn build(
    borders: &BoolInnerGridEdgesModel,
    clues: &[Option<i32>],
    options: &SolveOptions,
) -> Result<PuzzleModel, String> {
    if borders.vertical.is_empty() {
        return Err("へやわけの盤面には 1 行以上必要です。".into());
    }
    let (h, w) = borders.base_shape();
    if borders.horizontal.len() != h - 1
        || borders.horizontal.iter().any(|r| r.len() != w)
        || borders.vertical.iter().any(|r| r.len() != w - 1)
    {
        return Err("部屋境界の配列のサイズが一致しません。".into());
    }
    let rooms = borders_to_rooms(borders);
    if rooms.len() != clues.len() || clues.iter().flatten().any(|&n| n < -1) {
        return Err("各部屋に 0 以上の数字、?（-1）、または null を指定してください。".into());
    }

    let mut board = Board::new(BoardKind::Grid, h, w, Uniqueness::NotApplicable);
    board.add_borders(borders, CLUE_COLOR);
    let mut model = ModelBuilder::new(h * w)?;
    let mut room_ids = vec![0; h * w];
    let mut room_rules = vec![None; rooms.len()];
    for (room_id, (room, &clue)) in rooms.iter().zip(clues).enumerate() {
        for &(y, x) in room {
            room_ids[y * w + x] = room_id;
        }
        let Some(n) = clue else { continue };
        let (y, x) = room[0];
        if n == -1 {
            board.push(Item::cell(y, x, "black", ItemKind::Text("?")));
            continue;
        }
        board.push(Item::cell(y, x, "black", ItemKind::NumUpperLeft(n)));
        let scope: Vec<_> = room.iter().map(|&(y, x)| y * w + x).collect();
        let expr = if n as usize > scope.len() {
            FALSE
        } else {
            model.count(&scope).eq(n)
        };
        model.add_rule(
            format!(
                "{}の「{n}」の部屋には黒マスが {n} 個。",
                position(y * w + x, w)
            ),
            Some(Item::cell(y, x, HIGHLIGHT_FILL, ItemKind::Fill)),
            scope,
            expr,
        );
        room_rules[room_id] = Some(model.rules.len() - 1);
    }

    let graph = grid_graph((h, w), GridNeighborhood::Orthogonal);
    let mut adjacent = vec![Vec::new(); h * w];
    // Treat the elementary exclusion as background, so choosing a room
    // pattern also whitens the neighbors of every black cell it determines.
    for i in 0..graph.n_edges() {
        let (a, b) = graph[i];
        adjacent[a].push(b);
        adjacent[b].push(a);
        model
            .solver
            .add_expr(!(&model.answers[a] & &model.answers[b]));
    }
    for (y, row) in borders.vertical.iter().enumerate() {
        add_border_runs(&mut model, w, y * w, 1, row.iter().copied());
    }
    for x in 0..w {
        add_border_runs(
            &mut model,
            w,
            x,
            w,
            borders.horizontal.iter().map(|row| row[x]),
        );
    }
    // An edge outside this cell guarantees another white cell, because
    // adjacent black cells are forbidden by the background. An isolated
    // white cell would therefore violate white connectivity. Do not add
    // this shortcut on tiny boards where a single white cell can be valid.
    let mut bundled = vec![false; rooms.len()];
    for (id, neighbors) in adjacent.into_iter().enumerate() {
        if graph.n_edges() == neighbors.len() || neighbors.is_empty() {
            continue;
        }
        let expr = any(neighbors.iter().map(|&v| !&model.answers[v]));
        let room = room_ids[id];
        // Bundle only tests whose entire neighborhood belongs to this room.
        // The room guard never enables the full connectivity constraint.
        if let Some(rule) = room_rules[room] {
            if neighbors.iter().all(|&v| room_ids[v] == room) {
                model.solver.add_expr(model.guards[rule].imp(&expr));
                bundled[room] = true;
            }
        }
        model.add_rule(
            format!(
                "{}の白マスを孤立させないため、隣接マスのどれかは白。",
                position(id, w)
            ),
            Some(cell(id, w).item(REASON, ItemKind::Circle)),
            neighbors,
            expr,
        );
    }
    for (room, &rule) in room_rules.iter().enumerate() {
        if bundled[room] {
            model.display_rules[rule.unwrap()]
                .label
                .push_str("部屋内で白1マスを囲まない配置を考える。");
        }
    }
    let connectivity_rule = model.rules.len();
    let guard = model.rule_guard(
        "すべての白マスは縦横につながる。".into(),
        None,
        (0..h * w).collect(),
    );
    // Prefer the small, explicit rules (weight 1) before global connectivity.
    // ModelBuilder::finish still permits an explicit rule_weights override.
    model.rules[connectivity_rule].weight = 4;
    // With the guard off this rule imposes no connectivity restriction.
    active_vertices_connected(
        &mut model.solver,
        model.answers.iter().map(|v| &guard & !v),
        &graph,
    );

    let presentation = Presentation {
        puzzle: "heyawake",
        title: "へやわけ",
        unit: "マス",
        legend: "黒マス ■ ／ 白マス • ／ 背景：黒マス同士は縦横に隣接しない",
        colors: Colors {
            current: "rgba(0, 110, 104, var(--mark-opacity, 0.45))",
            reason: "rgba(170, 103, 23, var(--mark-opacity, 0.45))",
            previous: "rgba(60, 81, 86, var(--mark-opacity, 0.45))",
        },
        targets: (0..h * w)
            .map(|id| Target::shading(cell(id, w), ItemKind::Block, ItemKind::Dot))
            .collect(),
        path_premise: Some(chain_premise),
    };
    let chains = (!options.separate_premises.contains(&connectivity_rule))
        .then(|| chains::BlackChains::build(&mut model, h, w, connectivity_rule));
    let mut puzzle = model.finish(presentation, board, options)?;
    if let Some((context, premises)) = chains {
        puzzle.oracle = puzzle.oracle.with_positive_premises(premises);
        puzzle.step_context = Box::new(context);
    }
    Ok(puzzle)
}
