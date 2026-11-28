use anyhow::Result;
use chrono::{TimeZone, Utc};
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

use eng_tracker::app::ports::{CoachRunResult, CommandOutput, CommandRunner, WorkspaceRepo};
use eng_tracker::app::{ask, coach, read, status, today, verify};
use eng_tracker::domain::coach::CoachMode;
use eng_tracker::domain::config::{AppConfig, CoachConfig, PromptTransport};
use eng_tracker::domain::error::DomainError;
use eng_tracker::domain::progress::Progress;
use eng_tracker::domain::roadmap::Roadmap;
use eng_tracker::infra::fs_repo::FsWorkspaceRepo;
use eng_tracker::infra::process::StdCommandRunner;

#[derive(Debug, Clone)]
struct RecordedCoachCall {
    coach: CoachConfig,
    prompt: String,
    interactive: bool,
    capture_stdout: bool,
}

struct MockRunner {
    test_success: bool,
    coach_calls: RefCell<Vec<RecordedCoachCall>>,
}

impl MockRunner {
    fn new(test_success: bool) -> Self {
        Self {
            test_success,
            coach_calls: RefCell::new(Vec::new()),
        }
    }
}

impl CommandRunner for MockRunner {
    fn run_in_dir(&self, _cmd: &[String], _working_dir: &Path) -> Result<CommandOutput> {
        Ok(CommandOutput {
            success: self.test_success,
            exit_code: Some(if self.test_success { 0 } else { 101 }),
            stdout: if self.test_success {
                "1 passed".to_string()
            } else {
                String::new()
            },
            stderr: if self.test_success {
                String::new()
            } else {
                "test failed".to_string()
            },
        })
    }

    fn run_coach(
        &self,
        coach: &CoachConfig,
        prompt: &str,
        _working_dir: &Path,
        interactive: bool,
        capture_stdout: bool,
    ) -> Result<CoachRunResult> {
        self.coach_calls.borrow_mut().push(RecordedCoachCall {
            coach: coach.clone(),
            prompt: prompt.to_string(),
            interactive,
            capture_stdout,
        });
        Ok(CoachRunResult {
            exit_code: 0,
            stdout: if capture_stdout {
                Some("# Cours\n\nComplexité : $$\\Theta(n \\log n)$$".to_string())
            } else {
                None
            },
        })
    }
}

fn setup_workspace_from_repo() -> TempDir {
    let dir = TempDir::new().expect("create temp dir");
    let root = dir.path();

    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace parent")
        .to_path_buf();

    fs::create_dir_all(root.join("curriculum")).unwrap();
    fs::create_dir_all(root.join("state")).unwrap();
    fs::create_dir_all(root.join("prompts")).unwrap();
    fs::create_dir_all(root.join("adr")).unwrap();

    fs::copy(repo_root.join("config.toml"), root.join("config.toml")).unwrap();
    fs::copy(
        repo_root.join("curriculum/roadmap.toml"),
        root.join("curriculum/roadmap.toml"),
    )
    .unwrap();
    fs::copy(
        repo_root.join("state/progress.toml"),
        root.join("state/progress.toml"),
    )
    .unwrap();
    for prompt in [
        "ask.md",
        "lesson.md",
        "quiz.md",
        "socratic.md",
        "review_solid.md",
        "break_design.md",
    ] {
        fs::copy(
            repo_root.join("prompts").join(prompt),
            root.join("prompts").join(prompt),
        )
        .unwrap();
    }
    fs::copy(
        repo_root.join("adr/000-template.md"),
        root.join("adr/000-template.md"),
    )
    .unwrap();

    dir
}

#[test]
fn parses_real_roadmap_and_config_toml() {
    let dir = setup_workspace_from_repo();
    let repo = FsWorkspaceRepo::new(dir.path().to_path_buf());

    let config: AppConfig = repo.load_config().expect("load config.toml");
    assert_eq!(config.coach.cmd, "agy");
    assert_eq!(
        config.coach.print_args,
        vec!["--model", "gemini-pro-orchestrator-neon", "-p"]
    );
    assert_eq!(
        config.coach.interactive_args,
        vec!["--model", "gemini-pro-orchestrator-neon", "-i"]
    );
    assert_eq!(config.coach.interactive_modes, vec![CoachMode::Quiz]);
    assert_eq!(config.coach.transport, PromptTransport::Arg);

    let roadmap: Roadmap = repo.load_roadmap().expect("load roadmap.toml");
    assert_eq!(roadmap.program.duration_weeks, 12);
    assert_eq!(roadmap.phases.len(), 4);
    assert_eq!(roadmap.sessions.len(), 6);
    assert_eq!(roadmap.sessions[0].id, "s01_d01");
    assert_eq!(roadmap.sessions[5].id, "s01_d06");
}

