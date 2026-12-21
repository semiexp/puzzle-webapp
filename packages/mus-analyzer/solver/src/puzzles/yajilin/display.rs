use crate::display::{Colors, Presentation, Target};
use crate::model::Point;
use cspuz_solver_backend::board::ItemKind;

pub(super) fn presentation(edges: &[Point], cells: Vec<Point>) -> Presentation {
    let lines = edges.iter().map(|&at| {
        let direction = if at.y % 2 == 1 { "右" } else { "下" };
        let label = format!(
            "{} 行 {} 列のマスから{direction}の辺",
            (at.y - 1) / 2 + 1,
            (at.x - 1) / 2 + 1
        );
        Target::edge(at, label, ItemKind::Line, ItemKind::Cross)
    });
    let shading = cells
        .into_iter()
        .map(|at| Target::shading(at, ItemKind::Block, ItemKind::Dot));
    Presentation {
        puzzle: "yajilin",
        title: "ヤジリン",
        unit: "項目",
        colors: Colors::STANDARD,
        legend: "線あり ━ ／ 線なし × ／ 黒マス ■ ／ 白マス •",
        targets: lines.chain(shading).collect(),
        path_premise: Some(crate::puzzles::line_premise),
    }
}
