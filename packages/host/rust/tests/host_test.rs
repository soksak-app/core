//! The start of the process of the host removes the variables of an agent before it starts any process
//! (docs/spec/cli.md#the-window-of-an-agent). `start_process` reads the arguments of the process, so this target has no test
//! harness (`harness = false` in Cargo.toml): the test runs a child of the same binary without arguments, which runs the start and
//! then a process.

use soksak_host_test_support::main_thread;

use std::process::Command;

/// The environment variable that tells that the process is the child that runs the start.
const CHILD: &str = "SOKSAK_AGENT_VARIABLES_START";

/// The variable of an agent, as the sidecar of another application sets it.
const VARIABLE: &str = "SOKSAK_CONFIG_DIR";

/// The environment variable that makes this test binary a process that prints the variable that it names, as the role of the Go
/// test does.
const PRINT_VARIABLE: &str = "SOKSAK_TEST_PRINT_VARIABLE";

// The child inherits SOKSAK_CONFIG_DIR of another application, runs the start of the host and then starts a process, as the host
// starts the sok of an application update or a sidecar; that process does not hold the variable.
// contract: host.environment.removes-the-agent-variable
fn the_start_removes_the_agent_variable_before_it_starts_a_process() -> Result<(), String> {
    let output = Command::new(std::env::current_exe().map_err(|error| error.to_string())?)
        .env(CHILD, "1")
        .env("SOKSAK_CONFIG_DIR", "/other/config")
        .output()
        .map_err(|error| format!("child: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() || stdout != "SOKSAK_CONFIG_DIR: absent\n" {
        return Err(format!(
            "child ended with {:?}, output {stdout:?}, error output {:?}, want the variable absent",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(())
}

/// Runs the start of the process, then starts this test binary as a process that prints SOKSAK_CONFIG_DIR with its value or
/// `absent`, and prints what it printed.
fn environment_after_the_start() {
    soksak_host::start_process();
    let program = match std::env::current_exe() {
        Ok(program) => program,
        Err(error) => {
            println!("the test binary: {error}");
            std::process::exit(2);
        }
    };
    let output = match Command::new(program).env(PRINT_VARIABLE, VARIABLE).output() {
        Ok(output) => output,
        Err(error) => {
            println!("the printing child: {error}");
            std::process::exit(2);
        }
    };
    if !output.status.success() {
        println!("the printing child ended with {:?}", output.status);
        std::process::exit(2);
    }
    print!("{}", String::from_utf8_lossy(&output.stdout));
}

/// Prints the variable name of the environment of this process with its value, or `absent` when it holds none.
fn print_variable(name: &std::ffi::OsStr) {
    let name = name.to_string_lossy();
    match std::env::var_os(&*name) {
        Some(value) => println!("{name}: {}", value.to_string_lossy()),
        None => println!("{name}: absent"),
    }
}

const TESTS: &[main_thread::MainTest] = &[(
    "the_start_removes_the_agent_variable_before_it_starts_a_process",
    the_start_removes_the_agent_variable_before_it_starts_a_process,
)];

fn main() {
    if let Some(name) = std::env::var_os(PRINT_VARIABLE) {
        print_variable(&name);
        return;
    }
    if std::env::var_os(CHILD).is_some() {
        environment_after_the_start();
        return;
    }
    main_thread::run(TESTS);
}
