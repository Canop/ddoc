use std::process::ExitCode;

fn main() -> ExitCode {
    match ddoc::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => e.report(),
    }
}
