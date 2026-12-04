//! Temporary files. The app writes a few while it works (a RAW or HEIC photo
//! developed by macOS, a PNG handed to the HEIC encoder, video frames read
//! with ffmpeg) and deletes each one as soon as it has been read. If the app
//! stops in the middle (a crash or Force Quit), one can be left behind; those
//! are removed the next time the app starts. Opened photos and videos are
//! kept only in memory and are let go when the file is closed.

use std::path::Path;
use std::time::{Duration, SystemTime};

/// Names of the temporary files and folders the app makes.
const PREFIXES: [&str; 4] = ["animagraph_raw_", "animagraph_heif_", "animagraph_decode_", "animagraph_frames_"];

/// Left alone when newer than this: another open copy of the app may be using it.
const KEEP_FOR: Duration = Duration::from_secs(60 * 60);

/// Remove temporary files left behind by earlier runs. Returns how many.
pub fn sweep() -> usize {
    sweep_in(&std::env::temp_dir(), SystemTime::now())
}

fn sweep_in(dir: &Path, now: SystemTime) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    let mut removed = 0;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !PREFIXES.iter().any(|p| name.starts_with(p)) {
            continue;
        }
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| now.duration_since(t).is_ok_and(|age| age > KEEP_FOR));
        if !old {
            continue;
        }
        let path = e.path();
        let gone = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
        if gone.is_ok() {
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_old_leftovers_of_the_app_are_removed() {
        let dir = std::env::temp_dir().join(format!("animagraph_sweep_test_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("animagraph_decode_1")).unwrap();
        std::fs::write(dir.join("animagraph_decode_1/f_0001.png"), b"x").unwrap();
        std::fs::write(dir.join("animagraph_raw_1_0.jpg"), b"x").unwrap();
        std::fs::write(dir.join("someone_else.jpg"), b"x").unwrap();
        // Just made: kept (the app may be using them).
        assert_eq!(sweep_in(&dir, SystemTime::now()), 0);
        // Two hours later: the app's two are removed, the other file stays.
        let later = SystemTime::now() + Duration::from_secs(2 * 60 * 60);
        assert_eq!(sweep_in(&dir, later), 2);
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left, ["someone_else.jpg"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
