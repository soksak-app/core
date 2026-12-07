use super::*;

fn arguments(args: &[&str]) -> Vec<String> {
    args.iter().map(|arg| arg.to_string()).collect()
}

fn never_called() -> Box<Wait> {
    Box::new(|pid| panic!("the wait started for process {pid}"))
}

// A process command written wrongly is a usage error with its reason, and the wait does not start.
// contract: cli.process-wait.malformed-command-is-a-usage-error
#[test]
fn a_process_command_written_wrongly_is_a_usage_error() {
    let cases: [(&[&str], &str); 9] = [
        (&[], "process requires an action"),
        (&["stop", "12"], "unknown command: process stop 12"),
        (&["wait"], "process wait requires a pid"),
        (&["wait", "12", "13"], "unexpected argument 13"),
        (
            &["wait", "-1"],
            "pid must be an integer from 1 to 2147483647",
        ),
        (
            &["wait", "+12"],
            "pid must be an integer from 1 to 2147483647",
        ),
        (
            &["wait", "0"],
            "pid must be an integer from 1 to 2147483647",
        ),
        (
            &["wait", "2147483648"],
            "pid must be an integer from 1 to 2147483647",
        ),
        (
            &["wait", "--timeout", "5", "12"],
            "unknown option --timeout",
        ),
    ];
    for (args, want) in cases {
        let mut out = Vec::new();
        match run(&arguments(args), &mut out, never_called()) {
            Err(crate::Error::Usage(message)) => {
                assert_eq!(message, want, "process {args:?}")
            }
            Err(crate::Error::Failed(message)) => {
                panic!("process {args:?} failed with {message:?}, want the usage error {want:?}")
            }
            Err(crate::Error::Refused(code, message)) => panic!(
                "process {args:?} was refused with {code} {message:?}, want the usage error {want:?}"
            ),
            Ok(()) => panic!("process {args:?} succeeded, want the usage error {want:?}"),
        }
        assert!(out.is_empty(), "process {args:?} wrote {out:?}");
    }
}

// The help of process and of process wait is the usage text.
// contract: cli.process-wait.help-prints-the-usage
#[test]
fn the_help_of_process_is_the_usage_text() {
    for args in [&["--help"][..], &["wait", "--help"][..]] {
        let mut out = Vec::new();
        if run(&arguments(args), &mut out, never_called()).is_err() {
            panic!("process {args:?} failed");
        }
        assert_eq!(
            String::from_utf8(out).expect("UTF-8"),
            format!("{}\n", crate::USAGE),
            "process {args:?}"
        );
    }
}
