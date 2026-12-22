//! Where the edited document lives.

use std::path::{Path, PathBuf};

const FOLDER: &str = "n2d98 Voxel Editor";

/// `VOXEL_PROJECT` wins over a path argument, which wins over the shared default.
pub fn resolve_project_path() -> PathBuf {
    let env = std::env::var("VOXEL_PROJECT").ok();
    let arg = std::env::args().nth(1);
    let requested = requested_path(env, arg).unwrap_or_else(default_project_path);
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    absolutize(requested, &cwd)
}

fn requested_path(env: Option<String>, arg: Option<String>) -> Option<PathBuf> {
    match env {
        Some(path) if !path.is_empty() => Some(PathBuf::from(path)),
        Some(_) => None,
        None => arg.filter(|a| !a.starts_with('-')).map(PathBuf::from),
    }
}

/// Shared with the MCP server's `--project`. Always under the home directory so a
/// desktop-launched app (cwd `/`) never tries to open `/project.vox`.
fn default_project_path() -> PathBuf {
    let dir = std::env::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Documents")
        .join(FOLDER);
    // A failure here surfaces as a load or save error in the status bar.
    let _ = std::fs::create_dir_all(&dir);
    dir.join("project.vox")
}

fn absolutize(path: PathBuf, cwd: &Path) -> PathBuf {
    if path.is_absolute() {
        return path;
    }
    cwd.join(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(s: &str) -> Option<String> {
        Some(s.to_string())
    }

    #[test]
    fn the_environment_wins_over_the_argument() {
        let chosen = requested_path(owned("env.vox"), owned("arg.vox"));

        assert_eq!(chosen, Some(PathBuf::from("env.vox")));
    }

    #[test]
    fn flags_and_empty_values_fall_back_to_the_default() {
        assert_eq!(requested_path(owned(""), owned("arg.vox")), None);
        assert_eq!(requested_path(None, owned("--help")), None);
        assert_eq!(
            requested_path(None, owned("a.vox")),
            Some(PathBuf::from("a.vox"))
        );
    }

    #[test]
    fn relative_paths_are_anchored_at_the_working_directory() {
        let cwd = std::env::temp_dir();

        assert_eq!(absolutize("a.vox".into(), &cwd), cwd.join("a.vox"));
        assert_eq!(
            absolutize(cwd.join("b.vox"), Path::new("x")),
            cwd.join("b.vox")
        );
    }
}
