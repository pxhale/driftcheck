use std::process::{Command, Output};

pub fn run(command: &str) -> std::io::Result<Output> {
    command_process(command).output()
}

pub fn command_process(command: &str) -> Command {
    #[cfg(windows)]
    {
        let mut process = Command::new("cmd");
        process.args(["/C", command]);
        process
    }
    #[cfg(not(windows))]
    {
        let mut process = Command::new("sh");
        process.args(["-c", command]);
        process
    }
}
