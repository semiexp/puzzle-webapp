# 背景制約を段階的に更新する説明ソルバー

MUS Analyzer の説明ソルバーです。ステップ間で SAT の背景を更新し、選んだ根拠から従う辺を一手で確定します。

## ビルド

`puzzle-webapp` と `cspuz_core` を同じ親ディレクトリに配置し、`cspuz_core` のサブモジュールを初期化してください。`$puzzle_url` には解析したい問題の URL を設定します。

```sh
cd puzzle-webapp/packages/mus-analyzer
cargo test --release --locked --manifest-path solver/Cargo.toml
cargo run --release --locked --manifest-path solver/Cargo.toml -- \
  "$puzzle_url" > trace.json
```

問題 JSON のファイルパス、標準入力、`--help`、`MUS_STATS=1` も使用できます。標準出力は version 2 の解答 JSON、進捗は標準エラーです。スリザーリンク、フルループ、ヤジリン、へやわけに対応しています。

へやわけは puzz.link の `heyawake` URL または [問題 JSON](examples/heyawake.json) から読み込めます。高さ H・幅 W の盤面では、`borders.horizontal` は上下のマスの境界を (H−1) 行 × W 列、`borders.vertical` は左右のマスの境界を H 行 × (W−1) 列の真偽値で指定します。`true` が境界です。`clues` には左上から行順に初めて現れる部屋ごとに、数字、`null`（ヒントなし）、または `-1`（?）を指定します。

`--targets-per-pool 8` を付けると、各プールで根拠を最小化する対象が最大8個になります。URL・ファイル・標準入力のいずれでも指定でき、CLI の値を JSON の `search.targets_per_pool` より優先します。両方を省略した場合の上限は2個です。

## 読む順序

| ファイル | 責務 |
|---|---|
| `src/explain.rs` | 初期化、一手生成、一括確定、背景更新、終了 |
| `src/explain/oracle.rs` | SAT 問い合わせの契約、cspuz_rs、背景制約の追加 |
| `src/explain/search.rs` | 候補プール、削除順序、重み付き評価 |
| `src/explain/search/cheapest.rs` | 最小重みの単独ルールで候補順位を確定できる場合の判定 |
| `src/explain/mus.rs` | 固定背景の下で仮定リテラルを縮小する共通処理 |
| `src/explain/consequences.rs` | 固定した根拠から全帰結を列挙 |
| `src/explain/types.rs` | 最小限の検索メタデータと既存 JSON の型 |
| `src/model.rs` | 全パズル共通のモデル構築、探索設定、解答トレース、ステップ間の更新 |
| `src/loop_puzzle.rs` | 単一ループを使うパズルの格子グラフと辺の座標の対応、ループルールの組み込み |
| `src/puzzles/slitherlink/mod.rs`、`src/puzzles/yajilin/mod.rs`、`src/puzzles/heyawake.rs` | 各パズルの制約と盤面の構築 |
| `src/single_loop.rs` | 無向グラフ上の単一ループルールの登録 |
| `src/single_loop/paths.rs` | 確定した辺をつなぐ背景の更新と、説明に使った区間の展開 |
| `src/puzzles/slitherlink/display.rs`、`src/puzzles/yajilin/display.rs` | 各パズルの解答対象の記号・ラベル・凡例 |
| `src/main.rs` | 入出力 |

汎用エンジンには `PremisePolicy`、リンク集合、前提グループ、グループの core への写像はありません。`Literal::Rule(id)` と `Literal::Answer(Fact)` が MUS の削除単位です。既存 JSON 型の `Reasons.paths` は表示用の互換フィールドで、汎用エンジンは空のまま返します。

## 一手の計算

