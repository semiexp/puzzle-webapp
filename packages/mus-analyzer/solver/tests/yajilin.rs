mod common;

use cspuz_rs::items::Arrow;
use solver::explain::oracle::{Literal, Oracle, Probe};
use solver::explain::{Fact, Status};
use solver::model::SolveOptions;
use solver::puzzles::yajilin::{self, Clue};

fn clue(direction: Arrow, count: i32) -> Option<Clue> {
    Some(Clue { direction, count })
}

fn compare_with_reference(clues: &[Vec<Option<Clue>>], status: Status) {
    let trace = yajilin::solve(clues).unwrap();
    assert_eq!(trace.analysis.status, status);
    let mut model = yajilin::build(clues, &SolveOptions::default()).unwrap();
    common::verify(&mut model, &trace.analysis, true);

    let arrows: Vec<Vec<_>> = clues
        .iter()
        .map(|row| {
            row.iter()
                .map(|c| c.map(|c| (c.direction, c.count)))
                .collect()
        })
        .collect();
    let (lines, black) = cspuz_rs_puzzles::puzzles::yajilin::solve_yajilin(false, &arrows).unwrap();
    let cells: Vec<_> = clues
        .iter()
        .enumerate()
        .flat_map(|(y, row)| {
            row.iter()
                .enumerate()
                .filter_map(move |(x, clue)| clue.is_none().then_some((y, x)))
        })
        .collect();
    let mut known = vec![None; trace.edges.len() + cells.len()];
    for fact in trace
        .analysis
        .steps
        .iter()
        .flat_map(|step| &step.conclusions)
    {
        known[fact.id] = Some(fact.value);
    }
    for (id, p) in trace.edges.iter().enumerate() {
        let expected = if p.y % 2 == 1 {
            lines.horizontal[p.y / 2][p.x / 2 - 1]
        } else {
            lines.vertical[p.y / 2 - 1][p.x / 2]
        };
        assert_eq!(known[id], expected);
    }
    for (id, &(y, x)) in cells.iter().enumerate() {
        assert_eq!(known[trace.edges.len() + id], black[y][x]);
    }
}

#[test]
fn a_line_requires_white_endpoints_without_selecting_any_rules() {
    // Answer IDs on a 1x2 board are the single edge, the left cell, and the right cell.
    let mut model = yajilin::build(&[vec![None; 2]], &SolveOptions::default()).unwrap();
    for line in [false, true] {
        for left_black in [false, true] {
            for right_black in [false, true] {
                let assumptions = [line, left_black, right_black]
                    .into_iter()
                    .enumerate()
                    .map(|(id, value)| Literal::Answer(Fact { id, value }))
                    .collect::<Vec<_>>();
                let possible = matches!(model.oracle.probe(&assumptions), Probe::Sat(_));
                assert_eq!(
                    possible,
                    !line || (!left_black && !right_black),
                    "{assumptions:?}"
                );
            }
        }
    }
}

#[test]
fn clue_rays_cross_clue_cells_in_all_four_directions() {
    let blocked = clue(Arrow::Unspecified, -1);
    let mut board = vec![
        vec![clue(Arrow::Right, 1), blocked, None, None, None],
        vec![blocked, blocked, blocked, None, None],
    ];
    for dir in [Arrow::Right, Arrow::Down, Arrow::Left, Arrow::Up] {
        for c in board.iter_mut().flatten().flatten() {
            if c.count == 1 {
                c.direction = dir;
            }
        }
        compare_with_reference(&board, Status::Solved);
        board = (0..board[0].len())
            .map(|x| board.iter().rev().map(|row| row[x]).collect())
            .collect();
    }
}

#[test]
fn multiple_solutions_report_only_common_edges_and_cells() {
    compare_with_reference(&vec![vec![None; 3]; 3], Status::Multiple);
}

#[test]
fn impossible_boards_return_replayable_conflicts() {
    let blocked = clue(Arrow::Unspecified, -1);
    for board in [
        vec![vec![blocked]],                                       // no edges or cells
        vec![vec![None; 4]], // a line of cells cannot form a loop
        vec![vec![clue(Arrow::Up, 1), None, None], vec![None; 3]], // empty clue ray
        vec![vec![None, None, blocked, None, None]; 2], // two separate loops required
        vec![vec![blocked, blocked, None, None], vec![None; 4]], // adjacent forced black cells
    ] {
        let trace = yajilin::solve(&board).unwrap();
        assert_eq!(trace.analysis.status, Status::Unsatisfiable);
        let mut model = yajilin::build(&board, &SolveOptions::default()).unwrap();
        common::verify(&mut model, &trace.analysis, true);
    }
}