#[test]
fn today_creates_lab_scaffold_idempotently() {
    let dir = setup_workspace_from_repo();
    let repo = FsWorkspaceRepo::new(dir.path().to_path_buf());

    let first = today::execute_today(&repo).expect("first today");
    assert_eq!(first.session.id, "s01_d01");
    assert!(!first.created_files.is_empty());
    assert!(dir.path().join("labs/s01_d01/pseudocode.md").is_file());
    assert!(dir.path().join("labs/s01_d01/Cargo.toml").is_file());
    assert!(dir.path().join("labs/s01_d01/src/lib.rs").is_file());

    // Modify pseudocode and verify re-running today does not overwrite it
    let pseudo_path = dir.path().join("labs/s01_d01/pseudocode.md");
    fs::write(&pseudo_path, "custom content").unwrap();

    let second = today::execute_today(&repo).expect("second today");
    assert!(second.created_files.is_empty());
    assert_eq!(fs::read_to_string(&pseudo_path).unwrap(), "custom content");
}

#[test]
fn verify_rejects_empty_template_and_failing_tests_then_passes_and_records() {
    let dir = setup_workspace_from_repo();
    let repo = FsWorkspaceRepo::new(dir.path().to_path_buf());

    today::execute_today(&repo).expect("init s01_d01");

    // 1. Fails when pseudocode is untouched and tests fail
    let failing_runner = MockRunner::new(false);
    let res = verify::execute_verify(&repo, &failing_runner, None).expect("verify runs");
    assert!(!res.passed);
    assert!(!res.newly_completed);
    assert!(repo.load_progress().unwrap().completed.is_empty());
    assert!(!dir.path().join("journal/week-01.md").exists());

    // 2. Fill pseudocode beyond min_non_template_lines, still fails if tests fail
    let pseudo_path = dir.path().join("labs/s01_d01/pseudocode.md");
    let mut content = fs::read_to_string(&pseudo_path).unwrap();
    for i in 1..=12 {
        content.push_str(&format!("\nLigne de preuve {i} : invariant vérifié."));
    }
    fs::write(&pseudo_path, content).unwrap();

    let res_test_fail = verify::execute_verify(&repo, &failing_runner, None).expect("verify runs");
    assert!(!res_test_fail.passed);
    assert!(repo.load_progress().unwrap().completed.is_empty());

    // 3. Passes when tests pass -> updates progress, writes journal, returns commit suggestion
    let passing_runner = MockRunner::new(true);
    let ts = Utc.with_ymd_and_hms(2026, 11, 27, 14, 30, 0).unwrap();
    let res_ok =
        verify::execute_verify_at(&repo, &passing_runner, None, ts).expect("verify passes");
    assert!(res_ok.passed);
    assert!(res_ok.newly_completed);
    assert!(res_ok
        .commit_suggestion
        .as_deref()
        .unwrap_or("")
        .starts_with("feat(s01_d01):"));

    let progress: Progress = repo.load_progress().unwrap();
    assert_eq!(progress.completed.len(), 1);
    assert_eq!(progress.completed[0].session_id, "s01_d01");

    let journal = fs::read_to_string(dir.path().join("journal/week-01.md")).unwrap();
    assert!(journal.contains("s01_d01"));

    // 4. Next `today` advances to s01_d02 (Python or Rust)
    let next = today::execute_today(&repo).expect("next today");
    assert_eq!(next.session.id, "s01_d02");

    // 5. Re-verifying s01_d01 is idempotent (no duplicate journal or progress entry)
    let rerun = verify::execute_verify_at(&repo, &passing_runner, Some("s01_d01"), ts).unwrap();
    assert!(rerun.passed);
    assert!(!rerun.newly_completed);
    assert_eq!(repo.load_progress().unwrap().completed.len(), 1);

    // 6. Status reflects 1/6 completed and streak 1
    let report = status::execute_status_on(&repo, ts.date_naive()).unwrap();
    assert_eq!(report.completed_sessions, 1);
    assert_eq!(report.total_sessions, 6);
    assert_eq!(report.current_streak, 1);
}

