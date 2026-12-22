//! Grid geometry and step-dependent premises for puzzles with a single loop.
use crate::display::{DisplayRule, Presentation};
use crate::model::{ModelBuilder, Point, PuzzleModel, SolveOptions};
use crate::single_loop;
use cspuz_rs::graph::Graph;
use cspuz_solver_backend::board::Board;

pub(crate) struct LoopGeometry {
    pub graph: Graph,
    pub incident: Vec<Vec<usize>>,
    pub edges: Vec<Point>,
}

impl LoopGeometry {
    /// Map a row-major grid graph to board coordinates. Vertices are at even
    /// coordinates for Slitherlink and odd coordinates for cell-centred loops.
    pub fn new(graph: Graph, width: usize, offset: usize) -> Self {
        let mut incident = vec![Vec::new(); graph.n_vertices()];
        let mut edges = Vec::new();
        for id in 0..graph.n_edges() {
            let (u, v) = graph[id];
            incident[u].push(id);
            incident[v].push(id);
            edges.push(Point {
                y: u / width + v / width + offset,
                x: u % width + v % width + offset,
            });
        }
        Self {
            graph,
            incident,
            edges,
        }
    }

    pub fn finish(
        self,
        mut model: ModelBuilder,
        loop_display: DisplayRule,
        presentation: Presentation,
        board: Board,
        options: &SolveOptions,
    ) -> Result<PuzzleModel, String> {
        let loop_rule = model.rules.len();
        let (known_lines, premises) = single_loop::add_rule(
            &mut model.solver,
            &self.graph,
            &model.answers,
            (0..self.graph.n_edges()).collect(),
            &mut model.guards,
            &mut model.rules,
            !options.separate_premises.contains(&loop_rule),
        )?;
        model.display_rules.push(loop_display);
        let mut puzzle = model.finish(presentation, board, options)?;
        puzzle.step_context = Box::new(known_lines);
        puzzle.edges = self.edges;
        puzzle.oracle = puzzle.oracle.with_positive_premises(premises);
        Ok(puzzle)
    }
}
