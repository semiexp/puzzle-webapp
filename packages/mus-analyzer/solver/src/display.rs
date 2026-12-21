//! Translate the completed proof into the viewer's puzzle-independent format.
use crate::explain::{Reasons, Status, Step};
use crate::model::{Point, Trace};
use cspuz_solver_backend::board::{Item, ItemKind};
use serde::{Serialize, Serializer};
use serde_json::{Value, json};
use std::collections::HashSet;

pub(crate) const REASON: &str = "#aa6717";
pub(crate) const HIGHLIGHT_FILL: &str = "#ffedc8";
pub(crate) const CLUE_COLOR: &str = "#243c42";

impl Point {
    pub(crate) fn item(self, color: &'static str, kind: ItemKind) -> Item {
        Item {
            y: self.y,
            x: self.x,
            color,
            kind,
        }
    }
}

// The backend exposes its viewer format through to_json().
fn serialize_item_kind<S: Serializer>(kind: &ItemKind, serializer: S) -> Result<S::Ok, S::Error> {
    let value =
        serde_json::from_str::<Value>(&kind.to_json()).map_err(serde::ser::Error::custom)?;
    value.serialize(serializer)
}

fn serialize_optional_item<S: Serializer>(
    item: &Option<Item>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let value = item
        .as_ref()
        .map(|i| serde_json::from_str::<Value>(&i.to_json()))
        .transpose()
        .map_err(serde::ser::Error::custom)?;
    value.serialize(serializer)
}

#[derive(Serialize)]
pub(crate) struct Appearance {
    #[serde(serialize_with = "serialize_item_kind")]
    pub item: ItemKind,
    pub label: &'static str,
}

#[derive(Serialize)]
pub(crate) struct Target {
    pub at: Point,
    pub label: String,
    pub on: Appearance,
    pub off: Appearance,
}

impl Target {
    pub(crate) fn shading(at: Point, black: ItemKind, white: ItemKind) -> Self {
        Self {
            at,
            label: format!("{} 行 {} 列のマス", at.y / 2 + 1, at.x / 2 + 1),
            on: Appearance {
                item: black,
                label: "黒マス",
            },
            off: Appearance {
                item: white,
                label: "白マス",
            },
        }
    }

    pub fn edge(at: Point, label: String, line_item: ItemKind, absent_item: ItemKind) -> Self {
        Self {
            at,
            label,
            on: Appearance {
                item: line_item,
                label: "線あり",
            },
            off: Appearance {
                item: absent_item,
                label: "線なし",
            },
        }
    }
}

#[derive(Serialize)]
pub(crate) struct Colors {
    pub current: &'static str,
    pub reason: &'static str,
    pub previous: &'static str,
}

impl Colors {
    pub const STANDARD: Self = Self {
        current: "#006e68",
        reason: REASON,
        previous: "#3c5156",
    };
}

pub(crate) struct Presentation {
    pub puzzle: &'static str,
    pub title: &'static str,
    pub unit: &'static str,
    pub legend: &'static str,
    pub colors: Colors,
    pub targets: Vec<Target>,
    pub path_premise: Option<PathPremise>,
}

#[derive(Serialize)]
pub struct DisplayRule {
    pub label: String,
    #[serde(serialize_with = "serialize_optional_item")]
    pub highlight: Option<Item>,
}

pub(crate) type PathPremise = fn(&Target, usize) -> Premise;

#[derive(Serialize)]
pub(crate) struct Premise {
    pub label: String,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "serialize_optional_item"
    )]
    pub marker: Option<Item>,
}

#[derive(Serialize)]
struct StepView<'a> {
    #[serde(flatten)]
    proof: &'a Step,
    premises: Vec<Premise>,
}

fn premises(
    reasons: &Reasons,
    targets: &[Target],
    known: &[Option<bool>],
    path_premise: Option<PathPremise>,
) -> Vec<Premise> {
    let mut result = Vec::new();
    let mut grouped = HashSet::new();
    if let Some(path_premise) = path_premise {
        for path in &reasons.paths {
            result.push(path_premise(&targets[path[0]], path.len()));
            grouped.extend(path.iter().copied());
        }
    }
    for &id in &reasons.known {
        if !grouped.contains(&id) {
            let target = &targets[id];
            let appearance = if known[id].expect("premise was proved in an earlier step") {
                &target.on
            } else {
                &target.off
            };
            result.push(Premise {
                label: format!("{}は{}。", target.label, appearance.label),
                marker: None,
            });
        }
    }
    result
}

#[derive(Serialize)]
struct ViewerTrace<'a> {
    version: u8,
    puzzle: &'static str,
    display: Value,
    board: &'a Value,
    targets: &'a [Target],
    rules: &'a [DisplayRule],
    status: Status,
    steps: Vec<StepView<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    conflict: Option<&'a Reasons>,
}

impl Serialize for Trace {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let display = &self.presentation;
        let targets = &display.targets;
        let mut known = vec![None; targets.len()];
        let mut steps = Vec::with_capacity(self.analysis.steps.len());
        for proof in &self.analysis.steps {
            steps.push(StepView {
                proof,
                premises: premises(&proof.reasons, targets, &known, display.path_premise),
            });
            for fact in &proof.conclusions {
                known[fact.id] = Some(fact.value);
            }
        }
        ViewerTrace {
            version: 2,
            puzzle: display.puzzle,
            display: json!({
                "title": display.title,
                "unit": display.unit,
                "legend": display.legend,
                "colors": display.colors
            }),
            board: &self.board,
            targets,
            rules: &self.rules,
            status: self.analysis.status,
            steps,
            conflict: self.analysis.conflict.as_ref(),
        }
        .serialize(serializer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_is_shown_once_at_its_representative_and_false_premise_is_a_cross() {
        let targets = [
            Point { y: 0, x: 1 },
            Point { y: 1, x: 2 },
            Point { y: 2, x: 1 },
        ]
        .map(|at| {
            Target::edge(
                at,
                format!("辺 ({}, {})", at.y, at.x),
                ItemKind::Line,
                ItemKind::Cross,
            )
        });
        let reasons = Reasons {
            known: vec![0, 1, 2],
            paths: vec![vec![1, 0]],
            rules: vec![],
        };
        let shown = premises(
            &reasons,
            &targets,
            &[Some(true), Some(true), Some(false)],
            Some(crate::puzzles::line_premise),
        );
        assert_eq!(shown.len(), 2);
        let marker = shown[0].marker.as_ref().unwrap();
        assert_eq!((marker.y, marker.x), (1, 2));
        assert_eq!(marker.kind, ItemKind::SmallCircle);
        assert!(shown[0].label.contains("辺 (1, 2)"));
        assert!(shown[0].label.contains("2 辺"));
        assert!(shown[1].marker.is_none());
        assert_eq!(shown[1].label, "辺 (2, 1)は線なし。");
    }
}
