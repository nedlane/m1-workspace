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

/// Prefer the canonical spelling, otherwise keep the lexically first
/// case variant on filesystems which allow more than one.
pub(crate) fn project_marker(dir: &Path) -> io::Result<Option<PathBuf>> {
    let mut marker = None;
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(at_path(dir, err)),
    };
    for entry in entries {
        let entry = entry.map_err(|e| at_path(dir, e))?;
        let name = entry.file_name();
        if name.eq_ignore_ascii_case(PROJECT_FILE) && entry.file_type()?.is_file() {
            let path = entry.path();
            if name == PROJECT_FILE {
                return Ok(Some(path));
            }
            if marker.as_ref().is_none_or(|best| &path < best) {
                marker = Some(path);
            }
        }
    }
    Ok(marker)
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
/// owns its subtree. Project markers and file extensions are matched without
/// regard to ASCII case. Descendant symlinks and `.git` are ignored. Paths retain the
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
        // Check the entire directory for a marker before accepting any file.
        let entries = std::fs::read_dir(&dir)
            .and_then(|entries| entries.collect::<io::Result<Vec<_>>>())
            .map_err(|e| at_path(&dir, e))?;
        if dir != root && nested_project(&entries)? {
            continue;
        }
        for entry in entries {
            if entry.file_name().eq_ignore_ascii_case(".git") {
                continue;
            }
            let path = entry.path();
            let kind = entry.file_type().map_err(|e| at_path(&path, e))?;
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file()
                && let Some(ext) = path.extension()
            {
                if ext.eq_ignore_ascii_case(SCRIPT_EXT) {
                    files.scripts.push(path);
                } else if ext.eq_ignore_ascii_case(DBC_EXT) {
                    files.dbcs.push(path);
                }
            }
        }
    }
    files.scripts.sort();
    files.dbcs.sort();
    Ok(files)
}

fn nested_project(entries: &[std::fs::DirEntry]) -> io::Result<bool> {
    for entry in entries {
        if entry.file_name().eq_ignore_ascii_case(PROJECT_FILE)
            && entry
                .file_type()
                .map_err(|e| at_path(&entry.path(), e))?
                .is_file()
        {
            return Ok(true);
        }
    }
    Ok(false)
}
