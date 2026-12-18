//! Versioned installation records; old flat maps remain readable.
use super::*;

pub(super) fn read(root: &Path, record: &str) -> Result<Files, RunError> {
    if !regular(root, record) {
        return Err(failed(
            &root.join(record),
            "installation record is not a regular file; choose another folder",
        ));
    }
    let path = root.join(record);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Files::new()),
        Err(e) => return Err(failed(&path, e)),
    };
    let parse = || -> Result<Files, serde_json::Error> {
        let value: serde_json::Value = serde_json::from_slice(&bytes)?;
        let files =
            if value.get("files").is_some_and(|v| v.is_object()) { value["files"].clone() } else { value };
        serde_json::from_value(files)
    };
    parse().map_err(|e| {
        failed(
            &path,
            format!("cannot read the previous installation: {e}; keep it and choose another output folder"),
        )
    })
}

pub(super) fn write(root: &Path, record: &str, files: &Files) -> Result<(), RunError> {
    let bytes = serde_json::to_vec_pretty(
        &serde_json::json!({"version": frost_remote::reference::skill_version(), "files": files}),
    )
    .expect("string maps serialize");
    let path = root.join(record);
    if fs::read(&path).ok().as_deref() != Some(&bytes) {
        fs::write(&path, bytes).map_err(|e| failed(&path, e))?;
    }
    Ok(())
}