1. ルールを選ばず、全既知事実だけで決まる対象を調べます。
2. 局所プールは単独ルールと、未確定の答えを共有する小さいルールのペアです。各プールではスコープ内の既知事実を仮定します。どの局所プールにも手がなければ全ルールと全既知事実で探します。一手ごとに変数の優先順位をランダムに決め、その手で評価する各プールでは、値が強制される未確定変数のうち優先順位が高いものから最大 `targets_per_pool` 個（既定2）を最小化の対象にします。
3. 対象の否定を固定し、ルールガードと既知リテラルを一緒にMUSに縮めます。評価順は、ルール重みの合計と前提数の和、ルールのスコープの和集合の大きさ、ルールID列、対象IDです。
4. 採用した根拠から決まる未確定の fact を盤面全体で列挙します。ルールガードと既知リテラルをランダムな順で一つずつ外し、帰結が一つでも残れば削除を採用します。探索の対象だった fact もこの過程で帰結から外れることがあります。
5. 削減後の根拠から決まる全帰結を一手で確定します。背景更新はこの後に行います。

既知事実だけでは何も決まらず、全ルールの重みが正なら、最小ルール重みと同じコストの説明は、その重みの単独ルールと前提0個に限られます。候補の同点順で比較し、元の単独プールの対象数上限内でもその説明が現れると分かった時点で採用します。より上位のルールが隣接ペアのスコープでは効く可能性が残るなど、順位を確定できない局面では通常探索を行います。

通常探索では、プールのスコープに新しい既知値が加わるまで、見つけたMUS・候補なしの両方を再利用します。一般の背景更新では全プールの記録を破棄します。確定線の結合はループのガードに依存するので、そのガードを含むプールだけを無効化できます。

未評価の小さいプールを最大8個まとめ、その和集合の仮定で決まる対象を先に列挙します。各プールで試す必要があるのは、この上限集合に残った対象だけです。MUSは各プール自身の仮定で求めます。

帰結列挙では対象をまとめて反転します。SATなら一つの反例で複数の対象を除外できます。UNSAT coreに反転した対象が1個だけ含まれていれば、その対象が確定します。複数ならcoreを分けて両側を調べます。対象数に上限がある場合は、指定された探索順で確定した対象が上限に達した時点で打ち切ります。

削除は重い要素から試し、同じ重みなら前提リテラルをルールより先に試します。これにより、同値関係を有効化するルールを残して複数の前提を一つにする候補も得られます。削除が成功したときは UNSAT core に現れない候補も除外します。最初の core だけでは候補を絞らず、呼び出し側の削除優先順を保ちます。

最終的な根拠は、各帰結に対して **包含極小** です。残ったルールか既知リテラルをどれか一つでも外すと、その手の開始時に未確定だった fact は一つも決まりません。複数の極小な根拠がある場合、削除順により得られる手は変わります。大域的な最小重みは保証しません。

初期化時は一解だけを取得します。初期 backbone や全対象の core は計算しません。参照モデルは反証検査の向きを決めるために使い、解の値をそのまま結論にはしません。候補探索で何も見つからなかった場合は全ルールのプールを必ず検査し、全未知変数の非強制性を確認してから `multiple` で終了します。

## 背景更新 API

```rust,ignore
pub fn update_background(
    self,
    update: impl FnOnce(&mut O, &[Option<bool>]),
) -> Result<Self, String>;

// 一つの論理式を恒久的な背景制約として追加する。
pub fn add_expr(&mut self, expr: BoolExpr);
```

モデルの構築時に任意の補助変数と制約を用意できます。後で操作する補助変数は最初の solve より前に `solver.add_prenormalize_var(var.clone())` へ渡します。変数ハンドルは同じ Solver のものを使ってください。

```rust,ignore
// 初期化前（solver, x, y, loop_guard はモデル側で用意）
let activation = solver.bool_var();
solver.add_prenormalize_var(activation.clone());
solver.add_expr((&loop_guard & &activation).imp(x.iff(&y)));
// この solver を CspOracle に渡し Analyzer を作成する。

// 一手の確定後。通常の辺の値ではなく、補助有効化変数を単位節にする。
analyzer = analyzer.update_background(|oracle, known| {
    assert_eq!(known[x_id], Some(true));
    assert_eq!(known[y_id], Some(true));
    oracle.add_expr(activation.expr());
})?;
```

