use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(args: &[&str], input: &Value) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_solver"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.to_string().as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn legacy_and_weighted_json_have_the_same_output_schema() {
    let plain = json!({"puzzle":"slitherlink", "clues":[[4]]});
    let weighted = json!({"puzzle":"slitherlink", "clues":[[4]],
        "rule_weights":{"0":8,"5":0}, "separate_premises":[5],
        "search":{"targets_per_pool":1,"scan_single_rules":false}});
    for input in [plain, weighted] {
        let output = run(&[], &input);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stderr.is_empty());
        let trace: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(trace["version"], 2);
        assert_eq!(trace["status"], "solved");
        let keys: Vec<_> = trace
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            vec![
                "board", "display", "puzzle", "rules", "status", "steps", "targets", "version"
            ]
        );
    }
}

#[test]
fn invalid_options_report_an_error_without_a_partial_trace() {
    for extra in [
        json!({"rule_weights":{"x":1}}),
        json!({"rule_weights":{"99":1}}),
        json!({"rule_weights":{"0":-1}}),
        json!({"rule_weights":{"00":1}}),
        json!({"search":{"targets_per_pool":0}}),
        json!({"separate_premises":[99]}),
    ] {
        let mut input = json!({"puzzle":"slitherlink", "clues":[[4]]});
        input
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let output = run(&[], &input);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
    }
}

#[test]
fn slitherlink_url_input_is_supported() {
    let output = run(
        &[
            "--targets-per-pool",
            "3",
            "https://puzz.link/p?slither/1/1/4",
        ],
        &Value::Null,
    );
    assert!(output.status.success());
    let trace: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(trace["status"], "solved");
}

#[test]
fn targets_per_pool_overrides_stdin_json() {
    let input = json!({"puzzle":"slitherlink", "clues":[[4]], "search":{"targets_per_pool":0}});
    let output = run(&["--targets-per-pool", "1"], &input);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let trace: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(trace["status"], "solved");
}

#[test]
fn targets_per_pool_requires_a_positive_integer() {
    for args in [
        vec!["--targets-per-pool"],
        vec!["--targets-per-pool", "0"],
        vec!["--targets-per-pool=-1"],
        vec!["--targets-per-pool=abc"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_solver"))
            .args(args)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("--targets-per-pool"));
    }
}

#[test]
fn yajilin_url_file_and_stdin_explain_cells_and_edges() {
    let input: Value = serde_json::from_str(include_str!("../examples/yajilin.json")).unwrap();
    for args in [
        vec!["https://puzz.link/p?yajilin/3/2/21e"],
        vec!["examples/yajilin.json"],
        vec!["--targets-per-pool=1"],
    ] {
        let output = run(&args, &input);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let trace: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(trace["puzzle"], "yajilin");
        assert_eq!(trace["status"], "solved");
        assert_eq!(
            trace["board"]["data"],
            json!([
                {"y": 1, "x": 1, "color": "#243c42", "item": "sideArrowDown"},
                {"y": 1, "x": 1, "color": "#243c42", "item": {"kind": "text", "data": "1"}}
            ])
        );
        assert_eq!(trace["version"], 2);
        assert_eq!(trace["display"]["title"], "ヤジリン");
        let targets = trace["targets"].as_array().unwrap();
        assert_eq!(targets.len(), 10);
        for t in &targets[..5] {
            assert_eq!(t["on"]["item"], "line");
            assert_eq!(t["off"]["item"], "cross");
        }
        for t in &targets[5..] {
            assert_eq!(t["on"], json!({"item":"block", "label":"黒マス"}));
            assert_eq!(t["off"], json!({"item":"dot", "label":"白マス"}));
        }
        let black = trace["steps"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|step| step["conclusions"].as_array().unwrap())
            .filter(|f| f["value"] == true)
            .map(|f| &targets[f["id"].as_u64().unwrap() as usize])
            .filter(|t| t["on"]["item"] == "block")
            .collect::<Vec<_>>();
        assert_eq!(black.len(), 1);
        assert_eq!(black[0]["at"], json!({"y":3,"x":1}));
        for rule in trace["rules"].as_array().unwrap() {
            let mark = &rule["highlight"];
            if !mark.is_null() {
                let cell =
                    mark["x"].as_u64().unwrap() % 2 == 1 && mark["y"].as_u64().unwrap() % 2 == 1;
                assert_eq!(mark["item"], if cell { "fill" } else { "circle" });
            }
        }
    }
}

#[test]
fn invalid_yajilin_inputs_report_errors() {
    for clues in [
        json!([]),
        json!([[null], []]),
        json!([[{"direction":"north","count":0}]]),
        json!([[{"direction":"down","count":-2}]]),
    ] {
        let output = run(&[], &json!({"puzzle": "yajilin", "clues": clues}));
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }
    let output = run(&["https://puzz.link/p?yajilin/o/3/2/21e"], &Value::Null);
    assert!(!output.status.success());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("ヤジリン（外）")
    );
}

#[test]
fn heyawake_url_file_and_stdin_explain_the_same_room_clues() {
    let input: Value = serde_json::from_str(include_str!("../examples/heyawake.json")).unwrap();
    for args in [
        vec![],
        vec!["examples/heyawake.json"],
        vec!["https://puzz.link/p?heyawake/3/2/ks10g1"],
    ] {
        let output = run(&args, &input);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let trace: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(trace["puzzle"], "heyawake");
        assert_eq!(trace["status"], "solved");
        assert_eq!(trace["board"]["defaultStyle"], "grid");
        let data = trace["board"]["data"].as_array().unwrap();
        assert_eq!(data.iter().filter(|m| m["item"] == "boldWall").count(), 5);
        assert!(
            data.iter()
                .any(|m| m["x"] == 1 && m["y"] == 1 && m["item"]["data"] == "1")
        );
        let targets = trace["targets"].as_array().unwrap();
        assert_eq!(targets.len(), 6);
        assert!(
            targets
                .iter()
                .all(|t| t["on"]["item"] == "block" && t["off"]["item"] == "dot")
        );
    }
}

#[test]
fn invalid_heyawake_inputs_report_errors() {
    for (horizontal, vertical, clues) in [
        (json!([]), json!([]), json!([])),
        (json!([[true]]), json!([[false], [false]]), json!([0])),
        (json!([[false, false]]), json!([[false], []]), json!([0])),
        (json!([]), json!([[true]]), json!([0])),
        (json!([]), json!([[]]), json!([-2])),
    ] {
        let output = run(
            &[],
            &json!({"puzzle":"heyawake","borders":{"horizontal":horizontal,"vertical":vertical},"clues":clues}),
        );
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }
    let output = run(&["https://puzz.link/p?heyawake/0/2/"], &Value::Null);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("盤面サイズ"));
}