#[test]
fn coach_assembles_prompt_ignoring_build_artifacts_and_respects_dry_run() {
    let dir = setup_workspace_from_repo();
    let repo = FsWorkspaceRepo::new(dir.path().to_path_buf());
    today::execute_today(&repo).expect("init s01_d01");

    // Create ignored directories/files that must NOT leak into the prompt
    let lab_dir = dir.path().join("labs/s01_d01");
    fs::create_dir_all(lab_dir.join("target/debug")).unwrap();
    fs::write(
        lab_dir.join("target/debug/artifact.txt"),
        "SHOULD_BE_IGNORED",
    )
    .unwrap();
    fs::create_dir_all(lab_dir.join(".venv")).unwrap();
    fs::write(lab_dir.join(".venv/secret.py"), "SHOULD_BE_IGNORED_VENV").unwrap();
    fs::write(lab_dir.join("Cargo.lock"), "SHOULD_BE_IGNORED_LOCK").unwrap();

    let runner = MockRunner::new(true);
    let dry = coach::execute_coach(&repo, &runner, CoachMode::Socratic, None, true, None, false)
        .expect("dry run coach");
    assert!(runner.coach_calls.borrow().is_empty());
    assert!(!dry.interactive);
    assert!(dry.prompt.contains("tuteur socratique"));
    assert!(dry.prompt.contains("s01_d01"));
    assert!(dry.prompt.contains("src/lib.rs"));
    assert!(!dry.prompt.contains("SHOULD_BE_IGNORED"));

    let live = coach::execute_coach(
        &repo,
        &runner,
        CoachMode::ReviewSolid,
        None,
        false,
        None,
        true,
    )
    .expect("live coach");
    assert_eq!(live.exit_code, Some(0));
    assert_eq!(
        live.response_markdown.as_deref(),
        Some("# Cours\n\nComplexité : $$\\Theta(n \\log n)$$")
    );
    let calls = runner.coach_calls.borrow();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].coach.cmd, "agy");
    assert!(!calls[0].interactive);
    assert!(calls[0].capture_stdout);
    assert!(calls[0].prompt.contains("revue de code exigeante"));
}

#[test]
fn coach_lesson_and_quiz_filter_lab_context_and_resolve_interactive() {
    let dir = setup_workspace_from_repo();
    let repo = FsWorkspaceRepo::new(dir.path().to_path_buf());
    today::execute_today(&repo).expect("init s01_d01");
    fs::write(
        dir.path().join("labs/s01_d01/pseudocode.md"),
        "SECRET_PSEUDOCODE",
    )
    .unwrap();

    let runner = MockRunner::new(true);

    let lesson = coach::execute_coach(&repo, &runner, CoachMode::Lesson, None, false, None, true)
        .expect("lesson coach");
    assert!(!lesson.interactive);
    assert!(!lesson.prompt.contains("SECRET_PSEUDOCODE"));
    assert!(!lesson.prompt.contains("src/lib.rs"));
    assert!(lesson.prompt.contains("Intuition"));
    let saved_path = lesson.saved_lesson_path.expect("lesson.md saved");
    assert!(saved_path.ends_with("labs/s01_d01/lesson.md"));
    let saved_content = fs::read_to_string(&saved_path).unwrap();
    assert_eq!(saved_content, "# Cours\n\nComplexité : Θ(n log n)");
    assert_eq!(
        lesson.response_markdown.as_deref(),
        Some("# Cours\n\nComplexité : Θ(n log n)")
    );

    // lesson.md must be ignored when collecting lab sources for socratic/review_solid/break_design
    let collected = repo.collect_lab_sources("s01_d01").unwrap();
    assert!(collected.iter().all(|f| f.relative_path != "lesson.md"));
    let socratic =
        coach::execute_coach(&repo, &runner, CoachMode::Socratic, None, true, None, false)
            .expect("socratic dry run");
    assert!(!socratic.prompt.contains("Complexité : Θ(n log n)"));

    let quiz = coach::execute_coach(&repo, &runner, CoachMode::Quiz, None, false, None, true)
        .expect("quiz coach");
    assert!(quiz.interactive);
    assert!(quiz.response_markdown.is_none());
    assert!(quiz.saved_lesson_path.is_none());
    assert!(!quiz.prompt.contains("SECRET_PSEUDOCODE"));
    assert!(quiz.prompt.contains("UNE SEULE QUESTION À LA FOIS"));

    let forced_print = coach::execute_coach(
        &repo,
        &runner,
        CoachMode::Quiz,
        None,
        false,
        Some(false),
        true,
    )
    .expect("quiz forced print");
    assert!(!forced_print.interactive);
    assert_eq!(
        forced_print.response_markdown.as_deref(),
        Some("# Cours\n\nComplexité : $$\\Theta(n \\log n)$$")
    );

    let forced_interactive = coach::execute_coach(
        &repo,
        &runner,
        CoachMode::Socratic,
        None,
        false,
        Some(true),
        true,
    )
    .expect("socratic forced interactive");
    assert!(forced_interactive.interactive);
    assert!(forced_interactive.response_markdown.is_none());
}