`update_background` はステップの外でのみ呼べます。MUS 最小化と全帰結列挙の間には更新機会がありません。更新後は全ルールと全既知事実を仮定して参照モデルを取り直し、`background_revision()` を進めます。前の背景での終了判定も取り消します。汎用更新は全プールと単独ルールのキャッシュを破棄します。確定線の連結だけを更新するアダプターは、ループガードなしの仮定ではSAT可否が変わらないため、そのガードを含むプールと当該単独ルールの結果だけを破棄します。

API が `&mut self` ではなく `self` を受け取るのは意図的です。SAT への恒久追加を巻き戻せないため、矛盾した変更が見つかれば `Err` とともにその Analyzer を破棄します。古い参照モデルのまま使い続ける状態を残しません。変更前から `unsatisfiable` の場合はコールバックを実行せずエラーにします。変数・ルールの ID 対応は変更禁止です。

**契約:** 追加する背景が、その時点の既知事実を満たす正しい完成形を除外しないことはパズル側の責任です。更新後の SAT 検査は整合性の確認であって、解集合保存の自動証明ではありません。既知事実をすべて恒久単位節にする処理は入れていません。そうすると MUS から前提を外せなくなるためです。

また、ルールガードは制約を有効化する方向だけに使います。正のガードを加えることで別のルールの制約を無効化する定式化は契約外です。各ガードは未選択なら false にでき、そのルールの制約を回避できるようにします。

## 単一ループルール

`single_loop::add_rule` には、線を引ける位置を表す無向グラフと、各辺に対応する解答 ID の配列を渡します。スリザーリンクなら格子点、ヤジリンなら通過可能なマスの中心が頂点になります。黒マスなどの解答変数も同じ解答配列に置けます。単一ループルールのスコープは指定した辺だけです。

登録したルールを選ぶと、選択辺は空でなく、連結で、各頂点の次数が 0 または 2 になります。全頂点の通過、数字や黒マスに関する条件は各パズル側で登録します。重みの指定には、登録直前の `rules.len()` をルール ID として使います。

```rust
use cspuz_rs::graph::{grid_graph, GridNeighborhood};
use cspuz_rs::solver::Solver;
use solver::explain::oracle::CspOracle;
use solver::single_loop;

let graph = grid_graph((2, 2), GridNeighborhood::Orthogonal);
let mut solver = Solver::new();
// 先頭の 4 変数がマス、その後がグラフの辺。
let answers: Vec<_> = solver.bool_var_1d(4 + graph.n_edges()).into_iter().collect();
let (mut guards, mut rules) = (vec![], vec![]);
let (known_lines, premises) = single_loop::add_rule(
    &mut solver, &graph, &answers, (4..answers.len()).collect(),
    &mut guards, &mut rules, true,
)?;
let oracle = CspOracle::new(solver, answers, guards).with_positive_premises(premises);
# Ok::<(), String>(())
```

### 確定した線の扱い

区間のグループ化を有効にすると、隣接する二辺 a, b の正の前提を選ぶ補助変数に対し、次を事前に追加します。

```text
premise_a => a
premise_b => b
(loop_guard AND activation_ab) => (premise_a IFF premise_b)
```

両辺が **ステップ開始前から true と確定済み** の場合だけ、`activation_ab` の単位節を追加します。リンクを順につなぐので、一つの代表辺を仮定すれば同じ線全体が導かれます。通常の MUS 削除だけで余分な代表辺が消え、一本の線を一つの前提として数えられます。

- ループルールを削除すれば、付随する同値関係も無効になります。ルールと前提を同時に縮められます。
- 数字や個別頂点のルールだけの説明では、この同値関係は使えません。
- false や未確定の辺はつなぎません。同じ手で確定した二辺は、その手の根拠を変更せず、次の手から同一視します。
- ループ推論では、確定した線の前提をまとめる同値関係を背景制約として扱います。

