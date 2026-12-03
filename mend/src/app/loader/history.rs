//! Reading a commit's files in history mode: each file's first-parent blob on the left and the
//! commit's blob on the right, both read from git by mend-core, never from the working tree (D076;
//! S085).

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use mend_core::git::{CommitFile, GitRunner};
use mend_core::review::load_commit_entry;

use super::GitLoader;

impl GitLoader {
    /// A loader reading the `files` of one commit with `runner`, which works in the repository
    /// root: each left side is the file's blob in the first parent, each right side its blob in
    /// the commit (D076). It cannot refresh.
    pub fn for_commit(files: Vec<CommitFile>, runner: GitRunner) -> io::Result<GitLoader> {
        let new_ids: HashMap<PathBuf, Option<String>> = files
            .iter()
            .map(|file| (file.file.path.clone(), file.new_id.clone()))
            .collect();
        let entries = files.into_iter().map(|file| file.file).collect();
        GitLoader::spawn_sharing(
            entries,
            Box::new(move |change| {
                let new_id = new_ids.get(&change.path).cloned().flatten();
                load_commit_entry(&runner, change, new_id.as_deref())
            }),
            Arc::default(),
        )
    }
}
