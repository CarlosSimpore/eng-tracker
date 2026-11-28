use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use crate::app::ports::{ScaffoldOutcome, WorkspaceRepo};
use crate::domain::coach::{CoachMode, SourceFile};
use crate::domain::config::AppConfig;
use crate::domain::progress::Progress;
use crate::domain::roadmap::{LabType, Roadmap, Session};
use crate::infra::templates;

const IGNORED_DIRS: &[&str] = &[
    "target",
    "__pycache__",
    ".venv",
    "venv",
    ".pytest_cache",
    ".git",
    "node_modules",
];

pub struct FsWorkspaceRepo {
    root: PathBuf,
}

impl FsWorkspaceRepo {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn discover(explicit_root: Option<PathBuf>) -> Result<Self> {
        if let Some(root) = explicit_root {
            let roadmap_path = root.join("curriculum/roadmap.toml");
            if !roadmap_path.is_file() {
                bail!(
                    "racine invalide '{}' : fichier '{}' introuvable",
                    root.display(),
                    roadmap_path.display()
                );
            }
            return Ok(Self::new(root));
        }

        let start = std::env::current_dir().context("impossible de lire le répertoire courant")?;
        let mut cursor = Some(start.as_path());
        while let Some(dir) = cursor {
            if dir.join("curriculum/roadmap.toml").is_file() {
                return Ok(Self::new(dir.to_path_buf()));
            }
            cursor = dir.parent();
        }

        bail!(
            "impossible de localiser le workspace eng-tracker depuis '{}' (curriculum/roadmap.toml introuvable)",
            start.display()
        )
    }

    fn validate_rel_path(&self, rel_path: &str) -> Result<PathBuf> {
        let candidate = Path::new(rel_path);
        if candidate.is_absolute() {
            bail!("chemin relatif attendu, reçu '{}'", rel_path);
        }
        for comp in candidate.components() {
            if matches!(
                comp,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            ) {
                bail!("chemin invalide hors du lab : '{}'", rel_path);
            }
        }
        Ok(candidate.to_path_buf())
    }

    fn write_if_missing(
        path: &Path,
        content: &str,
        created_files: &mut Vec<PathBuf>,
    ) -> Result<()> {
        if path.exists() {
            return Ok(());
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).with_context(|| {
                format!("impossible de créer le dossier '{}'", parent.display())
            })?;
        }
        fs::write(path, content)
            .with_context(|| format!("impossible d'écrire '{}'", path.display()))?;
        created_files.push(path.to_path_buf());
        Ok(())
    }

    fn read_adr_template(&self) -> Result<String> {
        let path = self.root.join("adr/000-template.md");
        if path.is_file() {
            fs::read_to_string(&path)
                .with_context(|| format!("impossible de lire '{}'", path.display()))
        } else {
            Ok(String::new())
        }
    }

    fn collect_dir_recursive(
        base: &Path,
        current: &Path,
        files: &mut BTreeMap<String, String>,
    ) -> Result<()> {
        let entries = fs::read_dir(current)
            .with_context(|| format!("impossible de lister '{}'", current.display()))?;

        for entry_res in entries {
            let entry = entry_res?;
            let path = entry.path();
            let file_name = entry.file_name();
            let name_str = file_name.to_string_lossy();

            if path.is_dir() {
                if IGNORED_DIRS.iter().any(|ignored| *ignored == name_str) {
                    continue;
                }
                Self::collect_dir_recursive(base, &path, files)?;
            } else if path.is_file() {
                if matches!(
                    name_str.as_ref(),
                    "pseudocode.md" | "lesson.md" | "Cargo.lock"
                ) {
                    continue;
                }
                if let Ok(content) = fs::read_to_string(&path) {
                    let rel = path
                        .strip_prefix(base)
                        .unwrap_or(&path)
                        .to_string_lossy()
                        .to_string();
                    files.insert(rel, content);
                }
            }
        }

        Ok(())
    }
}

