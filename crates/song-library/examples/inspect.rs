//! Validate local packages without modifying the library.
fn main() -> std::process::ExitCode {
    let mut result = std::process::ExitCode::SUCCESS;
    for path in std::env::args_os().skip(1) {
        match song_library::Candidate::open(path.as_ref()) {
            Ok(candidate) => println!("{:?}", candidate.song()),
            Err(problem) => {
                eprintln!("{path:?} - {problem:?}");
                result = std::process::ExitCode::FAILURE;
            }
        }
    }
    result
}
