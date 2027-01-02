use crate::SolveResult;
use cspuz_rs::graph::{self, BoolGridEdges};
use cspuz_rs::solver::{BoolVarArray2D, OwnedPartialModel, Solver, bool_constant};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Direction {
    Up,
    Right,
    Down,
    Left,
}

#[derive(Deserialize)]
enum Clue {
    #[serde(rename = "?")]
    Unknown,
    #[serde(untagged)]
    Arrow { direction: Direction, count: u8 },
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mark {
    Black,
    White,
}

#[derive(Deserialize)]
struct Entry {
    mark: Option<Mark>,
    right: Option<bool>,
    down: Option<bool>,
}

#[derive(Deserialize)]
pub(crate) struct Input {
    width: usize,
    height: usize,
    clues: Vec<Option<Clue>>,
    answer: Option<Vec<Entry>>,
}

impl Input {
    fn validate(&self) -> Result<(), &'static str> {
        if !(2..=30).contains(&self.width) || !(2..=30).contains(&self.height) {
            return Err("invalid board dimensions");
        }
        let size = self.width * self.height;
        if self.clues.len() != size {
            return Err("invalid clue count");
        }
        if let Some(answer) = &self.answer {
            if answer.len() != size {
                return Err("invalid answer length");
            }
            for (i, cell) in answer.iter().enumerate() {
                if (cell.right.is_some() && (i + 1) % self.width == 0)
                    || (cell.down.is_some() && i + self.width >= size)
                {
                    return Err("edge extends outside board");
                }
            }
        }
        Ok(())
    }
}

struct Variables {
    black: BoolVarArray2D,
    on_loop: BoolVarArray2D,
    edges: BoolGridEdges,
}

impl Variables {
    fn new(solver: &mut Solver, height: usize, width: usize) -> Self {
        let black = solver.bool_var_2d((height, width));
        let edges = BoolGridEdges::new(solver, (height - 1, width - 1));
        let on_loop = graph::single_cycle_grid_edges(solver, &edges);
        solver.add_expr(on_loop.any());
        solver.add_expr(!black.conv2d_and((1, 2)));
        solver.add_expr(!black.conv2d_and((2, 1)));
        Self {
            black,
            on_loop,
            edges,
        }
    }

    // Keep each clue independent so other operations can choose which constraints to apply.
    fn constrain_cell(&self, solver: &mut Solver, pos: (usize, usize), clue: Option<&Clue>) {
        let Some(clue) = clue else {
            solver.add_expr(self.black.at(pos).iff(!self.on_loop.at(pos)));
            return;
        };
        solver.add_expr(!self.black.at(pos));
        solver.add_expr(!self.on_loop.at(pos));
        if let Clue::Arrow { direction, count } = clue {
            let (y, x) = pos;
            let ray = match direction {
                Direction::Up => self.black.slice_fixed_x((..y, x)),
                Direction::Right => self.black.slice_fixed_y((y, x + 1..)),
                Direction::Down => self.black.slice_fixed_x((y + 1.., x)),
                Direction::Left => self.black.slice_fixed_y((y, ..x)),
            };
            solver.add_expr(ray.count_true().eq(i32::from(*count)));
        }
    }

    fn constrain_entry(&self, solver: &mut Solver, pos: (usize, usize), entry: &Entry) {
        match entry.mark {
            Some(Mark::Black) => solver.add_expr(self.black.at(pos)),
            Some(Mark::White) => solver.add_expr(self.on_loop.at(pos)),
            None => {}
        }
        if let Some(right) = entry.right {
            solver.add_expr(self.edges.horizontal.at(pos).iff(bool_constant(right)));
        }
        if let Some(down) = entry.down {
            solver.add_expr(self.edges.vertical.at(pos).iff(bool_constant(down)));
        }
    }

    fn facts(&self, model: &OwnedPartialModel) -> Facts {
        let edges = model.get(&self.edges);
        Facts {
            black: model.get(&self.black),
            horizontal: edges.horizontal,
            vertical: edges.vertical,
        }
    }
}

type Grid = Vec<Vec<Option<bool>>>;

#[derive(Serialize)]
pub(super) struct Facts {
    black: Grid,
    horizontal: Grid,
    vertical: Grid,
}

impl Facts {
    fn complete(&self) -> bool {
        [&self.black, &self.horizontal, &self.vertical]
            .into_iter()
            .flatten()
            .flatten()
            .all(Option::is_some)
    }
}

fn build_model(input: &Input) -> Result<(Solver<'static>, Variables), &'static str> {
    input.validate()?;
    let mut solver = Solver::new();
    let vars = Variables::new(&mut solver, input.height, input.width);
    for (i, clue) in input.clues.iter().enumerate() {
        let pos = (i / input.width, i % input.width);
        vars.constrain_cell(&mut solver, pos, clue.as_ref());
        if let Some(answer) = &input.answer {
            vars.constrain_entry(&mut solver, pos, &answer[i]);
        }
    }
    Ok((solver, vars))
}

pub(super) fn solve(input: &Input) -> Result<SolveResult<Facts>, &'static str> {
    let (mut solver, vars) = build_model(input)?;
    solver.add_answer_key_bool(&vars.black);
    solver.add_answer_key_bool(&vars.edges.horizontal);
    solver.add_answer_key_bool(&vars.edges.vertical);
    let Some(model) = solver.irrefutable_facts() else {
        return Ok(SolveResult::Unsatisfiable);
    };
    let facts = vars.facts(&model);
    Ok(SolveResult::Solved {
        unique: facts.complete(),
        facts,
    })
}