検索後は代表辺を線全体へ展開し、証明用の `reasons.known` と `reasons.paths` に記録します。`paths` の各配列の先頭は MUS で使用した代表辺、残りは ID 順です。Rust は代表辺の位置に描く印と、区間をひとつにまとめた説明文を生成します。

## ビューアへの出力

version 2 では `board` が初期盤面、`display` がタイトル・確定数の単位・凡例・配色です。`targets[id]` に座標 `at`、表示名 `label`、真偽それぞれの記号とラベル `on`・`off` を一度ずつ定義します。制約の `highlight` には盤面の下に重ねる描画項目を指定します。ループ全体など強調する位置がない場合は `null` です。

各手は `conclusions`、`reasons` に加え、表示用の `premises`（説明文と任意の `marker`）を持ちます。ビューアは選択した手までの結論を集め、制約の強調・初期盤面の項目・確定記号・根拠の印の順に描画します。解なしでは `conflict.rules` に従って初期盤面の制約を強調します。

証明を再検証する際には、最終状態の背景を全手に使い回してはいけません。空状態から確定履歴を再生し、各手の直前までの同値関係だけを有効にします。`examples/verify_trace.rs` と `tests/common/mod.rs` がこの検証を実装しています。

## 重みと設定

`Rule` は `weight: u32` と `scope: Vec<AnswerId>` だけを持ちます。表示ラベルや線の情報はパズル側です。既知リテラルのコストは 1、既定のルール重みも 1。重み 0 は選択コスト 0 という意味で、常時有効という意味ではありません。

```json
{
  "puzzle": "slitherlink",
  "clues": [[4]],
  "rule_weights": {"0": 8, "5": 0},
  "separate_premises": [5],
  "search": {"targets_per_pool": 2, "scan_single_rules": true}
}
```

ルール ID は出力 `rules` の添字です。`separate_premises` は、指定したルール **自身に** 線の同値関係を付加しない設定です。現在のスリザーリンクでは全体ループルールだけが同値関係の付加対象なので、その ID を指定すると無効化できます。数字・頂点ルールには元から付加していません。

ルールを追加すると他の制約が弱くなる切替は、固定背景での MUS 削除と両立しません。複数のルールを持つパズルでは、各ルールのガードが必要な補助制約を有効化するように定式化してください。

## パズル側の逐次 API

```rust
use solver::explain::{Analyzer, SearchOptions};
use solver::model::SolveOptions;
use solver::puzzles::slitherlink::build;

fn example() -> Result<(), String> {
    let mut model = build(false, &[vec![Some(4)]], &SolveOptions::default())?;
    let mut analyzer = Analyzer::new(model.oracle, model.rules, &[], SearchOptions::default())?;
    loop {
        analyzer = model.step_context.update(analyzer)?;
        let Some(mut step) = analyzer.next_step() else { break };
        model.step_context.describe(&mut step.reasons);
        // step を描画・保存する。describe は出力だけを変え、SAT は操作しない。
    }
    Ok(())
}
```

汎用 `Analyzer` の `finish()` は、現在の背景のまま最後まで進めます。パズル側の背景更新や表示変換を自動で呼ぶものではありません。スリザーリンクの完成した表示用 `Trace` が必要なら `slitherlink::solve_with_options` を使ってください。

`Analyzer::new` の `initial: &[Fact]` に一貫した部分状態を与えて再開できます。その状態についても最初の `step_context.update` を呼びます。再開後の履歴は継続部分のみを含みます。CLI は空状態からの完全な履歴を返します。

## 高速化の余地

- `search` の候補順・候補プール・重み付き探索を変更する。
- `mus::shrink_proved` の問い合わせ結果を同じ背景世代内で再利用する。
- `consequences` の SAT 反例モデルによる候補除外を強化する。
- Oracle 内にキャッシュを導入する。SAT の UNSAT 学習節はそのままインクリメンタルに再利用されるが、SAT モデルなどの独自キャッシュは背景更新時に無効化する。
- 更新の健全性を別途保証できる用途では参照モデル再取得の省略も検討できるが、現版は毎回明示的に検証する。
