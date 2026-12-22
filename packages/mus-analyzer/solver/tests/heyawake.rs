#[path = "heyawake/support.rs"]
mod support;

use cspuz_rs::graph::BoolInnerGridEdgesModel;
use cspuz_rs_puzzles::puzzles::heyawake as reference;
use solver::explain::Status;
use solver::explain::oracle::{Literal, Oracle, Probe};
use solver::explain::{Fact, Reasons};
use solver::model::SolveOptions;
use solver::puzzles::heyawake;

fn literal(id: usize, value: bool) -> Literal {
    Literal::Answer(Fact { id, value })
}

fn blank(h: usize, w: usize) -> BoolInnerGridEdgesModel {
    BoolInnerGridEdgesModel {
        horizontal: vec![vec![false; w]; h - 1],
        vertical: vec![vec![false; w - 1]; h],
    }
}

fn verify(borders: &BoolInnerGridEdgesModel, clues: &[Option<i32>], status: Status) {
    let trace = heyawake::solve(borders, clues).unwrap();
    assert_eq!(trace.analysis.status, status);
    let mut model = heyawake::build(borders, clues, &SolveOptions::default()).unwrap();
    support::verify(&mut model, &trace.analysis);
    let reference = reference::solve_heyawake(borders, clues);
    if let Some(grid) = reference {
        let expected: Vec<_> = grid.into_iter().flatten().collect();
        let mut known = vec![None; expected.len()];
        for step in &trace.analysis.steps {
            for fact in &step.conclusions {
                known[fact.id] = Some(fact.value);
            }
        }
        assert_eq!(known, expected);
    } else {
        assert_eq!(status, Status::Unsatisfiable);
    }
}

#[test]
fn two_crossings_require_black_in_both_orientations() {
    for borders in [
        BoolInnerGridEdgesModel {
            horizontal: vec![],
            vertical: vec![vec![true, false, true]],
        },
        BoolInnerGridEdgesModel {
            horizontal: vec![vec![true], vec![false], vec![true]],
            vertical: vec![vec![]; 4],
        },
    ] {
        verify(
            &borders,
            &[Some(0), Some(0), Some(0)],
            Status::Unsatisfiable,
        );
        verify(&borders, &[None, Some(-1), None], Status::Multiple);
    }
}