#[test]
fn std_command_runner_sends_prompt_via_stdin_arg_and_captures_stdout() {
    let dir = TempDir::new().expect("create temp dir");
    let runner = StdCommandRunner;
    let prompt = "Ligne 1\nLigne 2 — éàç";

    let stdin_out = dir.path().join("stdin_captured.txt");
    let stdin_cfg = CoachConfig {
        cmd: "sh".to_string(),
        print_args: vec![
            "-c".to_string(),
            "cat > \"$1\" && printf \"# Titre\\n\"".to_string(),
            "_".to_string(),
            stdin_out.to_string_lossy().into_owned(),
        ],
        interactive_args: vec![],
        interactive_modes: vec![],
        transport: PromptTransport::Stdin,
    };
    let res = runner
        .run_coach(&stdin_cfg, prompt, dir.path(), false, true)
        .expect("run stdin coach");
    assert_eq!(res.exit_code, 0);
    assert_eq!(res.stdout.as_deref(), Some("# Titre\n"));
    assert_eq!(fs::read_to_string(&stdin_out).unwrap(), prompt);

    let arg_out = dir.path().join("arg_captured.txt");
    let arg_cfg = CoachConfig {
        cmd: "sh".to_string(),
        print_args: vec![
            "-c".to_string(),
            "printf \"%s\" \"$2\" > \"$1\" && printf \"OK\"".to_string(),
            "_".to_string(),
            arg_out.to_string_lossy().into_owned(),
        ],
        interactive_args: vec![
            "-c".to_string(),
            "printf \"INT:%s\" \"$2\" > \"$1\"".to_string(),
            "_".to_string(),
            arg_out.to_string_lossy().into_owned(),
        ],
        interactive_modes: vec![CoachMode::Quiz],
        transport: PromptTransport::Arg,
    };
    let res_arg = runner
        .run_coach(&arg_cfg, prompt, dir.path(), false, true)
        .expect("run arg coach");
    assert_eq!(res_arg.exit_code, 0);
    assert_eq!(res_arg.stdout.as_deref(), Some("OK"));
    assert_eq!(fs::read_to_string(&arg_out).unwrap(), prompt);

    let res_interactive = runner
        .run_coach(&arg_cfg, prompt, dir.path(), true, true)
        .expect("run interactive coach");
    assert_eq!(res_interactive.exit_code, 0);
    assert!(res_interactive.stdout.is_none());
    assert_eq!(
        fs::read_to_string(&arg_out).unwrap(),
        format!("INT:{prompt}")
    );
}

#[test]
fn verify_unknown_session_returns_domain_error() {
    let dir = setup_workspace_from_repo();
    let repo = FsWorkspaceRepo::new(dir.path().to_path_buf());
    let runner = MockRunner::new(true);

    let err = verify::execute_verify(&repo, &runner, Some("s99_d99")).unwrap_err();
    let domain_err = err.downcast_ref::<DomainError>();
    assert!(matches!(domain_err, Some(DomainError::SessionNotFound(_))));
}

#[test]
fn today_scaffolds_python_and_markdown_labs() {
    let dir = setup_workspace_from_repo();
    let repo = FsWorkspaceRepo::new(dir.path().to_path_buf());
    let roadmap = repo.load_roadmap().unwrap();

    let py_session = roadmap.find_session("s01_d03").unwrap();
    repo.ensure_lab_scaffold(py_session).unwrap();
    assert!(dir.path().join("labs/s01_d03/pseudocode.md").is_file());
    assert!(dir.path().join("labs/s01_d03/solution.py").is_file());
    assert!(dir.path().join("labs/s01_d03/test_solution.py").is_file());

    let md_session = roadmap.find_session("s01_d06").unwrap();
    repo.ensure_lab_scaffold(md_session).unwrap();
    assert!(dir.path().join("labs/s01_d06/pseudocode.md").is_file());
    assert!(dir.path().join("labs/s01_d06/adr-001.md").is_file());
    assert!(dir.path().join("labs/s01_d06/build-in-public.md").is_file());
}

