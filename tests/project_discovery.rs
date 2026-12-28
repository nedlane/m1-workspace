use m1_workspace::{
    M1ToolsConfig, PROJECT_FILE, discover_project_files, find_config_file, find_project_file,
};
use std::{fs, path::Path};

#[test]
fn nested_revisions_own_their_scripts_databases_and_calibrations() {
    let tmp = tempfile::tempdir().unwrap();
    let outer = tmp.path();
    let inner = outer.join("revisions/B");
    let scripts = inner.join("Scripts");
    fs::create_dir_all(&scripts).unwrap();
    for dir in [outer, inner.as_path()] {
        fs::write(dir.join(PROJECT_FILE), "").unwrap();
        fs::write(dir.join("Update.m1scr"), "").unwrap();
        fs::write(dir.join("Bus.m1dbc"), "").unwrap();
    }
    fs::write(outer.join("parameters.m1cfg"), "").unwrap();
    fs::write(scripts.join("Read Value.m1scr"), "").unwrap();
    fs::write(scripts.join("Data.m1dbc"), "").unwrap();
    let files = discover_project_files(outer).unwrap();
    assert_eq!(files.scripts, [outer.join("Update.m1scr")]);
    assert_eq!(files.dbcs, [outer.join("Bus.m1dbc")]);
    assert_eq!(find_config_file(&scripts), None);
    let files = discover_project_files(&inner).unwrap();
    assert_eq!(
        files.scripts,
        [scripts.join("Read Value.m1scr"), inner.join("Update.m1scr")]
    );
    assert_eq!(
        files.dbcs,
        [inner.join("Bus.m1dbc"), scripts.join("Data.m1dbc")]
    );
    // Plain directory walks remain usable for multi-project workspaces.
    assert_eq!(m1_workspace::find_scripts(outer).len(), 3);
    assert_eq!(m1_workspace::find_dbc_files(outer).len(), 3);
    assert!(discover_project_files(&inner.join("missing")).is_err());
}

#[test]
fn relative_paths_use_the_same_project_and_ancestor_config_as_absolute_paths() {
    const CHILD: &str = "M1_DISCOVERY_RELATIVE_TEST";
    if std::env::var_os(CHILD).is_some() {
        let cwd = std::env::current_dir().unwrap();
        let project = cwd.parent().unwrap();
        let workspace = project.parent().unwrap();
        for path in [
            Path::new(""),
            Path::new("."),
            Path::new("sub"),
            cwd.as_path(),
        ] {
            assert_eq!(find_project_file(path), Some(project.join(PROJECT_FILE)));
            assert_eq!(
                find_config_file(path),
                Some(workspace.join("parameters.m1cfg"))
            );
            assert_eq!(
                M1ToolsConfig::discover(path).unwrap().format.line_width,
                Some(99)
            );
        }
        assert_eq!(
            find_project_file(Path::new("child/..")),
            Some(project.join(PROJECT_FILE))
        );
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("revision");
    let cwd = project.join("Scripts");
    fs::create_dir_all(cwd.join("sub")).unwrap();
    fs::create_dir_all(cwd.join("child")).unwrap();
    fs::write(cwd.join("child").join(PROJECT_FILE), "").unwrap();
    fs::write(project.join(PROJECT_FILE), "").unwrap();
    fs::write(tmp.path().join("parameters.m1cfg"), "").unwrap();
    fs::write(
        tmp.path().join("m1-tools.toml"),
        "[format]\nline_width = 99\n",
    )
    .unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "relative_paths_use_the_same_project_and_ancestor_config_as_absolute_paths",
        ])
        .env(CHILD, "1")
        .current_dir(cwd)
        .status()
        .unwrap();
    assert!(status.success());
}

#[cfg(unix)]
#[test]
fn ignores_symlinked_subtrees_files_and_markers() {
    use std::os::unix::fs::symlink;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("project");
    let dir = root.join("Scripts");
    fs::create_dir_all(&dir).unwrap();
    let other = tmp.path().join("other");
    fs::create_dir(&other).unwrap();
    fs::write(other.join("Other.m1dbc"), "").unwrap();
    fs::write(other.join(PROJECT_FILE), "").unwrap();
    fs::write(dir.join("Keep.m1scr"), "").unwrap();
    symlink(&other, root.join("link")).unwrap();
    symlink(other.join(PROJECT_FILE), dir.join(PROJECT_FILE)).unwrap();
    symlink(other.join("Other.m1dbc"), dir.join("Link.m1dbc")).unwrap();
    let files = discover_project_files(&root).unwrap();
    assert_eq!(files.scripts, [dir.join("Keep.m1scr")]);
    assert!(files.dbcs.is_empty());
}

#[test]
fn project_markers_and_extensions_match_across_filesystems() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let inner = root.join("child");
    let git = root.join(".GIT");
    fs::create_dir_all(&inner).unwrap();
    fs::create_dir_all(&git).unwrap();
    fs::write(root.join(PROJECT_FILE), "").unwrap();
    fs::write(root.join("parameters.m1cfg"), "").unwrap();
    fs::write(inner.join("PROJECT.M1PRJ"), "").unwrap();
    for dir in [root, &inner, &git] {
        fs::write(dir.join("Update.M1SCR"), "").unwrap();
        fs::write(dir.join("Bus.M1Dbc"), "").unwrap();
    }
    let files = discover_project_files(root).unwrap();
    assert_eq!(files.scripts, [root.join("Update.M1SCR")]);
    assert_eq!(files.dbcs, [root.join("Bus.M1Dbc")]);
    assert_eq!(find_project_file(&inner), Some(inner.join("PROJECT.M1PRJ")));
    assert_eq!(find_config_file(&inner), None);
}
