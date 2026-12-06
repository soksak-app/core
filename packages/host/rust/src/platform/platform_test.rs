use serde_json::{Value, json};

use super::parse_process_id;

// The pid of diagnostics.process.exit is a JSON integer from 1 to 2147483647; a missing pid, a pid that is no JSON integer and a
// pid outside that range are refused.
// contract: diagnostics.process-exit.pid-is-a-positive-32-bit-integer
#[test]
fn the_pid_of_a_process_exit_is_a_positive_32_bit_integer() {
    for (value, want) in [
        (json!(1), 1),
        (json!(4242), 4242),
        (json!(2147483647), i32::MAX),
    ] {
        assert_eq!(parse_process_id(Some(&value)), Ok(want), "the pid {value}");
    }
    assert_eq!(
        parse_process_id(None),
        Err("pid must be a positive integer".to_string()),
        "a missing pid"
    );
    let refused: [Value; 8] = [
        Value::Null,
        json!(0),
        json!(-1),
        json!(2147483648_i64),
        json!(1.5),
        json!("42"),
        json!(true),
        json!([1]),
    ];
    for value in refused {
        assert_eq!(
            parse_process_id(Some(&value)),
            Err("pid must be a positive integer".to_string()),
            "the pid {value}"
        );
    }
}
