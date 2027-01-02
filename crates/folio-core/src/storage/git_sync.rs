use std::path::{Component, Path, PathBuf};
use std::sync::{OnceLock, RwLock};

use chrono::Utc;
use git2::{
    Cred, Delta, FetchOptions, PushOptions, RemoteCallbacks, Repository, Signature, StatusOptions,
    Tree, build::CheckoutBuilder,
};

use super::assets::is_supported_image_path;
use super::error::StorageError;
use super::platform::normalize_with_existing_ancestor;

static SSL_DIAGNOSTICS: OnceLock<RwLock<Option<String>>> = OnceLock::new();

pub fn set_ssl_diagnostics(summary: String) {
    let lock = SSL_DIAGNOSTICS.get_or_init(|| RwLock::new(None));
    if let Ok(mut guard) = lock.write() {
        *guard = Some(summary);
    }
}

pub fn ssl_diagnostics() -> Option<String> {
    SSL_DIAGNOSTICS
        .get()
        .and_then(|lock| lock.read().ok().and_then(|g| g.clone()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PushOutcome {
    NothingToPush,
    Pushed { commit_created: bool },
    CommittedLocallyOffline { commit_created: bool },
    RemoteAhead,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PullOutcome {
    pub remote_changed: bool,
    pub updated_paths: Vec<PathBuf>,
    pub deleted_paths: Vec<PathBuf>,
    pub conflict_copies: Vec<PathBuf>,
}

pub fn is_markdown_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown"))
}

fn is_folio_internal_path(path: &Path) -> bool {
    matches!(
        path.components().next(),
        Some(Component::Normal(name)) if name.to_string_lossy().eq_ignore_ascii_case(".folio")
    )
}

fn is_syncable_folio_state_path(path: &Path) -> bool {
    let mut comps = path.components();
    let Some(Component::Normal(first)) = comps.next() else {
        return false;
    };
    if !first.to_string_lossy().eq_ignore_ascii_case(".folio") {
        return false;
    }
    matches!(
        comps.next(),
        Some(Component::Normal(sub))
            if sub.to_string_lossy().eq_ignore_ascii_case("trash")
                || sub.to_string_lossy().eq_ignore_ascii_case("history")
    )
}

pub fn is_syncable_path(path: &Path) -> bool {
    if is_syncable_folio_state_path(path) {
        return true;
    }
    if is_folio_internal_path(path) {
        return false;
    }
    if is_markdown_path(path) {
        return true;
    }
    let in_assets = matches!(
        path.components().next(),
        Some(Component::Normal(name)) if name.to_string_lossy().eq_ignore_ascii_case("assets")
    );
    in_assets && is_supported_image_path(path)
}

/// Checks whether an on-disk `disk_path` inside `sync_folder` resolves to a syncable relative path
/// (Markdown note, `assets/` `Memory` image, or syncable `.folio/{trash,history}` state).
pub fn is_syncable_disk_path_in_sync_folder(sync_folder: &Path, disk_path: &Path) -> bool {
    let base = normalize_with_existing_ancestor(sync_folder);
    let target = normalize_with_existing_ancestor(disk_path);
    let Ok(rel) = target.strip_prefix(&base) else {
        return false;
    };
    is_syncable_path(rel)
}

fn make_callbacks<'a>(token: Option<&'a str>) -> RemoteCallbacks<'a> {
    let mut callbacks = RemoteCallbacks::new();
    if let Some(tok) = token {
        let mut attempts = 0u8;
        callbacks.credentials(move |_url, _username_from_url, allowed_types| {
            if !allowed_types.contains(git2::CredentialType::USER_PASS_PLAINTEXT) || attempts >= 3 {
                return Err(git2::Error::from_str("GitHub HTTPS credentials rejected"));
            }
            attempts += 1;
            Cred::userpass_plaintext("x-access-token", tok)
        });
    }
    callbacks
}

fn stage_markdown_changes(repo: &Repository) -> Result<bool, StorageError> {
    let mut opts = StatusOptions::new();
    opts.include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false);

    let statuses = repo.statuses(Some(&mut opts))?;
    let mut index = repo.index()?;
    let mut touched = false;

    for entry in statuses.iter() {
        let Some(rel_str) = entry.path() else {
            continue;
        };
        let rel_path = Path::new(rel_str);
        if !is_syncable_path(rel_path) {
            continue;
        }
        let st = entry.status();
        if st.is_wt_deleted() {
            index.remove_path(rel_path)?;
            touched = true;
        } else if st.is_wt_new() || st.is_wt_modified() || st.is_wt_renamed() || st.is_wt_typechange() {
            index.add_path(rel_path)?;
            touched = true;
        }
    }

    if touched {
        index.write()?;
    }

    let tree_oid = index.write_tree()?;
    let head_tree_oid = repo.head().ok().and_then(|h| h.peel_to_tree().ok()).map(|t| t.id());
    match head_tree_oid {
        Some(head_oid) => Ok(head_oid != tree_oid),
        None => Ok(!index.is_empty()),
    }
}

fn current_branch_ref(repo: &Repository) -> String {
    repo.head()
        .ok()
        .and_then(|h| h.name().map(ToOwned::to_owned))
        .unwrap_or_else(|| "refs/heads/main".to_owned())
}

