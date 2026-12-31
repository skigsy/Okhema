// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! One optional reading pointer. The caller verifies access before and after this exchange.
use crate::{fsutil, process};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    env,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const ENCODER: &str = include_str!("advanced/encoder.py");

// Only the caller's trusted local runtime may receive the verified passages.
// No interpreter, script, packages or weights are selected by workspace data.
fn external(root: &Path, key: &str) -> Result<String> {
    let value = env::var(key)?;
    let path = Path::new(&value);
    ensure!(path.is_absolute(), "expected an absolute path");
    #[cfg(windows)]
    ensure!(!value.starts_with(['\\', '/']), "expected a local drive");
    for ancestor in path.ancestors() {
        ensure!(!fsutil::is_link(ancestor)?, "linked encoder path");
    }
    crate::local(path)?;
    let resolved = fsutil::normalized_path(path)?;
    ensure!(
        !fsutil::path_starts_with(&resolved, root),
        "encoder must be outside the workspace"
    );
    Ok(value)
}

// A negative restriction can veto a request. It can never authorize one.
// Free text still needs review by the caller before asking for inference.
pub(super) fn withheld(limits: &str) -> bool {
    super::basic_only(limits)
        || limits
            .to_ascii_lowercase()
            .split(['.', '!', '?', ';'])
            .any(|clause| {
                let has = |words: &[&str]| {
                    clause
                        .split(|c: char| !c.is_alphanumeric())
                        .any(|word| words.contains(&word))
                };
                has(&[
                    "no",
                    "never",
                    "not",
                    "without",
                    "avoid",
                    "disable",
                    "disabled",
                    "forbidden",
                    "prohibited",
                    "blocked",
                    "off",
                    "don",
                ]) && has(&[
                    "ai",
                    "model",
                    "models",
                    "embedding",
                    "embeddings",
                    "encoder",
                    "encoding",
                    "semantic",
                    "inference",
                    "advanced",
                ])
            })
}

fn infer(root: &Path, rows: &[&str]) -> Result<Vec<f64>> {
    let root = fsutil::normalized_path(root)?;
    let python = external(&root, "OKHEMA_MEMORY_PYTHON")?;
    let packages = external(&root, "OKHEMA_MEMORY_PACKAGES")?;
    let model = external(&root, "OKHEMA_MEMORY_MODEL")?;
    let dir = Path::new(&packages);
    ensure!(dir.is_dir(), "missing encoder packages");
    for file in ["tokenizer.json", "model_optimized.onnx"] {
        let path = PathBuf::from(&model).join(file);
        ensure!(
            !fsutil::is_link(&path)? && path.is_file(),
            "invalid model path"
        );
    }
    let reply = process::exchange(
        dir,
        &[python],
        &["-I", "-B", "-S", "-c", ENCODER, &packages, &model],
        serde_json::to_vec(rows)?,
        Instant::now() + Duration::from_secs(12),
        4096,
        || Ok(()),
    )?;
    serde_json::from_slice(&reply).context("invalid encoder response")
}

fn lead(lines: &[usize], scores: &[f64]) -> Result<Option<Value>> {
    ensure!(
        lines.len() == scores.len() && scores.iter().all(|v| (-1.0..=1.0).contains(v)),
        "invalid passage scores"
    );
    let Some((best, &score)) = scores.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)) else {
        return Ok(None);
    };
    // Cosine similarity is not a probability. Abstain on weak or ambiguous leads.
    if score < 0.65
        || scores
            .iter()
            .enumerate()
            .any(|(i, &s)| i != best && score - s < 0.04)
    {
        return Ok(None);
    }
    Ok(Some(json!({
        "line": lines[best],
        "score": score,
        "method": "bge-small-en-v1.5",
        "action_authorized": false
    })))
}

pub(super) fn rank(
    root: &Path,
    topic: &str,
    passages: &[(usize, String)],
) -> Result<Option<Value>> {
    let mut rows = vec![topic];
    let mut lines = Vec::new();
    for (line, text) in passages {
        ensure!(
            lines.len() < 64 && text.len() <= 2048,
            "passage budget exceeded"
        );
        lines.push(*line);
        rows.push(text.as_str());
    }
    lead(&lines, &infer(root, &rows)?)
}

#[cfg(test)]
mod tests {
    use super::lead;

    #[test]
    fn only_a_complete_unambiguous_result_can_point_to_a_line() {
        let lines = [2, 6];
        for scores in [&[0.75][..], &[0.5, f64::NAN], &[0.0, 1.1]] {
            assert!(lead(&lines, scores).is_err());
        }
        for scores in [[0.01, 0.57], [0.86, 0.88], [0.92, 0.92]] {
            assert!(lead(&lines, &scores).unwrap().is_none());
        }
        let result = lead(&lines, &[0.5, 0.82]).unwrap().unwrap();
        assert_eq!(result["line"], 6);
        assert_eq!(result["action_authorized"], false);
    }
}
