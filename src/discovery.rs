//! Project-scoped discovery. The older extension walks deliberately span projects.
use crate::{DBC_EXT, PROJECT_FILE, SCRIPT_EXT};
use std::io;
use std::path::{Component, Path, PathBuf};

pub(crate) fn absolute_dir(start: &Path) -> io::Result<PathBuf> {
    let start = if start.as_os_str().is_empty() {
        Path::new(".")
    } else {
        start
    };
    // absolute() preserves ".." on Unix. Walking its lexical parents would
    // search the directory we just left, possibly choosing a sibling project.
    if start.components().any(|c| c == Component::ParentDir) {
        start.canonicalize()
    } else {
        std::path::absolute(start)
    }
}

pub(crate) fn has_project(dir: &Path) -> io::Result<bool> {
    let marker = dir.join(PROJECT_FILE);
    match marker.symlink_metadata() {
        Ok(meta) => Ok(meta.is_file()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(at_path(&marker, err)),
    }
}

fn at_path(path: &Path, error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}

/// Regular files owned by one project. Both lists are sorted by path.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ProjectFiles {
    /// M1 scripts, including those in ordinary subdirectories.
    pub scripts: Vec<PathBuf>,
    /// M1 CAN databases, including those in ordinary subdirectories.
    pub dbcs: Vec<PathBuf>,
}

/// Collect scripts and CAN databases together under a project's directory.
///
/// Pass the directory containing the selected project file. The file itself
/// may have a custom name. A descendant containing a regular `Project.m1prj`
/// owns its subtree. Descendant symlinks are ignored. The paths retain the
/// caller's root, with an empty root treated as the current directory.
///
/// Unlike [`crate::find_scripts`] and [`crate::find_dbc_files`], a directory
/// or metadata error returns an error instead of a partial file list.
pub fn discover_project_files(root: &Path) -> io::Result<ProjectFiles> {
    let root = if root.as_os_str().is_empty() {
        Path::new(".")
    } else {
        root
    };
    let mut files = ProjectFiles::default();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).map_err(|e| at_path(&dir, e))? {
            let entry = entry.map_err(|e| at_path(&dir, e))?;
            let path = entry.path();
            let kind = entry.file_type().map_err(|e| at_path(&path, e))?;
            if kind.is_dir() {
                if !has_project(&path)? {
                    pending.push(path);
                }
            } else if kind.is_file() {
                match path.extension().and_then(|x| x.to_str()) {
                    Some(SCRIPT_EXT) => files.scripts.push(path),
                    Some(DBC_EXT) => files.dbcs.push(path),
                    _ => {}
                }
            }
        }
    }
    files.scripts.sort();
    files.dbcs.sort();
    Ok(files)
}
