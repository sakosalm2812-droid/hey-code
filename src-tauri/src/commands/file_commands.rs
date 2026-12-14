// src-tauri/src/commands/file_commands.rs
// Tauri commands for HEY file access — scoped to the user home directory.
//
// Security contract (HEY AGENTS.md):
//  - Least privilege: all paths must resolve under the user home directory
//  - Path traversal defenses: lexical normalization + canonicalization
//  - Explicit confirmation is handled upstream by the native approval flow
//    (filesystem.write/create_directory/delete are in requires_native_approval)

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Component, PathBuf};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileReadRequest {
    pub path: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileReadResponse {
    pub success: bool,
    pub path: String,
    pub content: Option<String>,
    pub size_bytes: Option<u64>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileWriteRequest {
    pub path: String,
    pub content: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileWriteResponse {
    pub success: bool,
    pub path: String,
    pub bytes_written: Option<u64>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileCreateDirRequest {
    pub path: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileCreateDirResponse {
    pub success: bool,
    pub path: String,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileListRequest {
    pub path: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileListResponse {
    pub success: bool,
    pub path: String,
    pub items: Option<Vec<FileListItem>>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileListItem {
    pub name: String,
    pub path: String,
    pub is_directory: bool,
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileDeleteRequest {
    pub path: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileDeleteResponse {
    pub success: bool,
    pub path: String,
    pub deleted: bool,
    pub error: Option<String>,
}

/// Lexically normalizes a path: resolves `.` and `..` components without
/// touching the filesystem, so traversal attempts collapse before checks.
fn lexically_normalize(path: &std::path::Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Returns the user home directory (%USERPROFILE% on Windows, $HOME elsewhere).
fn dirs_home() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("USERPROFILE").map(PathBuf::from)
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("HOME").map(PathBuf::from)
    }
}

/// Resolves a raw path to an absolute path guaranteed to live under the
/// user home directory. Canonicalizes where possible so symlinks cannot
/// escape the sandbox; falls back to ancestor-canonicalization when the
/// target does not exist yet (e.g. a write to a new file).
fn allowed_path(raw: &str) -> Result<PathBuf, String> {
    let candidate = PathBuf::from(raw);
    let absolute = if candidate.is_absolute() {
        candidate
    } else {
        std::env::current_dir()
            .map_err(|error| error.to_string())?
            .join(candidate)
    };
    let normalized = lexically_normalize(&absolute);
    let home = dirs_home().ok_or_else(|| "Could not determine the user home directory.".to_string())?;
    if !normalized.starts_with(&home) {
        return Err("Filesystem access is limited to the user home directory.".into());
    }
    // Canonical path check (defeats symlink escapes for existing paths)
    if let Ok(canonical) = fs::canonicalize(&normalized) {
        if canonical.starts_with(&home) {
            return Ok(canonical);
        }
        return Err("Filesystem access is limited to the user home directory.".into());
    }
    // Target does not exist yet — validate each existing ancestor instead
    let ancestors: Vec<_> = normalized.ancestors().collect();
    for ancestor in ancestors.iter().skip(1) {
        if let Ok(canonical_ancestor) = fs::canonicalize(ancestor) {
            if !canonical_ancestor.starts_with(&home) {
                return Err("Filesystem access is limited to the user home directory.".into());
            }
            let remainder = normalized
                .strip_prefix(ancestor)
                .map_err(|_| "Filesystem access is limited to the user home directory.".to_string())?;
            if remainder
                .components()
                .any(|component| matches!(component, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
            {
                return Err("Filesystem access is limited to the user home directory.".into());
            }
            let mut joined = canonical_ancestor;
            for component in remainder.components() {
                joined.push(component.as_os_str());
            }
            return Ok(joined);
        }
    }
    Err("Filesystem access is limited to the user home directory.".into())
}

#[tauri::command]
pub async fn file_read(request: FileReadRequest) -> Result<FileReadResponse, String> {
    let path = match allowed_path(&request.path) {
        Ok(path) => path,
        Err(error) => {
            return Ok(FileReadResponse {
                success: false,
                path: request.path,
                content: None,
                size_bytes: None,
                error: Some(error),
            })
        }
    };
    match fs::read_to_string(&path) {
        Ok(content) => Ok(FileReadResponse {
            success: true,
            path: path.to_string_lossy().to_string(),
            size_bytes: fs::metadata(&path).map(|m| m.len()).ok(),
            content: Some(content),
            error: None,
        }),
        Err(error) => Ok(FileReadResponse {
            success: false,
            path: path.to_string_lossy().to_string(),
            content: None,
            size_bytes: None,
            error: Some(error.to_string()),
        }),
    }
}

#[tauri::command]
pub async fn file_write(request: FileWriteRequest) -> Result<FileWriteResponse, String> {
    let path = match allowed_path(&request.path) {
        Ok(path) => path,
        Err(error) => {
            return Ok(FileWriteResponse {
                success: false,
                path: request.path,
                bytes_written: None,
                error: Some(error),
            })
        }
    };
    match fs::write(&path, &request.content) {
        Ok(_) => Ok(FileWriteResponse {
            success: true,
            path: path.to_string_lossy().to_string(),
            bytes_written: fs::metadata(&path).map(|m| m.len()).ok(),
            error: None,
        }),
        Err(error) => Ok(FileWriteResponse {
            success: false,
            path: path.to_string_lossy().to_string(),
            bytes_written: None,
            error: Some(error.to_string()),
        }),
    }
}

#[tauri::command]
pub async fn file_create_dir(request: FileCreateDirRequest) -> Result<FileCreateDirResponse, String> {
    let path = match allowed_path(&request.path) {
        Ok(path) => path,
        Err(error) => {
            return Ok(FileCreateDirResponse {
                success: false,
                path: request.path,
                error: Some(error),
            })
        }
    };
    match fs::create_dir_all(&path) {
        Ok(_) => Ok(FileCreateDirResponse {
            success: true,
            path: path.to_string_lossy().to_string(),
            error: None,
        }),
        Err(error) => Ok(FileCreateDirResponse {
            success: false,
            path: path.to_string_lossy().to_string(),
            error: Some(error.to_string()),
        }),
    }
}

#[tauri::command]
pub async fn file_list(request: FileListRequest) -> Result<FileListResponse, String> {
    let path = match allowed_path(&request.path) {
        Ok(path) => path,
        Err(error) => {
            return Ok(FileListResponse {
                success: false,
                path: request.path,
                items: None,
                error: Some(error),
            })
        }
    };
    match fs::read_dir(&path) {
        Ok(entries) => {
            let mut items = Vec::new();
            for entry in entries.flatten() {
                let is_directory = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
                let size_bytes = entry.metadata().map(|m| m.len()).ok();
                items.push(FileListItem {
                    name: entry.file_name().to_string_lossy().to_string(),
                    path: entry.path().to_string_lossy().to_string(),
                    is_directory,
                    size_bytes,
                });
            }
            Ok(FileListResponse {
                success: true,
                path: path.to_string_lossy().to_string(),
                items: Some(items),
                error: None,
            })
        }
        Err(error) => Ok(FileListResponse {
            success: false,
            path: path.to_string_lossy().to_string(),
            items: None,
            error: Some(error.to_string()),
        }),
    }
}

#[tauri::command]
pub async fn file_delete(request: FileDeleteRequest) -> Result<FileDeleteResponse, String> {
    let path = match allowed_path(&request.path) {
        Ok(path) => path,
        Err(error) => {
            return Ok(FileDeleteResponse {
                success: false,
                path: request.path,
                deleted: false,
                error: Some(error),
            })
        }
    };
    let result = if path.is_dir() {
        fs::remove_dir_all(&path)
    } else {
        fs::remove_file(&path)
    };
    match result {
        Ok(_) => Ok(FileDeleteResponse {
            success: true,
            path: path.to_string_lossy().to_string(),
            deleted: true,
            error: None,
        }),
        Err(error) => Ok(FileDeleteResponse {
            success: false,
            path: path.to_string_lossy().to_string(),
            deleted: false,
            error: Some(error.to_string()),
        }),
    }
}

#[cfg(test)]
mod file_command_tests {
    use super::*;

    #[test]
    fn lexical_normalization_collapses_traversal() {
        let base = PathBuf::from("/home/user");
        let path = lexically_normalize(&base.join("docs/../secret/./file.txt"));
        assert_eq!(path, PathBuf::from("/home/user/secret/file.txt"));
    }

    #[cfg(windows)]
    #[test]
    fn allowed_path_rejects_outside_home() {
        assert!(allowed_path("C:/Windows/System32/config").is_err());
    }
}