impl WorkspaceRepo for FsWorkspaceRepo {
    fn root_dir(&self) -> &Path {
        &self.root
    }

    fn load_config(&self) -> Result<AppConfig> {
        let path = self.root.join("config.toml");
        if !path.is_file() {
            return Ok(AppConfig::default());
        }
        let raw = fs::read_to_string(&path)
            .with_context(|| format!("impossible de lire '{}'", path.display()))?;
        let config: AppConfig = toml::from_str(&raw)
            .with_context(|| format!("erreur de parsing TOML dans '{}'", path.display()))?;
        Ok(config)
    }

    fn load_roadmap(&self) -> Result<Roadmap> {
        let path = self.root.join("curriculum/roadmap.toml");
        let raw = fs::read_to_string(&path)
            .with_context(|| format!("impossible de lire '{}'", path.display()))?;
        let roadmap: Roadmap = toml::from_str(&raw)
            .with_context(|| format!("erreur de parsing TOML dans '{}'", path.display()))?;
        Ok(roadmap)
    }

    fn load_progress(&self) -> Result<Progress> {
        let path = self.root.join("state/progress.toml");
        if !path.is_file() {
            return Ok(Progress::default());
        }
        let raw = fs::read_to_string(&path)
            .with_context(|| format!("impossible de lire '{}'", path.display()))?;
        if raw.trim().is_empty() {
            return Ok(Progress::default());
        }
        let progress: Progress = toml::from_str(&raw)
            .with_context(|| format!("erreur de parsing TOML dans '{}'", path.display()))?;
        Ok(progress)
    }

    fn save_progress(&self, progress: &Progress) -> Result<()> {
        let state_dir = self.root.join("state");
        fs::create_dir_all(&state_dir)
            .with_context(|| format!("impossible de créer '{}'", state_dir.display()))?;

        let serialized = toml::to_string_pretty(progress)
            .context("impossible de sérialiser state/progress.toml")?;
        let tmp_path = state_dir.join("progress.toml.tmp");
        let target_path = state_dir.join("progress.toml");

        fs::write(&tmp_path, serialized)
            .with_context(|| format!("impossible d'écrire '{}'", tmp_path.display()))?;
        fs::rename(&tmp_path, &target_path).with_context(|| {
            format!(
                "impossible de remplacer '{}' par '{}'",
                target_path.display(),
                tmp_path.display()
            )
        })?;
        Ok(())
    }

    fn lab_dir(&self, session_id: &str) -> PathBuf {
        self.root.join("labs").join(session_id)
    }

    fn ensure_lab_scaffold(&self, session: &Session) -> Result<ScaffoldOutcome> {
        let lab_dir = self.lab_dir(&session.id);
        fs::create_dir_all(&lab_dir)
            .with_context(|| format!("impossible de créer '{}'", lab_dir.display()))?;

        let mut created_files = Vec::new();
        let pseudocode = templates::pseudocode_template(session);
        Self::write_if_missing(
            &lab_dir.join("pseudocode.md"),
            &pseudocode,
            &mut created_files,
        )?;

        match session.lab_type {
            LabType::Rust => {
                Self::write_if_missing(
                    &lab_dir.join("Cargo.toml"),
                    &templates::rust_cargo_toml(session),
                    &mut created_files,
                )?;
                Self::write_if_missing(
                    &lab_dir.join("src/lib.rs"),
                    &templates::rust_lib_rs(session),
                    &mut created_files,
                )?;
            }
            LabType::Python => {
                Self::write_if_missing(
                    &lab_dir.join("solution.py"),
                    &templates::python_solution_py(session),
                    &mut created_files,
                )?;
                Self::write_if_missing(
                    &lab_dir.join("test_solution.py"),
                    &templates::python_test_solution_py(session),
                    &mut created_files,
                )?;
            }
            LabType::Markdown => {
                for deliverable in &session.verification.deliverables {
                    if deliverable == "pseudocode.md" {
                        continue;
                    }
                    let rel = self.validate_rel_path(deliverable)?;
                    let content = self.deliverable_template(session, deliverable)?;
                    Self::write_if_missing(&lab_dir.join(rel), &content, &mut created_files)?;
                }
            }
        }

        Ok(ScaffoldOutcome {
            lab_dir,
            created_files,
        })
    }

