pub mod heyawake;
pub mod slitherlink;
pub mod yajilin;

use crate::display::{CLUE_COLOR, DisplayRule, Premise, REASON, Target};
use cspuz_solver_backend::board::{Item, ItemKind};

fn number_clue(y: usize, x: usize, number: i32) -> Item {
    let kind = if number == -1 {
        ItemKind::Text("?")
    } else {
        ItemKind::Num(number)
    };
    Item::cell(y, x, CLUE_COLOR, kind)
}

fn single_loop_rule() -> DisplayRule {
    DisplayRule {
        label: "すべての線は一つのループを作る。線を少なくとも 1 本使い、各頂点に接する線は 0 本か 2 本。".into(),
        highlight: None,
    }
}

pub(crate) fn line_premise(target: &Target, length: usize) -> Premise {
    Premise {
        label: format!(
            "{}（○）を含む一続きの線。{} 辺をまとめて仮定。",
            target.label, length
        ),
        marker: Some(target.at.item(REASON, ItemKind::SmallCircle)),
    }
}