#[test]
fn read_lesson_returns_saved_content_or_clear_errors() {
    let dir = setup_workspace_from_repo();
    let repo = FsWorkspaceRepo::new(dir.path().to_path_buf());
    let runner = MockRunner::new(true);

    // 1. Missing lesson for current session (s01_d01)
    let missing_err = read::execute_read(&repo, None).unwrap_err();
    assert_eq!(
        missing_err.to_string(),
        "Aucune leçon enregistrée pour s01_d01. Lancez d'abord : track coach lesson"
    );

    // 2. Unknown session id
    let unknown_err = read::execute_read(&repo, Some("s99_d99")).unwrap_err();
    let domain_err = unknown_err.downcast_ref::<DomainError>();
    assert!(matches!(domain_err, Some(DomainError::SessionNotFound(_))));

    // 3. Generate lesson for current session via coach and read it back (default & explicit)
    coach::execute_coach(&repo, &runner, CoachMode::Lesson, None, false, None, true)
        .expect("generate s01_d01 lesson");

    let current_read = read::execute_read(&repo, None).expect("read current lesson");
    assert_eq!(current_read.session.id, "s01_d01");
    assert_eq!(current_read.content, "# Cours\n\nComplexité : Θ(n log n)");

    // 4. Generate and read an explicit non-current session (s01_d03)
    repo.save_lesson("s01_d03", "# Algèbre linéaire\n\nNorme L2")
        .expect("save s01_d03 lesson");
    let explicit_read = read::execute_read(&repo, Some("s01_d03")).expect("read explicit lesson");
    assert_eq!(explicit_read.session.id, "s01_d03");
    assert_eq!(explicit_read.content, "# Algèbre linéaire\n\nNorme L2");
}

#[test]
fn ask_requires_lesson_and_runs_interactive_with_optional_question() {
    let dir = setup_workspace_from_repo();
    let repo = FsWorkspaceRepo::new(dir.path().to_path_buf());
    let runner = MockRunner::new(true);

    // 1. Missing lesson for current session (s01_d01)
    let missing_err = ask::execute_ask(&repo, &runner, None, None, false).unwrap_err();
    assert_eq!(
        missing_err.to_string(),
        "Aucune leçon enregistrée pour s01_d01. Lancez d'abord : track coach lesson"
    );
    assert!(runner.coach_calls.borrow().is_empty());

    // 2. Unknown session id
    let unknown_err = ask::execute_ask(&repo, &runner, Some("s99_d99"), None, false).unwrap_err();
    let domain_err = unknown_err.downcast_ref::<DomainError>();
    assert!(matches!(domain_err, Some(DomainError::SessionNotFound(_))));

    // 3. Save lesson and test dry-run without question
    repo.save_lesson("s01_d01", "# Cours\n\nInvariant de boucle")
        .expect("save lesson");
    let dry = ask::execute_ask(&repo, &runner, None, None, true).expect("ask dry run");
    assert!(runner.coach_calls.borrow().is_empty());
    assert!(dry.exit_code.is_none());
    assert!(dry.prompt.contains("tuteur de révision interactif"));
    assert!(dry.prompt.contains("Invariant de boucle"));
    assert!(!dry.prompt.contains("Question initiale de l'apprenant"));

    // 4. Live interactive invocation with explicit session & question
    repo.save_lesson("s01_d03", "# Algèbre\n\nProduit scalaire")
        .expect("save s01_d03 lesson");
    let live = ask::execute_ask(
        &repo,
        &runner,
        Some("s01_d03"),
        Some("Comment interpréter le cosinus ?"),
        false,
    )
    .expect("ask live");
    assert_eq!(live.exit_code, Some(0));
    let calls = runner.coach_calls.borrow();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].interactive);
    assert!(!calls[0].capture_stdout);
    assert!(calls[0].prompt.contains("Produit scalaire"));
    assert!(calls[0].prompt.contains("Comment interpréter le cosinus ?"));
}

#[test]
fn std_command_runner_rejects_oversized_arg_prompt() {
    let dir = TempDir::new().expect("create temp dir");
    let runner = StdCommandRunner;
    let oversized = "x".repeat(130 * 1024);
    let cfg = CoachConfig {
        cmd: "sh".to_string(),
        print_args: vec![],
        interactive_args: vec!["-c".to_string(), "true".to_string()],
        interactive_modes: vec![],
        transport: PromptTransport::Arg,
    };

    let err = runner
        .run_coach(&cfg, &oversized, dir.path(), true, false)
        .unwrap_err();
    assert!(err
        .to_string()
        .contains("dépasse la limite d'argument Linux"));
}
