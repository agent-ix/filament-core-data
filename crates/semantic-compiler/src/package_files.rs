//! Bounded filesystem access under explicit compiler package roots.

use std::collections::{BTreeSet, HashSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use ix_trace_rs::implements;

/// A package input could not be read under its declared root and limit.
#[derive(Debug)]
pub enum PackageFileError {
    /// The requested path would leave its declared root.
    PathEscape(PathBuf),
    /// The file exceeds the configured byte budget.
    LimitMaxInputBytes {
        /// The input path.
        path: PathBuf,
        /// The limit in bytes.
        limit: usize,
    },
    /// A filesystem or text decoding failure.
    Io {
        /// The failing path.
        path: PathBuf,
        /// The original filesystem or decoding error.
        error: io::Error,
    },
}

fn io_error(path: &Path, error: io::Error) -> PackageFileError {
    PackageFileError::Io {
        path: path.to_owned(),
        error,
    }
}

/// Filesystem access rooted at one package or search directory.
#[derive(Debug)]
pub struct PackageFiles {
    root: PathBuf,
    max_input_bytes: usize,
}

impl PackageFiles {
    /// The canonical directory used for filesystem access.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Resolves the explicitly authorized directory to its actual path.
    pub fn new(root: &Path, max_input_bytes: usize) -> Result<Self, PackageFileError> {
        let root = root.canonicalize().map_err(|error| io_error(root, error))?;
        if !root.is_dir() {
            return Err(io_error(&root, io::ErrorKind::NotADirectory.into()));
        }
        Ok(Self {
            root,
            max_input_bytes,
        })
    }

    #[implements("FR-047-AC-12")]
    fn resolve(&self, relative: &Path) -> Result<PathBuf, PackageFileError> {
        if relative
            .components()
            .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
        {
            return Err(PackageFileError::PathEscape(relative.to_owned()));
        }
        let named = self.root.join(relative);
        let real = named
            .canonicalize()
            .map_err(|error| io_error(&named, error))?;
        if real.starts_with(&self.root) {
            Ok(real)
        } else {
            Err(PackageFileError::PathEscape(relative.to_owned()))
        }
    }

    /// Returns immediate entries under a directory in stable path order.
    ///
    /// Paths are relative to this reader's root. A caller must open each
    /// returned candidate through this reader to resolve and check symlinks.
    pub fn list(&self, relative: &Path) -> Result<Vec<PathBuf>, PackageFileError> {
        let directory = self.resolve(relative)?;
        let mut entries = Vec::new();
        for entry in fs::read_dir(&directory).map_err(|error| io_error(&directory, error))? {
            let entry = entry.map_err(|error| io_error(&directory, error))?;
            entries.push(relative.join(entry.file_name()));
        }
        entries.sort();
        Ok(entries)
    }

    /// Resolves a candidate subdirectory within this search directory.
    ///
    /// A regular file yields `None`, as search paths can contain other data.
    #[implements("FR-047-AC-12")]
    pub fn open_directory(&self, relative: &Path) -> Result<Option<Self>, PackageFileError> {
        let root = self.resolve(relative)?;
        Ok(root.is_dir().then_some(Self {
            root,
            max_input_bytes: self.max_input_bytes,
        }))
    }

    /// Inventories regular source files under only the declared relative roots.
    #[implements("FR-048-AC-8")]
    pub fn source_files<'a>(
        &self,
        roots: impl IntoIterator<Item = &'a Path>,
    ) -> Result<Vec<PathBuf>, PackageFileError> {
        let mut files = BTreeSet::new();
        for root in roots {
            match self.open_directory(root) {
                Ok(Some(_)) => {}
                Ok(None) => continue,
                Err(PackageFileError::Io { error, .. })
                    if error.kind() == io::ErrorKind::NotFound =>
                {
                    continue
                }
                Err(error) => return Err(error),
            }
            let mut visited = HashSet::new();
            let mut pending = vec![root.to_owned()];
            while let Some(relative) = pending.pop() {
                let real = self.resolve(&relative)?;
                let metadata = real.metadata().map_err(|error| io_error(&real, error))?;
                if metadata.is_dir() {
                    if visited.insert(real) {
                        pending.extend(self.list(&relative)?.into_iter().rev());
                    }
                } else if metadata.is_file() {
                    files.insert(relative);
                }
            }
        }
        Ok(files.into_iter().collect())
    }

    /// Reads one UTF-8 input, checking its size before and during the read.
    #[implements("FR-047-AC-15")]
    pub fn read_text(&self, relative: &Path) -> Result<String, PackageFileError> {
        let path = self.resolve(relative)?;
        let failure = |error| io_error(&path, error);
        let too_large = || PackageFileError::LimitMaxInputBytes {
            path: relative.to_owned(),
            limit: self.max_input_bytes,
        };
        let metadata = path.metadata().map_err(failure)?;
        if !metadata.is_file() {
            return Err(failure(io::ErrorKind::InvalidInput.into()));
        }
        let limit = self.max_input_bytes as u64;
        if metadata.len() > limit {
            return Err(too_large());
        }
        let mut bytes = Vec::new();
        File::open(&path)
            .map_err(failure)?
            .take(limit.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(failure)?;
        if bytes.len() > self.max_input_bytes {
            return Err(too_large());
        }
        String::from_utf8(bytes)
            .map_err(|error| failure(io::Error::new(io::ErrorKind::InvalidData, error)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    #[test]
    #[trace("FR-047-AC-15")]
    fn reads_bounded_text_from_the_declared_root() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("manifest.json"), "{}").unwrap();
        fs::write(root.path().join("oversized.json"), "{   }").unwrap();
        let host = PackageFiles::new(root.path(), 2).unwrap();
        assert_eq!(host.read_text(Path::new("manifest.json")).unwrap(), "{}");
        assert!(matches!(
            host.read_text(Path::new("oversized.json")),
            Err(PackageFileError::LimitMaxInputBytes { limit: 2, .. })
        ));
    }

    #[test]
    #[trace("FR-048-AC-8")]
    fn inventories_only_declared_source_roots_in_stable_order() {
        for order in [["b.tsp", "a.tsp"], ["a.tsp", "b.tsp"]] {
            let root = tempfile::tempdir().unwrap();
            fs::create_dir(root.path().join("src")).unwrap();
            fs::write(root.path().join("outside.tsp"), "").unwrap();
            for name in order {
                fs::write(root.path().join("src").join(name), "").unwrap();
            }
            let host = PackageFiles::new(root.path(), 8).unwrap();
            assert_eq!(
                host.source_files([Path::new("src"), Path::new("missing"), Path::new("src/")])
                    .unwrap(),
                [PathBuf::from("src/a.tsp"), PathBuf::from("src/b.tsp")]
            );
        }
    }

    #[cfg(unix)]
    #[test]
    #[trace("FR-047-AC-12")]
    fn resolves_search_candidates_only_within_the_declared_directory() {
        let search = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        fs::create_dir(search.path().join("inside")).unwrap();
        std::os::unix::fs::symlink(other.path(), search.path().join("outside")).unwrap();
        let host = PackageFiles::new(search.path(), 16).unwrap();
        assert_eq!(
            host.list(Path::new("")).unwrap(),
            [PathBuf::from("inside"), PathBuf::from("outside")]
        );
        assert!(host.open_directory(Path::new("inside")).unwrap().is_some());
        assert!(matches!(
            host.open_directory(Path::new("outside")),
            Err(PackageFileError::PathEscape(_))
        ));
    }
}