    fn deliverable_template(&self, session: &Session, rel_path: &str) -> Result<String> {
        if rel_path == "pseudocode.md" {
            return Ok(templates::pseudocode_template(session));
        }
        if rel_path.starts_with("adr") && rel_path.ends_with(".md") {
            let adr = self.read_adr_template()?;
            if !adr.is_empty() {
                return Ok(adr);
            }
        }
        if rel_path.contains("build-in-public") {
            return Ok(templates::build_in_public_template(session));
        }
        Ok(templates::generic_markdown_template(session, rel_path))
    }

    fn read_lab_file(&self, session_id: &str, rel_path: &str) -> Result<Option<String>> {
        let rel = self.validate_rel_path(rel_path)?;
        let path = self.lab_dir(session_id).join(rel);
        if !path.is_file() {
            return Ok(None);
        }
        let content = fs::read_to_string(&path)
            .with_context(|| format!("impossible de lire '{}'", path.display()))?;
        Ok(Some(content))
    }

    fn read_lesson(&self, session_id: &str) -> Result<Option<String>> {
        self.read_lab_file(session_id, "lesson.md")
    }

    fn save_lesson(&self, session_id: &str, content: &str) -> Result<PathBuf> {
        let lab_dir = self.lab_dir(session_id);
        fs::create_dir_all(&lab_dir)
            .with_context(|| format!("impossible de créer '{}'", lab_dir.display()))?;

        let tmp_path = lab_dir.join("lesson.md.tmp");
        let target_path = lab_dir.join("lesson.md");

        fs::write(&tmp_path, content)
            .with_context(|| format!("impossible d'écrire '{}'", tmp_path.display()))?;
        fs::rename(&tmp_path, &target_path).with_context(|| {
            format!(
                "impossible de remplacer '{}' par '{}'",
                target_path.display(),
                tmp_path.display()
            )
        })?;
        Ok(target_path)
    }

    fn collect_lab_sources(&self, session_id: &str) -> Result<Vec<SourceFile>> {
        let lab_dir = self.lab_dir(session_id);
        if !lab_dir.is_dir() {
            return Ok(Vec::new());
        }

        let mut map = BTreeMap::new();
        Self::collect_dir_recursive(&lab_dir, &lab_dir, &mut map)?;

        Ok(map
            .into_iter()
            .map(|(relative_path, content)| SourceFile {
                relative_path,
                content,
            })
            .collect())
    }

    fn read_prompt_template(&self, mode: CoachMode) -> Result<String> {
        let path = self.root.join("prompts").join(mode.template_filename());
        fs::read_to_string(&path)
            .with_context(|| format!("impossible de lire le prompt '{}'", path.display()))
    }

    fn read_ask_template(&self) -> Result<String> {
        let path = self.root.join("prompts/ask.md");
        fs::read_to_string(&path)
            .with_context(|| format!("impossible de lire le prompt '{}'", path.display()))
    }

    fn append_journal_entry(&self, week: u32, entry: &str) -> Result<PathBuf> {
        let journal_dir = self.root.join("journal");
        fs::create_dir_all(&journal_dir)
            .with_context(|| format!("impossible de créer '{}'", journal_dir.display()))?;

        let path = journal_dir.join(format!("week-{week:02}.md"));
        let needs_header = !path.exists()
            || fs::metadata(&path)
                .map(|meta| meta.len() == 0)
                .unwrap_or(true);

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .with_context(|| format!("impossible d'ouvrir '{}'", path.display()))?;

        if needs_header {
            writeln!(file, "# Journal d'ingénierie — Semaine {week:02}\n")?;
        }
        file.write_all(entry.as_bytes())
            .with_context(|| format!("impossible d'écrire dans '{}'", path.display()))?;

        Ok(path)
    }
}
