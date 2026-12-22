use crate::model::{PuzzleModel, SolveOptions};
use crate::puzzles::{heyawake, slitherlink, yajilin};
use cspuz_rs::graph::BoolInnerGridEdgesModel;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(remote = "BoolInnerGridEdgesModel")]
struct RoomBorders {
    horizontal: Vec<Vec<bool>>,
    vertical: Vec<Vec<bool>>,
}

#[derive(Deserialize)]
#[serde(tag = "puzzle", rename_all = "snake_case")]
pub enum Puzzle {
    Heyawake {
        #[serde(with = "RoomBorders")]
        borders: BoolInnerGridEdgesModel,
        clues: Vec<Option<i32>>,
    },
    Slitherlink {
        #[serde(default)]
        full: bool,
        clues: Vec<Vec<Option<i32>>>,
    },
    Yajilin {
        #[serde(default)]
        outside: bool,
        clues: Vec<Vec<Option<yajilin::Clue>>>,
    },
}

impl Puzzle {
    pub fn from_url(url: &str) -> Result<Self, String> {
        use cspuz_rs_puzzles::puzzles as codecs;
        if let Some((full, clues)) = codecs::slitherlink::deserialize_problem(url) {
            Ok(Self::Slitherlink { full, clues })
        } else if let Some((outside, clues)) = codecs::yajilin::deserialize_problem(url) {
            let clues = clues
                .into_iter()
                .map(|row| {
                    row.into_iter()
                        .map(|cell| {
                            cell.map(|(direction, count)| yajilin::Clue { direction, count })
                        })
                        .collect()
                })
                .collect();
            Ok(Self::Yajilin { outside, clues })
        } else if let Some(body) =
            cspuz_rs::serializer::strip_prefix(url).and_then(|s| s.strip_prefix("heyawake/"))
        {
            // The room codec subtracts one from each dimension to read inner borders.
            let mut fields = body.split('/');
            for _ in 0..2 {
                if !fields
                    .next()
                    .and_then(|s| s.parse::<i32>().ok())
                    .is_some_and(|n| n > 0)
                {
                    return Err("へやわけの盤面サイズには正の整数を指定してください。".into());
                }
            }
            let (borders, clues) = codecs::heyawake::deserialize_problem(url)
                .ok_or("へやわけの部屋境界または数字を読み取れませんでした。")?;
            Ok(Self::Heyawake { borders, clues })
        } else {
            Err("スリザーリンク・ヤジリン・へやわけの問題 URL を読み取れませんでした。".into())
        }
    }

    pub fn build(&self, options: &SolveOptions) -> Result<PuzzleModel, String> {
        match self {
            Self::Heyawake { borders, clues } => heyawake::build(borders, clues, options),
            Self::Slitherlink { full, clues } => slitherlink::build(*full, clues, options),
            Self::Yajilin {
                outside: false,
                clues,
            } => yajilin::build(clues, options),
            Self::Yajilin { outside: true, .. } => {
                Err("「ヤジリン（外）」は未対応です。通常のヤジリンを指定してください。".into())
            }
        }
    }
}