fn make_conflict_copy_rel_path(sync_folder: &Path, rel_path: &Path, timestamp: &str) -> PathBuf {
    let parent = rel_path.parent();
    let stem = rel_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("note");
    let ext = rel_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("md");

    for suffix in 0..1000 {
        let file_name = if suffix == 0 {
            format!("{stem}.conflict-{timestamp}.{ext}")
        } else {
            format!("{stem}.conflict-{timestamp}-{suffix}.{ext}")
        };
        let candidate_rel = match parent {
            Some(p) if !p.as_os_str().is_empty() => p.join(&file_name),
            _ => PathBuf::from(&file_name),
        };
        if !sync_folder.join(&candidate_rel).exists() {
            return candidate_rel;
        }
    }
    rel_path.to_path_buf()
}

fn path_to_git_str(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn resolve_merge_conflicts(
    sync_folder: &Path,
    merge_index: &mut git2::Index,
    outcome: &mut PullOutcome,
) -> Result<(), StorageError> {
    let timestamp = Utc::now().format("%Y%m%d-%H%M%S").to_string();
    let mut conflicts = Vec::new();
    for item in merge_index.conflicts()? {
        let conflict = item?;
        conflicts.push((conflict.our, conflict.their));
    }

    for (our_opt, their_opt) in conflicts {
        let rel_bytes = our_opt
            .as_ref()
            .or(their_opt.as_ref())
            .map(|e| e.path.clone())
            .ok_or_else(|| StorageError::Sync("empty conflict entry".to_owned()))?;
        let rel_str = String::from_utf8_lossy(&rel_bytes).into_owned();
        let rel_path = Path::new(&rel_str);

        merge_index.conflict_remove(rel_path)?;

        if let Some(mut our) = our_opt {
            our.flags &= !0x3000;
            merge_index.add(&our)?;
        }

        if let Some(mut their) = their_opt {
            let conflict_rel = make_conflict_copy_rel_path(sync_folder, rel_path, &timestamp);
            let conflict_disk = sync_folder.join(&conflict_rel);
            their.path = path_to_git_str(&conflict_rel).into_bytes();
            their.flags &= !0x3000;
            merge_index.add(&their)?;
            outcome.conflict_copies.push(conflict_disk);
        }
    }
    Ok(())
}
fn current_branch_short(repo: &Repository) -> String {
    repo.head()
        .ok()
        .and_then(|h| h.shorthand().map(ToOwned::to_owned))
        .unwrap_or_else(|| "main".to_owned())
}

fn find_remote_tracking_oid(repo: &Repository, branch_short: &str) -> Option<git2::Oid> {
    let candidates = [
        format!("refs/remotes/origin/{branch_short}"),
        "refs/remotes/origin/main".to_owned(),
        "refs/remotes/origin/master".to_owned(),
    ];
    for name in candidates {
        if let Ok(reference) = repo.find_reference(&name)
            && let Some(oid) = reference.target()
        {
            return Some(oid);
        }
    }
    repo.find_reference("refs/remotes/origin/HEAD")
        .ok()
        .and_then(|r| r.resolve().ok())
        .and_then(|r| r.target())
}

fn collect_tree_diff_paths(
    repo: &Repository,
    sync_folder: &Path,
    old_tree: Option<&Tree<'_>>,
    new_tree: Option<&Tree<'_>>,
    outcome: &mut PullOutcome,
) -> Result<(), StorageError> {
    let diff = repo.diff_tree_to_tree(old_tree, new_tree, None)?;
    for delta in diff.deltas() {
        match delta.status() {
            Delta::Deleted => {
                if let Some(p) = delta.old_file().path()
                    && !is_folio_internal_path(p)
                    && is_syncable_path(p)
                {
                    outcome.deleted_paths.push(sync_folder.join(p));
                }
            }
            Delta::Renamed => {
                if let Some(old_p) = delta.old_file().path()
                    && !is_folio_internal_path(old_p)
                    && is_syncable_path(old_p)
                {
                    outcome.deleted_paths.push(sync_folder.join(old_p));
                }
                if let Some(new_p) = delta.new_file().path()
                    && !is_folio_internal_path(new_p)
                    && is_syncable_path(new_p)
                {
                    outcome.updated_paths.push(sync_folder.join(new_p));
                }
            }
            Delta::Added | Delta::Modified | Delta::Copied | Delta::Typechange => {
                if let Some(p) = delta.new_file().path()
                    && !is_folio_internal_path(p)
                    && is_syncable_path(p)
                {
                    outcome.updated_paths.push(sync_folder.join(p));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn ensure_repo_config(repo: &Repository) -> Result<(), StorageError> {
    let mut cfg = repo.config()?;
    cfg.set_bool("core.autocrlf", false)?;
    Ok(())
}

fn commit_local_markdown(
    repo: &Repository,
    author_name: &str,
    author_email: &str,
) -> Result<bool, StorageError> {
    let commit_created = stage_markdown_changes(repo)?;
    if commit_created {
        if repo.head().is_err() {
            repo.set_head("refs/heads/main")?;
        }
        let sig = Signature::now(author_name, author_email)?;
        let mut index = repo.index()?;
        let tree_oid = index.write_tree()?;
        let tree = repo.find_tree(tree_oid)?;
        let message = format!("sync: {}", Utc::now().format("%Y-%m-%d %H:%M UTC"));

        let parent_commit = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
        let parents: Vec<&git2::Commit<'_>> = parent_commit.iter().collect();
        repo.commit(Some("HEAD"), &sig, &sig, &message, &tree, &parents)?;
    }
    Ok(commit_created)
}

pub fn has_pending_sync(sync_folder: &Path) -> Result<bool, StorageError> {
    let Ok(repo) = Repository::open(sync_folder) else {
        return Ok(false);
    };

    let mut opts = StatusOptions::new();
    opts.include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false);
    let statuses = repo.statuses(Some(&mut opts))?;
    for entry in statuses.iter() {
        let Some(rel_str) = entry.path() else {
            continue;
        };
        if !is_syncable_path(Path::new(rel_str)) {
            continue;
        }
        let st = entry.status();
        if st.is_wt_new()
            || st.is_wt_modified()
            || st.is_wt_deleted()
            || st.is_wt_renamed()
            || st.is_wt_typechange()
            || st.is_index_new()
            || st.is_index_modified()
            || st.is_index_deleted()
        {
            return Ok(true);
        }
    }

    if let Ok(head_ref) = repo.head()
        && let Some(local_oid) = head_ref.target()
    {
        let branch_short = current_branch_short(&repo);
        let tracking_name = format!("refs/remotes/origin/{branch_short}");
        let tracking_oid = repo.find_reference(&tracking_name).ok().and_then(|r| r.target());
        if tracking_oid != Some(local_oid) {
            return Ok(true);
        }
    }

    Ok(false)
}

pub fn link_sync_folder(
    sync_folder: &Path,
    remote_url: &str,
    token: Option<&str>,
    author_name: &str,
    author_email: &str,
) -> Result<PullOutcome, StorageError> {
    std::fs::create_dir_all(sync_folder).map_err(|e| StorageError::from_io(sync_folder, e))?;
    let repo = match Repository::open(sync_folder) {
        Ok(repo) => repo,
        Err(_) => {
            let repo = Repository::init(sync_folder)?;
            repo.set_head("refs/heads/main")?;
            repo
        }
    };
    ensure_repo_config(&repo)?;

    if repo.find_remote("origin").is_ok() {
        repo.remote_set_url("origin", remote_url)?;
    } else {
        repo.remote("origin", remote_url)?;
    }

    commit_local_markdown(&repo, author_name, author_email)?;
    let pull_outcome = pull_and_merge(sync_folder, token, author_name, author_email)?;
    let _ = commit_and_push(sync_folder, token, author_name, author_email)?;
    Ok(pull_outcome)
}

pub fn pull_and_merge(
    sync_folder: &Path,
    token: Option<&str>,
    author_name: &str,
    author_email: &str,
) -> Result<PullOutcome, StorageError> {
    let repo = Repository::open(sync_folder)?;
    ensure_repo_config(&repo)?;
    let branch_short = current_branch_short(&repo);

    {
        let mut remote = repo.find_remote("origin")?;
        let mut fetch_opts = FetchOptions::new();
        fetch_opts.remote_callbacks(make_callbacks(token));
        if let Err(err) =
            remote.fetch(&["+refs/heads/*:refs/remotes/origin/*"], Some(&mut fetch_opts), None)
        {
            if is_auth_error(&err) {
                return Err(map_git_auth_error(err, "fetch"));
            }
            return Err(StorageError::Offline(err.message().to_owned()));
        }
    }

    let Some(remote_oid) = find_remote_tracking_oid(&repo, &branch_short) else {
        return Ok(PullOutcome::default());
    };
    let fetch_commit = repo.find_annotated_commit(remote_oid)?;
    let (analysis, _) = repo.merge_analysis(&[&fetch_commit])?;

    if analysis.is_up_to_date() {
        return Ok(PullOutcome::default());
    }

    let mut outcome = PullOutcome {
        remote_changed: true,
        ..PullOutcome::default()
    };

    if analysis.is_unborn() {
        let refname = format!("refs/heads/{branch_short}");
        repo.reference(&refname, remote_oid, true, "sync initial checkout")?;
        repo.set_head(&refname)?;
        repo.checkout_head(Some(CheckoutBuilder::new().safe()))?;
        let new_tree = repo.head()?.peel_to_tree()?;
        collect_tree_diff_paths(&repo, sync_folder, None, Some(&new_tree), &mut outcome)?;
        return Ok(outcome);
    }

    if analysis.is_fast_forward() {
        let old_tree = repo.head()?.peel_to_tree()?;
        let remote_obj = repo.find_object(remote_oid, None)?;
        repo.checkout_tree(&remote_obj, Some(CheckoutBuilder::new().safe()))?;
        let mut head_ref = repo.head()?;
        head_ref.set_target(remote_oid, "sync fast-forward")?;
        let new_tree = repo.head()?.peel_to_tree()?;
        collect_tree_diff_paths(
            &repo,
            sync_folder,
            Some(&old_tree),
            Some(&new_tree),
            &mut outcome,
        )?;
        return Ok(outcome);
    }

    if analysis.is_normal() {
        let our_commit = repo.head()?.peel_to_commit()?;
        let their_commit = repo.find_commit(remote_oid)?;
        let old_tree = our_commit.tree()?;
        let mut merge_index = repo.merge_commits(&our_commit, &their_commit, None)?;

        if merge_index.has_conflicts() {
            resolve_merge_conflicts(sync_folder, &mut merge_index, &mut outcome)?;
        }

        let merged_tree_oid = merge_index.write_tree_to(&repo)?;
        let merged_tree = repo.find_tree(merged_tree_oid)?;
        repo.checkout_tree(merged_tree.as_object(), Some(CheckoutBuilder::new().safe()))?;
        let mut idx = repo.index()?;
        idx.read_tree(&merged_tree)?;
        idx.write()?;

        let sig = Signature::now(author_name, author_email)?;
        let message = format!("sync: merge {}", Utc::now().format("%Y-%m-%d %H:%M UTC"));
        repo.commit(
            Some("HEAD"),
            &sig,
            &sig,
            &message,
            &merged_tree,
            &[&our_commit, &their_commit],
        )?;
        collect_tree_diff_paths(
            &repo,
            sync_folder,
            Some(&old_tree),
            Some(&merged_tree),
            &mut outcome,
        )?;
        return Ok(outcome);
    }

    Err(StorageError::Sync("unexpected merge state".to_owned()))
}

fn is_auth_error(err: &git2::Error) -> bool {
    err.code() == git2::ErrorCode::Auth
        || err.class() == git2::ErrorClass::Ssl
        || err.message().to_ascii_lowercase().contains("authentication")
        || err.message().to_ascii_lowercase().contains("401")
        || err.message().to_ascii_lowercase().contains("403")
}

fn map_git_auth_error(err: git2::Error, action: &str) -> StorageError {
    if err.class() == git2::ErrorClass::Ssl {
        let diag = ssl_diagnostics()
            .map(|d| format!(" [CA: {d}]"))
            .unwrap_or_default();
        return StorageError::Sync(format!(
            "GitHub SSL certificate verification failed during Git {action}: {err}.{diag} Check device date/time and any VPN/AdGuard/TLS proxy."
        ));
    }
    let lower = err.message().to_ascii_lowercase();
    if lower.contains("403") {
        return StorageError::Sync(format!(
            "GitHub rejected Git {action} (HTTP 403). Verify your PAT has Repository permission 'Contents: Read and write' on this repo (or Classic PAT `repo` scope). ({err})"
        ));
    }
    if lower.contains("401") || err.code() == git2::ErrorCode::Auth {
        return StorageError::Sync(format!(
            "GitHub authentication failed during Git {action}. Verify your PAT is valid and not expired. ({err})"
        ));
    }
    StorageError::Git(err)
}

pub fn commit_and_push(
    sync_folder: &Path,
    token: Option<&str>,
    author_name: &str,
    author_email: &str,
) -> Result<PushOutcome, StorageError> {
    let repo = Repository::open(sync_folder)?;
    ensure_repo_config(&repo)?;
    let commit_created = commit_local_markdown(&repo, author_name, author_email)?;

    let Ok(head_ref) = repo.head() else {
        return Ok(PushOutcome::NothingToPush);
    };
    let Some(local_oid) = head_ref.target() else {
        return Ok(PushOutcome::NothingToPush);
    };
    let branch_short = current_branch_short(&repo);
    let tracking_ref_name = format!("refs/remotes/origin/{branch_short}");
    if !commit_created
        && let Ok(tracking_ref) = repo.find_reference(&tracking_ref_name)
        && tracking_ref.target() == Some(local_oid)
    {
        return Ok(PushOutcome::NothingToPush);
    }

    let branch_ref = current_branch_ref(&repo);
    let refspec = format!("{branch_ref}:{branch_ref}");
    let mut non_ff = false;
    let push_res = {
        let mut remote = repo.find_remote("origin")?;
        let mut callbacks = make_callbacks(token);
        callbacks.push_update_reference(|_refname, status| {
            if let Some(msg) = status {
                if msg.to_ascii_lowercase().contains("non-fast-forward")
                    || msg.to_ascii_lowercase().contains("fetch first")
                    || msg.to_ascii_lowercase().contains("rejected")
                {
                    non_ff = true;
                }
                return Err(git2::Error::from_str(msg));
            }
            Ok(())
        });

        let mut push_opts = PushOptions::new();
        push_opts.remote_callbacks(callbacks);
        remote.push(&[&refspec], Some(&mut push_opts))
    };

    match push_res {
        Ok(()) => {
            let _ = repo.reference(&tracking_ref_name, local_oid, true, "sync pushed");
            Ok(PushOutcome::Pushed { commit_created })
        }
        Err(err) => {
            if non_ff || err.code() == git2::ErrorCode::NotFastForward {
                Ok(PushOutcome::RemoteAhead)
            } else if is_auth_error(&err) {
                Err(map_git_auth_error(err, "push"))
            } else {
                Ok(PushOutcome::CommittedLocallyOffline { commit_created })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use git2::Repository;
    use std::fs;

    #[test]
    fn stages_only_markdown_files_and_pushes_to_bare_remote() {
        let dir = tempfile::tempdir().unwrap();
        let remote_dir = dir.path().join("remote.git");
        let local_dir = dir.path().join("local");

        let remote_repo = Repository::init_bare(&remote_dir).unwrap();
        remote_repo.set_head("refs/heads/main").unwrap();
        let local_repo = Repository::init(&local_dir).unwrap();
        local_repo
            .remote("origin", remote_dir.to_str().unwrap())
            .unwrap();

        fs::create_dir_all(local_dir.join("work")).unwrap();
        fs::write(local_dir.join("note.md"), "# Hello\n").unwrap();
        fs::write(local_dir.join("work/plan.markdown"), "# Plan\n").unwrap();
        fs::write(local_dir.join("screenshot.png"), [137, 80, 78, 71]).unwrap();
        fs::write(local_dir.join("scratch.tmp"), "ignore me").unwrap();

        let outcome =
            commit_and_push(&local_dir, None, "Alice", "alice@example.com").unwrap();
        assert_eq!(
            outcome,
            PushOutcome::Pushed {
                commit_created: true
            }
        );

        let verify_dir = dir.path().join("verify");
        Repository::clone(remote_dir.to_str().unwrap(), &verify_dir).unwrap();
        assert!(verify_dir.join("note.md").exists());
        assert!(verify_dir.join("work/plan.markdown").exists());
        assert!(!verify_dir.join("screenshot.png").exists());
        assert!(!verify_dir.join("scratch.tmp").exists());
    }

    #[test]
    fn pull_and_merge_fast_forwards_and_reports_updated_and_deleted_notes() {
        let dir = tempfile::tempdir().unwrap();
        let remote_dir = dir.path().join("remote.git");
        let remote_repo = Repository::init_bare(&remote_dir).unwrap();
        remote_repo.set_head("refs/heads/main").unwrap();

        let dev_a = dir.path().join("dev_a");
        let repo_a = Repository::init(&dev_a).unwrap();
        repo_a.remote("origin", remote_dir.to_str().unwrap()).unwrap();
        fs::write(dev_a.join("a.md"), "v1\n").unwrap();
        fs::write(dev_a.join("b.md"), "delete me\n").unwrap();
        commit_and_push(&dev_a, None, "Alice", "alice@example.com").unwrap();

        let dev_b = dir.path().join("dev_b");
        let repo_b = Repository::init(&dev_b).unwrap();
        repo_b.remote("origin", remote_dir.to_str().unwrap()).unwrap();
        pull_and_merge(&dev_b, None, "Bob", "bob@example.com").unwrap();

        fs::write(dev_a.join("a.md"), "v2 from A\n").unwrap();
        fs::create_dir_all(dev_a.join("sub")).unwrap();
        fs::write(dev_a.join("sub/c.md"), "new note\n").unwrap();
        fs::remove_file(dev_a.join("b.md")).unwrap();
        commit_and_push(&dev_a, None, "Alice", "alice@example.com").unwrap();

        let outcome = pull_and_merge(&dev_b, None, "Bob", "bob@example.com").unwrap();
        assert!(outcome.remote_changed);
        assert!(outcome.conflict_copies.is_empty());
        assert_eq!(fs::read_to_string(dev_b.join("a.md")).unwrap(), "v2 from A\n");
        assert_eq!(fs::read_to_string(dev_b.join("sub/c.md")).unwrap(), "new note\n");
        assert!(!dev_b.join("b.md").exists());
        assert!(outcome.updated_paths.contains(&dev_b.join("a.md")));
        assert!(outcome.updated_paths.contains(&dev_b.join("sub/c.md")));
        assert!(outcome.deleted_paths.contains(&dev_b.join("b.md")));
    }

    #[test]
    fn pull_and_merge_auto_merges_non_overlapping_edits() {
        let dir = tempfile::tempdir().unwrap();
        let remote_dir = dir.path().join("remote.git");
        let remote_repo = Repository::init_bare(&remote_dir).unwrap();
        remote_repo.set_head("refs/heads/main").unwrap();

        let dev_a = dir.path().join("dev_a");
        let repo_a = Repository::init(&dev_a).unwrap();
        repo_a.remote("origin", remote_dir.to_str().unwrap()).unwrap();
        fs::write(
            dev_a.join("shared.md"),
            "line1\nline2\nline3\nline4\nline5\n",
        )
        .unwrap();
        commit_and_push(&dev_a, None, "Alice", "alice@example.com").unwrap();

        let dev_b = dir.path().join("dev_b");
        let repo_b = Repository::init(&dev_b).unwrap();
        repo_b.remote("origin", remote_dir.to_str().unwrap()).unwrap();
        pull_and_merge(&dev_b, None, "Bob", "bob@example.com").unwrap();

        // Device A edits top line and pushes
        fs::write(
            dev_a.join("shared.md"),
            "line1-A\nline2\nline3\nline4\nline5\n",
        )
        .unwrap();
        commit_and_push(&dev_a, None, "Alice", "alice@example.com").unwrap();

        // Device B edits bottom line and commits locally
        fs::write(
            dev_b.join("shared.md"),
            "line1\nline2\nline3\nline4\nline5-B\n",
        )
        .unwrap();
        let mut idx = repo_b.index().unwrap();
        idx.add_path(Path::new("shared.md")).unwrap();
        idx.write().unwrap();
        let tree_id = idx.write_tree().unwrap();
        let tree = repo_b.find_tree(tree_id).unwrap();
        let parent = repo_b.head().unwrap().peel_to_commit().unwrap();
        let sig = Signature::now("Bob", "bob@example.com").unwrap();
        repo_b
            .commit(Some("HEAD"), &sig, &sig, "local edit", &tree, &[&parent])
            .unwrap();

        let outcome = pull_and_merge(&dev_b, None, "Bob", "bob@example.com").unwrap();
        assert!(outcome.remote_changed);
        assert!(outcome.conflict_copies.is_empty());
        assert_eq!(
            fs::read_to_string(dev_b.join("shared.md")).unwrap(),
            "line1-A\nline2\nline3\nline4\nline5-B\n"
        );
        assert!(outcome.updated_paths.contains(&dev_b.join("shared.md")));
    }

    #[test]
    fn pull_and_merge_creates_conflict_copy_without_git_markers_on_overlap() {
        let dir = tempfile::tempdir().unwrap();
        let remote_dir = dir.path().join("remote.git");
        let remote_repo = Repository::init_bare(&remote_dir).unwrap();
        remote_repo.set_head("refs/heads/main").unwrap();

        let dev_a = dir.path().join("dev_a");
        let repo_a = Repository::init(&dev_a).unwrap();
        repo_a.remote("origin", remote_dir.to_str().unwrap()).unwrap();
        fs::create_dir_all(dev_a.join("notes")).unwrap();
        fs::write(dev_a.join("notes/todo.md"), "initial\n").unwrap();
        commit_and_push(&dev_a, None, "Alice", "alice@example.com").unwrap();

        let dev_b = dir.path().join("dev_b");
        let repo_b = Repository::init(&dev_b).unwrap();
        repo_b.remote("origin", remote_dir.to_str().unwrap()).unwrap();
        pull_and_merge(&dev_b, None, "Bob", "bob@example.com").unwrap();

        // Device A edits line 1 and pushes
        fs::write(dev_a.join("notes/todo.md"), "remote version\n").unwrap();
        commit_and_push(&dev_a, None, "Alice", "alice@example.com").unwrap();

        // Device B edits line 1 locally and commits
        fs::write(dev_b.join("notes/todo.md"), "local version\n").unwrap();
        let mut idx = repo_b.index().unwrap();
        idx.add_path(Path::new("notes/todo.md")).unwrap();
        idx.write().unwrap();
        let tree_id = idx.write_tree().unwrap();
        let tree = repo_b.find_tree(tree_id).unwrap();
        let parent = repo_b.head().unwrap().peel_to_commit().unwrap();
        let sig = Signature::now("Bob", "bob@example.com").unwrap();
        repo_b
            .commit(Some("HEAD"), &sig, &sig, "local edit", &tree, &[&parent])
            .unwrap();

        let outcome = pull_and_merge(&dev_b, None, "Bob", "bob@example.com").unwrap();
        assert!(outcome.remote_changed);
        assert_eq!(
            fs::read_to_string(dev_b.join("notes/todo.md")).unwrap(),
            "local version\n"
        );
        assert_eq!(outcome.conflict_copies.len(), 1);
        let conflict_path = &outcome.conflict_copies[0];
        let name = conflict_path.file_name().unwrap().to_str().unwrap();
        assert!(name.starts_with("todo.conflict-"));
        assert!(name.ends_with(".md"));
        assert_eq!(conflict_path.parent().unwrap(), dev_b.join("notes"));
        assert_eq!(fs::read_to_string(conflict_path).unwrap(), "remote version\n");
    }

    #[test]
    fn commit_and_push_queues_local_commit_offline_and_pushes_later() {
        let dir = tempfile::tempdir().unwrap();
        let remote_dir = dir.path().join("remote.git");
        let local_dir = dir.path().join("local");

        let local_repo = Repository::init(&local_dir).unwrap();
        local_repo
            .remote("origin", remote_dir.to_str().unwrap())
            .unwrap();

        fs::write(local_dir.join("offline.md"), "written on plane\n").unwrap();

        // Remote doesn't exist yet -> offline
        let offline = commit_and_push(&local_dir, None, "Alice", "alice@example.com").unwrap();
        assert_eq!(
            offline,
            PushOutcome::CommittedLocallyOffline {
                commit_created: true
            }
        );

        // Remote becomes available -> pushes queued commit
        let remote_repo = Repository::init_bare(&remote_dir).unwrap();
        remote_repo.set_head("refs/heads/main").unwrap();
        let pushed = commit_and_push(&local_dir, None, "Alice", "alice@example.com").unwrap();
        assert_eq!(
            pushed,
            PushOutcome::Pushed {
                commit_created: false
            }
        );

        // Nothing new -> NothingToPush
        let idle = commit_and_push(&local_dir, None, "Alice", "alice@example.com").unwrap();
        assert_eq!(idle, PushOutcome::NothingToPush);
    }

    #[test]
    fn link_sync_folder_merges_non_empty_local_and_remote_with_conflict_copy() {
        let dir = tempfile::tempdir().unwrap();
        let remote_dir = dir.path().join("remote.git");
        let remote_repo = Repository::init_bare(&remote_dir).unwrap();
        remote_repo.set_head("refs/heads/main").unwrap();

        // Populate remote from Device A
        let dev_a = dir.path().join("dev_a");
        let repo_a = Repository::init(&dev_a).unwrap();
        repo_a.remote("origin", remote_dir.to_str().unwrap()).unwrap();
        fs::write(dev_a.join("remote_only.md"), "from remote\n").unwrap();
        fs::write(dev_a.join("shared.md"), "remote shared\n").unwrap();
        commit_and_push(&dev_a, None, "Alice", "alice@example.com").unwrap();

        // Device B already has a non-empty folder without .git
        let dev_b = dir.path().join("dev_b");
        fs::create_dir_all(&dev_b).unwrap();
        fs::write(dev_b.join("local_only.md"), "from local\n").unwrap();
        fs::write(dev_b.join("shared.md"), "local shared\n").unwrap();

        let outcome = link_sync_folder(
            &dev_b,
            remote_dir.to_str().unwrap(),
            None,
            "Bob",
            "bob@example.com",
        )
        .unwrap();

        assert!(outcome.remote_changed);
        assert_eq!(fs::read_to_string(dev_b.join("local_only.md")).unwrap(), "from local\n");
        assert_eq!(fs::read_to_string(dev_b.join("remote_only.md")).unwrap(), "from remote\n");
        assert_eq!(fs::read_to_string(dev_b.join("shared.md")).unwrap(), "local shared\n");
        assert!(outcome.updated_paths.contains(&dev_b.join("remote_only.md")));
        assert_eq!(outcome.conflict_copies.len(), 1);
        assert_eq!(
            fs::read_to_string(&outcome.conflict_copies[0]).unwrap(),
            "remote shared\n"
        );
    }

    #[test]
    fn has_pending_sync_detects_uncommitted_and_unpushed_markdown_changes() {
        let dir = tempfile::tempdir().unwrap();
        let remote_dir = dir.path().join("remote.git");
        let local_dir = dir.path().join("local");

        let local_repo = Repository::init(&local_dir).unwrap();
        local_repo
            .remote("origin", remote_dir.to_str().unwrap())
            .unwrap();

        // Empty repo -> nothing pending
        assert!(!has_pending_sync(&local_dir).unwrap());

        // Non-markdown file -> ignored
        fs::write(local_dir.join("img.png"), [1, 2, 3]).unwrap();
        assert!(!has_pending_sync(&local_dir).unwrap());

        // Uncommitted markdown file -> pending
        fs::write(local_dir.join("draft.md"), "# Draft\n").unwrap();
        assert!(has_pending_sync(&local_dir).unwrap());

        // Offline commit -> still pending (unpushed)
        let offline = commit_and_push(&local_dir, None, "Alice", "a@example.com").unwrap();
        assert_eq!(
            offline,
            PushOutcome::CommittedLocallyOffline {
                commit_created: true
            }
        );
        assert!(has_pending_sync(&local_dir).unwrap());

        // Remote appears -> push succeeds -> clean
        let remote_repo = Repository::init_bare(&remote_dir).unwrap();
        remote_repo.set_head("refs/heads/main").unwrap();
        commit_and_push(&local_dir, None, "Alice", "a@example.com").unwrap();
        assert!(!has_pending_sync(&local_dir).unwrap());
    }

    #[test]
    fn maps_git_403_to_actionable_pat_permission_guidance() {
        let err = git2::Error::from_str("request failed with status code: 403");
        let mapped = map_git_auth_error(err, "push");
        let msg = mapped.to_string();
        assert!(msg.contains("HTTP 403"));
        assert!(msg.contains("Contents: Read and write"));
        assert!(msg.contains("repo"));
    }

    #[test]
    fn syncs_memory_images_in_assets_across_remotes_and_ignores_root_binaries() {
        let dir = tempfile::tempdir().unwrap();
        let remote_dir = dir.path().join("remote.git");
        let remote_repo = Repository::init_bare(&remote_dir).unwrap();
        remote_repo.set_head("refs/heads/main").unwrap();

        let dev_a = dir.path().join("dev_a");
        let dev_b = dir.path().join("dev_b");
        link_sync_folder(&dev_a, remote_dir.to_str().unwrap(), None, "A", "a@ex.com").unwrap();

        // Stray non-md binary at root is ignored; assets/*.png is tracked & pushed
        fs::write(dev_a.join("ignored.bin"), [9, 8, 7]).unwrap();
        fs::create_dir_all(dev_a.join("assets")).unwrap();
        fs::write(dev_a.join("assets/day1.png"), [137, 80, 78, 71]).unwrap();
        fs::write(dev_a.join("day1.md"), "![day1](assets/day1.png)\n").unwrap();

        assert!(has_pending_sync(&dev_a).unwrap());
        let pushed = commit_and_push(&dev_a, None, "A", "a@ex.com").unwrap();
        assert_eq!(pushed, PushOutcome::Pushed { commit_created: true });

        link_sync_folder(&dev_b, remote_dir.to_str().unwrap(), None, "B", "b@ex.com").unwrap();
        assert_eq!(fs::read(dev_b.join("assets/day1.png")).unwrap(), vec![137, 80, 78, 71]);
        assert!(!dev_b.join("ignored.bin").exists());
    }

    #[test]
    fn syncs_folio_trash_and_history_across_remotes_while_ignoring_index_cache() {
        let dir = tempfile::tempdir().unwrap();
        let remote_dir = dir.path().join("remote.git");
        let remote_repo = Repository::init_bare(&remote_dir).unwrap();
        remote_repo.set_head("refs/heads/main").unwrap();

        let dev_a = dir.path().join("dev_a");
        let dev_b = dir.path().join("dev_b");
        link_sync_folder(&dev_a, remote_dir.to_str().unwrap(), None, "A", "a@ex.com").unwrap();

        fs::create_dir_all(dev_a.join(".folio/trash/1700-alpha")).unwrap();
        fs::create_dir_all(dev_a.join(".folio/history/beta-1234")).unwrap();
        fs::write(
            dev_a.join(".folio/trash/1700-alpha/meta.json"),
            r#"{"id":"1700-alpha"}"#,
        )
        .unwrap();
        fs::write(dev_a.join(".folio/trash/1700-alpha/payload.md"), "# Alpha").unwrap();
        fs::write(
            dev_a.join(".folio/history/beta-1234/0001.json"),
            r#"{"rev_id":"0001"}"#,
        )
        .unwrap();
        fs::write(dev_a.join(".folio/history/beta-1234/0001.md"), "# Beta v1").unwrap();
        fs::write(dev_a.join(".folio/index.json"), "{}").unwrap();

        let pushed = commit_and_push(&dev_a, None, "A", "a@ex.com").unwrap();
        assert_eq!(pushed, PushOutcome::Pushed { commit_created: true });

        link_sync_folder(&dev_b, remote_dir.to_str().unwrap(), None, "B", "b@ex.com").unwrap();
        assert!(dev_b.join(".folio/trash/1700-alpha/meta.json").is_file());
        assert!(dev_b.join(".folio/trash/1700-alpha/payload.md").is_file());
        assert!(dev_b.join(".folio/history/beta-1234/0001.json").is_file());
        assert!(dev_b.join(".folio/history/beta-1234/0001.md").is_file());
        assert!(!dev_b.join(".folio/index.json").exists());
    }

    #[test]
    fn recognizes_absolute_sync_folder_assets_as_syncable_and_reports_pulled_assets() {
        let dir = tempfile::tempdir().unwrap();
        let remote_dir = dir.path().join("remote.git");
        let remote_repo = Repository::init_bare(&remote_dir).unwrap();
        remote_repo.set_head("refs/heads/main").unwrap();

        let dev_a = dir.path().join("dev_a");
        let dev_b = dir.path().join("dev_b");
        link_sync_folder(&dev_a, remote_dir.to_str().unwrap(), None, "A", "a@ex.com").unwrap();
        link_sync_folder(&dev_b, remote_dir.to_str().unwrap(), None, "B", "b@ex.com").unwrap();

        fs::create_dir_all(dev_a.join("assets")).unwrap();
        let asset_disk = dev_a.join("assets/photo.jpg");
        fs::write(&asset_disk, [0xff, 0xd8, 0xff, 0xe0]).unwrap();
        let stray_disk = dev_a.join("stray.png");
        fs::write(&stray_disk, [137, 80, 78, 71]).unwrap();

        assert!(is_syncable_disk_path_in_sync_folder(&dev_a, &asset_disk));
        assert!(!is_syncable_disk_path_in_sync_folder(&dev_a, &stray_disk));
        assert!(!is_syncable_disk_path_in_sync_folder(
            &dev_b,
            &asset_disk
        ));

        commit_and_push(&dev_a, None, "A", "a@ex.com").unwrap();
        let pull = pull_and_merge(&dev_b, None, "B", "b@ex.com").unwrap();
        assert!(pull.remote_changed);
        assert!(pull.updated_paths.contains(&dev_b.join("assets/photo.jpg")));

        fs::remove_file(&asset_disk).unwrap();
        commit_and_push(&dev_a, None, "A", "a@ex.com").unwrap();
        let pull_del = pull_and_merge(&dev_b, None, "B", "b@ex.com").unwrap();
        assert!(pull_del.deleted_paths.contains(&dev_b.join("assets/photo.jpg")));
    }

    #[test]
    fn includes_ssl_diagnostics_and_guidance_on_ssl_certificate_error() {
        set_ssl_diagnostics("mozilla_roots=148(ok), device_cas=152(ok)".to_owned());
        let err = git2::Error::new(
            git2::ErrorCode::Certificate,
            git2::ErrorClass::Ssl,
            "the SSL certificate is invalid",
        );
        let mapped = map_git_auth_error(err, "fetch");
        let msg = mapped.to_string();
        assert!(msg.contains("GitHub SSL certificate verification failed during Git fetch"));
        assert!(msg.contains("mozilla_roots=148(ok), device_cas=152(ok)"));
        assert!(msg.contains("date/time"));
        assert!(msg.contains("VPN"));
    }
}