#[test]
fn consecutive_border_runs_highlight_both_endpoints_in_each_orientation() {
    let walls = vec![false, true, false, true, true];
    let horizontal = BoolInnerGridEdgesModel {
        horizontal: vec![],
        vertical: vec![walls.clone()],
    };
    let vertical = BoolInnerGridEdgesModel {
        horizontal: walls.into_iter().map(|wall| vec![wall]).collect(),
        vertical: vec![vec![]; 6],
    };
    for (borders, expected) in [
        (horizontal, [(1, 3, 1, 9), (1, 7, 1, 11)]),
        (vertical, [(3, 1, 9, 1), (7, 1, 11, 1)]),
    ] {
        let trace = serde_json::to_value(heyawake::solve(&borders, &[None; 4]).unwrap()).unwrap();
        let segments: Vec<_> = trace["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|rule| &rule["highlight"])
            .filter(|mark| mark["item"]["kind"] == "lineTo")
            .map(|mark| {
                serde_json::json!([
                    mark["y"],
                    mark["x"],
                    mark["item"]["destY"],
                    mark["item"]["destX"]
                ])
            })
            .collect();
        assert_eq!(serde_json::json!(segments), serde_json::json!(expected));
    }
}

#[test]
fn single_cell_accepts_unknown_zero_and_one_and_explains_impossible_counts() {
    let borders = BoolInnerGridEdgesModel {
        horizontal: vec![],
        vertical: vec![vec![]],
    };
    for (clue, status) in [
        (None, Status::Multiple),
        (Some(-1), Status::Multiple),
        (Some(0), Status::Solved),
        (Some(1), Status::Solved),
        (Some(2), Status::Unsatisfiable),
    ] {
        verify(&borders, &[clue], status);
    }
}

#[test]
fn adjacency_is_background_but_connectivity_and_counts_are_not() {
    let mut model = heyawake::build(&blank(3, 3), &[Some(0)], &SolveOptions::default()).unwrap();
    assert!(matches!(
        model.oracle.probe(&[literal(0, true), literal(1, true)]),
        Probe::Unsat { .. }
    ));
    // Four black neighbors isolate the white centre. This is allowed until
    // an explicit isolation, room-pattern, or connectivity rule is selected.
    let query = [
        literal(1, true),
        literal(3, true),
        literal(5, true),
        literal(7, true),
    ];
    assert!(matches!(model.oracle.probe(&query), Probe::Sat(_)));
    let mut query = query.to_vec();
    query.push(Literal::Rule(model.rules.len() - 1));
    assert!(matches!(model.oracle.probe(&query), Probe::Unsat { .. }));
}

#[test]
fn room_pattern_combines_count_and_internal_isolation_without_global_rule() {
    let mut model = heyawake::build(&blank(3, 3), &[Some(4)], &SolveOptions::default()).unwrap();
    // A 3 x 3 room filling the board has the familiar four-corner pattern.
    for id in 0..9 {
        let black = [0, 2, 6, 8].contains(&id);
        assert!(matches!(
            model.oracle.probe(&[Literal::Rule(0), literal(id, !black)]),
            Probe::Unsat { .. }
        ));
    }
}

#[test]
fn diagonal_groups_are_guarded_step_local_and_do_not_assert_answer_equalities() {
    let borders = blank(4, 4);
    let mut model = heyawake::build(&borders, &[None], &SolveOptions::default()).unwrap();
    let conn = model.rules.len() - 1;
    let query = [Literal::Rule(conn), literal(0, true), literal(5, false)];
    assert!(matches!(model.oracle.probe(&query), Probe::Sat(_)));
    let mut known = vec![None; 16];
    known[0] = Some(true);
    known[5] = Some(true);
    known[10] = Some(false);
    model.step_context.replay_update(&mut model.oracle, &known);
    assert!(matches!(model.oracle.probe(&query), Probe::Unsat { .. }));
    assert!(matches!(model.oracle.probe(&query[1..]), Probe::Sat(_)));
    assert!(matches!(
        model
            .oracle
            .probe(&[Literal::Rule(conn), literal(0, false), literal(5, false)]),
        Probe::Sat(_)
    ));
    assert!(matches!(
        model.oracle.probe(&[
            Literal::Rule(conn),
            literal(0, true),
            literal(10, false),
            literal(15, false)
        ]),
        Probe::Sat(_)
    ));
    let mut reasons = Reasons {
        rules: vec![conn],
        known: vec![5, 10],
        paths: vec![],
    };
    model.step_context.describe(&mut reasons);
    assert_eq!(reasons.known, vec![0, 5, 10]);
    assert_eq!(reasons.paths, vec![vec![5, 0]]);
    let mut local = Reasons {
        rules: vec![0],
        known: vec![5, 10],
        paths: vec![],
    };
    model.step_context.describe(&mut local);
    assert!(local.paths.is_empty());
    assert_eq!(local.known, vec![5, 10]);

    let options = SolveOptions {
        separate_premises: vec![conn],
        rule_weights: [(conn, 0)].into(),
        ..Default::default()
    };
    let mut separate = heyawake::build(&borders, &[None], &options).unwrap();
    assert_eq!(separate.rules[conn].weight, 0);
    separate
        .step_context
        .replay_update(&mut separate.oracle, &known);
    assert!(matches!(separate.oracle.probe(&query), Probe::Sat(_)));
}

// Deliberately independent of the CSP encoding: inspect a complete coloring.
fn valid(b: &BoolInnerGridEdgesModel, clues: &[Option<i32>], bits: usize) -> bool {
    let (h, w) = b.base_shape();
    let black = |id: usize| bits & (1 << id) != 0;
    let mut adjacent = vec![Vec::new(); h * w];
    for y in 0..h {
        for x in 0..w {
            let id = y * w + x;
            for other in [(x + 1 < w).then_some(id + 1), (y + 1 < h).then_some(id + w)]
                .into_iter()
                .flatten()
            {
                if black(id) && black(other) {
                    return false;
                }
                adjacent[id].push(other);
                adjacent[other].push(id);
            }
        }
    }
    let whites: Vec<_> = (0..h * w).filter(|&id| !black(id)).collect();
    if let Some(&first) = whites.first() {
        let mut reached = vec![first];
        let mut i = 0;
        while i < reached.len() {
            for &v in &adjacent[reached[i]] {
                if !black(v) && !reached.contains(&v) {
                    reached.push(v);
                }
            }
            i += 1;
        }
        if reached.len() != whites.len() {
            return false;
        }
    }
    for y in 0..h {
        let mut crossings = 0;
        for x in 0..w {
            if black(y * w + x) {
                crossings = 0;
            } else if x > 0 && !black(y * w + x - 1) && b.vertical[y][x - 1] {
                crossings += 1;
            }
            if crossings >= 2 {
                return false;
            }
        }
    }
    for x in 0..w {
        let mut crossings = 0;
        for y in 0..h {
            if black(y * w + x) {
                crossings = 0;
            } else if y > 0 && !black((y - 1) * w + x) && b.horizontal[y - 1][x] {
                crossings += 1;
            }
            if crossings >= 2 {
                return false;
            }
        }
    }
    cspuz_rs::graph::borders_to_rooms(b)
        .iter()
        .zip(clues)
        .all(|(room, clue)| {
            clue.is_none_or(|n| {
                n < 0 || room.iter().filter(|&&(y, x)| black(y * w + x)).count() == n as usize
            })
        })
}

#[test]
fn complete_small_board_solution_sets_are_preserved() {
    let mut checked = 0;
    for h in 1..=3 {
        for w in 1..=3 {
            let edges = (h - 1) * w + h * (w - 1);
            let all = (1usize << edges) - 1;
            let masks: Vec<_> = if edges <= 7 {
                (0..=all).collect()
            } else {
                (0..16)
                    .map(|i| {
                        if i == 0 {
                            0
                        } else if i == 1 {
                            all
                        } else {
                            (i * 137 + 71) & all
                        }
                    })
                    .collect()
            };
            for mask in masks {
                let mut b = blank(h, w);
                for (i, wall) in b
                    .horizontal
                    .iter_mut()
                    .flatten()
                    .chain(b.vertical.iter_mut().flatten())
                    .enumerate()
                {
                    *wall = mask & (1 << i) != 0;
                }
                let rooms = cspuz_rs::graph::borders_to_rooms(&b);
                for mode in 0..3 {
                    let clues: Vec<_> = rooms
                        .iter()
                        .enumerate()
                        .map(|(i, r)| match mode {
                            0 => None,
                            1 => Some((r.len() / 2) as i32),
                            _ => {
                                if i % 2 == 0 {
                                    Some(-1)
                                } else {
                                    Some(0)
                                }
                            }
                        })
                        .collect();
                    let mut model = heyawake::build(&b, &clues, &SolveOptions::default()).unwrap();
                    let rules: Vec<_> = (0..model.rules.len()).map(Literal::Rule).collect();
                    for bits in 0..1 << h * w {
                        let mut query = rules.clone();
                        query.extend((0..h * w).map(|id| literal(id, bits & (1 << id) != 0)));
                        let sat = matches!(model.oracle.probe(&query), Probe::Sat(_));
                        assert_eq!(
                            sat,
                            valid(&b, &clues, bits),
                            "{h}x{w}, walls {mask}, mode {mode}, cells {bits}"
                        );
                        checked += 1;
                    }
                }
            }
        }
    }
    eprintln!("checked {checked} complete colorings against direct Heyawake rules");
}
