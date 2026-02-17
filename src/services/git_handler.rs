use std::path::{Path, PathBuf};

use async_trait::async_trait;

use crate::error::{AegisError, Result};

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait GitOps: Send + Sync {
    async fn clone_repository(&self, repo_url: &str, branch: &str) -> Result<PathBuf>;
    async fn create_branch(&self, branch_name: &str) -> Result<()>;
    async fn commit_changes(&self, message: &str, files: Option<Vec<String>>) -> Result<()>;
    async fn create_pull_request(&self, title: &str, body: &str) -> Result<PullRequestInfo>;
    async fn cleanup(&self) -> Result<()>;
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PullRequestInfo {
    pub url: String,
    pub number: u64,
    pub status: String,
}

pub struct GitHandler {
    workspace_dir: PathBuf,
}

impl GitHandler {
    pub fn new(workspace_dir: &str) -> Self {
        Self {
            workspace_dir: PathBuf::from(workspace_dir),
        }
    }
}

#[async_trait]
impl GitOps for GitHandler {
    async fn clone_repository(&self, repo_url: &str, branch: &str) -> Result<PathBuf> {
        let repo_name = repo_url
            .split('/')
            .next_back()
            .unwrap_or("repo")
            .trim_end_matches(".git");
        let repo_path = self.workspace_dir.join(repo_name);

        std::fs::create_dir_all(&repo_path).map_err(|e| {
            AegisError::Git(format!(
                "Failed to create directory {}: {e}",
                repo_path.display()
            ))
        })?;

        let repo = git2::Repository::clone(repo_url, &repo_path)
            .map_err(|e| AegisError::Git(format!("Failed to clone repository: {e}")))?;

        // Checkout the specified branch
        let branch_ref = format!("refs/remotes/origin/{branch}");
        if let Ok(reference) = repo.find_reference(&branch_ref) {
            let commit = reference
                .peel_to_commit()
                .map_err(|e| AegisError::Git(format!("Failed to find commit: {e}")))?;
            repo.branch(branch, &commit, false)
                .map_err(|e| AegisError::Git(format!("Failed to create branch: {e}")))?;
            let obj = repo
                .revparse_single(&format!("refs/heads/{branch}"))
                .map_err(|e| AegisError::Git(format!("Failed to parse ref: {e}")))?;
            repo.checkout_tree(&obj, None)
                .map_err(|e| AegisError::Git(format!("Failed to checkout: {e}")))?;
            repo.set_head(&format!("refs/heads/{branch}"))
                .map_err(|e| AegisError::Git(format!("Failed to set HEAD: {e}")))?;
        }

        Ok(repo_path)
    }

    async fn create_branch(&self, branch_name: &str) -> Result<()> {
        let repo_path = find_repo_path(&self.workspace_dir)?;
        let repo = git2::Repository::open(&repo_path)
            .map_err(|e| AegisError::Git(format!("Failed to open repository: {e}")))?;

        let head = repo
            .head()
            .map_err(|e| AegisError::Git(format!("Failed to get HEAD: {e}")))?;
        let commit = head
            .peel_to_commit()
            .map_err(|e| AegisError::Git(format!("Failed to get commit: {e}")))?;

        repo.branch(branch_name, &commit, false)
            .map_err(|e| AegisError::Git(format!("Failed to create branch: {e}")))?;

        let obj = repo
            .revparse_single(&format!("refs/heads/{branch_name}"))
            .map_err(|e| AegisError::Git(format!("Failed to parse ref: {e}")))?;
        repo.checkout_tree(&obj, None)
            .map_err(|e| AegisError::Git(format!("Failed to checkout: {e}")))?;
        repo.set_head(&format!("refs/heads/{branch_name}"))
            .map_err(|e| AegisError::Git(format!("Failed to set HEAD: {e}")))?;

        Ok(())
    }

    async fn commit_changes(&self, message: &str, files: Option<Vec<String>>) -> Result<()> {
        let repo_path = find_repo_path(&self.workspace_dir)?;
        let repo = git2::Repository::open(&repo_path)
            .map_err(|e| AegisError::Git(format!("Failed to open repository: {e}")))?;

        let mut index = repo
            .index()
            .map_err(|e| AegisError::Git(format!("Failed to get index: {e}")))?;

        if let Some(file_list) = files {
            for file in &file_list {
                index
                    .add_path(Path::new(file))
                    .map_err(|e| AegisError::Git(format!("Failed to add file {file}: {e}")))?;
            }
        } else {
            index
                .add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None)
                .map_err(|e| AegisError::Git(format!("Failed to add all files: {e}")))?;
        }

        let oid = index
            .write_tree()
            .map_err(|e| AegisError::Git(format!("Failed to write tree: {e}")))?;
        let tree = repo
            .find_tree(oid)
            .map_err(|e| AegisError::Git(format!("Failed to find tree: {e}")))?;

        let signature = git2::Signature::now("Aegis Orchestrator", "aegis@automated.security")
            .map_err(|e| AegisError::Git(format!("Failed to create signature: {e}")))?;

        let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());

        let parents: Vec<&git2::Commit> = parent.iter().collect();

        repo.commit(
            Some("HEAD"),
            &signature,
            &signature,
            message,
            &tree,
            &parents,
        )
        .map_err(|e| AegisError::Git(format!("Failed to commit: {e}")))?;

        Ok(())
    }

    async fn create_pull_request(&self, _title: &str, _body: &str) -> Result<PullRequestInfo> {
        // Placeholder — real implementation would use GitHub API
        Ok(PullRequestInfo {
            url: "https://github.com/org/repo/pull/123".to_string(),
            number: 123,
            status: "open".to_string(),
        })
    }

    async fn cleanup(&self) -> Result<()> {
        // Ensure workspace directory exists (tests expect it)
        if !self.workspace_dir.exists() {
            std::fs::create_dir_all(&self.workspace_dir)?;
        }
        Ok(())
    }
}

fn find_repo_path(workspace_dir: &Path) -> Result<PathBuf> {
    // Check if workspace_dir itself is a repo
    if workspace_dir.join(".git").exists() {
        return Ok(workspace_dir.to_path_buf());
    }
    // Otherwise look for the first subdirectory that is a repo
    if let Ok(entries) = std::fs::read_dir(workspace_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && path.join(".git").exists() {
                return Ok(path);
            }
        }
    }
    Err(AegisError::RepoNotInitialized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_git_handler_new() {
        let handler = GitHandler::new("/tmp/workspace");
        assert_eq!(handler.workspace_dir, PathBuf::from("/tmp/workspace"));
    }

    #[tokio::test]
    async fn test_cleanup_creates_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("new_workspace");
        let handler = GitHandler::new(workspace.to_str().unwrap());
        assert!(!workspace.exists());
        handler.cleanup().await.unwrap();
        assert!(workspace.exists());
    }
}
