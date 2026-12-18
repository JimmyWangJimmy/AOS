//! Guard is opt-in per process. No platform may fall back to an unrestricted launch.
#[cfg(target_os = "macos")]
mod macos;

pub fn dispatch(args: &[String]) -> i32 {
    #[cfg(target_os = "macos")]
    match macos::dispatch(args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("Guard refused: {e}");
            2
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = args;
        eprintln!("AOS Guard requires macOS. No command was launched.");
        2
    }
}
