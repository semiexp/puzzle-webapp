use crate::display::{Colors, Presentation, Target};
use crate::model::Point;
use cspuz_solver_backend::board::ItemKind;

pub(super) fn presentation(full: bool, edges: &[Point]) -> Presentation {
    Presentation {
        puzzle: "slitherlink",
        title: if full {
            "フルループ"
        } else {
            "スリザーリンク"
        },
        unit: "辺",
        colors: Colors::STANDARD,
        legend: "線あり ━ ／ 線なし ×",
        targets: edges.iter().copied().map(edge).collect(),
        path_premise: Some(crate::puzzles::line_premise),
    }
}

fn edge(at: Point) -> Target {
    let direction = if at.y % 2 == 0 { "右" } else { "下" };
    let label = format!(
        "{} 行 {} 列の頂点から{direction}の辺",
        at.y / 2 + 1,
        at.x / 2 + 1
    );
    Target::edge(at, label, ItemKind::BoldWall, ItemKind::Cross)
}
