use cspuz_editor_solver::handle_request;
use serde_json::{Value, json};

fn send(request: Value) -> Value {
    serde_json::from_slice(&handle_request(request.to_string().as_bytes())).unwrap()
}

fn solve(input: Value) -> Value {
    send(json!({"operation":"solve", "puzzle":"yajilin", "input":input}))
}

fn blank(width: usize, height: usize) -> Value {
    json!({"width": width, "height": height, "clues": vec![Value::Null; width * height]})
}

#[test]
fn unique_loop_and_unknown_clue() {
    let board = blank(2, 2);
    let result = solve(board);
    assert_eq!(
        result,
        json!({
            "status":"solved","unique":true,
            "facts":{"black":[[false,false],[false,false]],"horizontal":[[true],[true]],"vertical":[[true,true]]}
        })
    );
    let mut board = blank(3, 3);
    board["clues"][4] = json!("?");
    let result = solve(board);
    assert_eq!(result["unique"], true);
    assert_eq!(result["facts"]["horizontal"][1], json!([false, false]));
}

#[test]
fn arrows_in_every_direction_count_only_black_cells() {
    for (width, height, index, direction, y, x) in [
        (4, 2, 7, "up", 0, 3),
        (4, 2, 3, "down", 1, 3),
        (2, 4, 7, "left", 3, 0),
        (2, 4, 6, "right", 3, 1),
    ] {
        let mut board = blank(width, height);
        board["clues"][index] = json!({"direction":direction,"count":1});
        let result = solve(board.clone());
        assert_eq!(result["unique"], true);
        assert_eq!(result["facts"]["black"][y][x], true);
        board["clues"][index]["count"] = json!(0);
        assert_eq!(solve(board)["status"], "unsatisfiable");
    }
}

#[test]
fn multiple_solutions_and_optional_entries() {
    let mut board = blank(3, 3);
    let result = solve(board.clone());
    assert_eq!(result["unique"], false);
    assert_eq!(result["facts"]["black"][1][1], Value::Null);
    assert_eq!(result["facts"]["black"][0][1], false);

    board["answer"] = json!(vec![json!({}); 9]);
    board["answer"][4] = json!({"mark":"black"});
    assert_eq!(solve(board.clone())["unique"], true);
    for (index, entry) in [
        (1, json!({"mark":"black"})),
        (1, json!({"down":true})),
        (3, json!({"right":true})),
    ] {
        let mut conflicting = board.clone();
        conflicting["answer"][index] = entry;
        assert_eq!(solve(conflicting)["status"], "unsatisfiable");
    }
    board["answer"][4] = json!({"mark":"white"});
    assert_eq!(solve(board)["facts"]["black"][1][1], false);
}

#[test]
fn no_empty_loop_or_disconnected_cycles() {
    let mut all_clues = blank(2, 2);
    all_clues["clues"] = json!(["?", "?", "?", "?"]);
    assert_eq!(solve(all_clues)["status"], "unsatisfiable");
    let mut split = blank(5, 2);
    split["clues"][2] = json!("?");
    split["clues"][7] = json!("?");
    assert_eq!(solve(split)["status"], "unsatisfiable");
}

#[test]
fn crosses_forbid_edges_until_erased() {
    let mut board = blank(2, 2);
    board["answer"] = json!([{}, {}, {}, {}]);
    for edge in [json!({"right": false}), json!({"down": false})] {
        board["answer"][0] = edge.clone();
        assert_eq!(solve(board.clone())["status"], "unsatisfiable");
        board["answer"][0] = json!({});
        assert_eq!(solve(board.clone())["status"], "solved");
        board["answer"][3] = edge;
        assert_eq!(solve(board.clone())["status"], "error");
        board["answer"][3] = json!({});
    }
}

#[test]
fn rejects_invalid_envelopes_and_boards() {
    assert_eq!(
        send(json!({"operation":"other","puzzle":"yajilin","input":blank(2,2)}))["status"],
        "error"
    );
    assert_eq!(
        send(json!({"operation":"solve","puzzle":"unknown","input":{}}))["status"],
        "error"
    );
    assert_eq!(solve(blank(1, 2))["status"], "error");
    let mut board = blank(2, 2);
    board["answer"] = json!([{}, {"right":true}, {}, {}]);
    assert_eq!(solve(board.clone())["status"], "error");
    board["answer"] = json!([]);
    assert_eq!(solve(board)["status"], "error");
    assert_eq!(
        solve(json!({"width":2,"height":2,"clues":[]}))["status"],
        "error"
    );
}
