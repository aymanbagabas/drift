use std::path::Path;
use std::process::Command;

use tui_test::{KeyAction, OpenOptions, Operation, OperationResult, RunOptions, Session};

fn press(session: &Session, key: &str) -> Result<(), tui_test::TuiTestError> {
    session.execute(Operation::Key {
        keys: vec![key.into()],
        action: KeyAction::Press,
    })?;
    Ok(())
}

fn terminal_test(
    name: &str,
    fixture: &str,
    cols: u16,
    rows: u16,
    repo: Option<&Path>,
    test: impl FnOnce(&Session) -> Result<(), Box<dyn std::error::Error>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let session = Session::new(format!("drift-{name}-{}", std::process::id()));
    let defaults = OpenOptions::default();
    let (program, args) = if cfg!(windows) {
        ("powershell.exe", vec!["-NoLogo", "-NoProfile", "-Command",
            "$ErrorActionPreference = 'Stop'; $a = @('--wrap', '--config', ('\"{0}\"' -f $env:DRIFT_TEST_CONFIG)); if ($env:DRIFT_TEST_STAGED -eq '1') { $a += '--staged' }; $p = Start-Process -FilePath $env:DRIFT_TEST_BIN -ArgumentList $a -RedirectStandardInput $env:DRIFT_TEST_FIXTURE -NoNewWindow -Wait -PassThru; exit $p.ExitCode"])
    } else {
        ("sh", vec!["-c", "if [ \"$DRIFT_TEST_STAGED\" = 1 ]; then set -- --staged; else set --; fi; exec \"$DRIFT_TEST_BIN\" --wrap --config \"$DRIFT_TEST_CONFIG\" \"$@\" < \"$DRIFT_TEST_FIXTURE\""])
    };
    let root = env!("CARGO_MANIFEST_DIR");
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        session.run(RunOptions {
            backend: defaults.backend,
            program: program.into(),
            args: args.into_iter().map(str::to_string).collect(),
            profile: defaults.profile,
            style: defaults.style,
            cols,
            rows,
            cwd: Some(repo.unwrap_or_else(|| Path::new(root)).to_string_lossy().into_owned()),
            env: vec![
                ("DRIFT_TEST_BIN".into(), env!("CARGO_BIN_EXE_drift").into()),
                ("DRIFT_TEST_CONFIG".into(), format!("{root}/themes/ansi.toml")),
                ("DRIFT_TEST_FIXTURE".into(), format!("{root}/tests/fixtures/{fixture}")),
                ("DRIFT_TEST_STAGED".into(), if repo.is_some() { "1" } else { "0" }.into()),
            ],
            wait_ready: Some(false),
            restart: false,
            timeouts: defaults.timeouts,
            recording: defaults.recording,
        })?;
        test(&session)?;
        press(&session, "q")?;
        session.execute(Operation::WaitExit { timeout_ms: Some(10_000) })?;
        match session.execute(Operation::State)? {
            OperationResult::State(state) if state.exited == Some(0) => Ok(()),
            state => Err(format!("drift did not exit successfully: {state:?}").into()),
        }
    })();
    if result.is_err() {
        eprintln!("terminal state: {:?}", session.execute(Operation::State));
    }
    let closed = session.close();
    result?;
    closed?;
    Ok(())
}

#[test]
fn navigation_with_wrapped_headers() -> Result<(), Box<dyn std::error::Error>> {
    terminal_test("navigation", "wrap.diff", 50, 40, None, |session| {
        session.get_by_text("Binary file").wait_with_timeout(Some(10_000))?;
        session.execute(Operation::Resize { cols: 28, rows: 6 })?;

        for key in ["g", "Home"] {
            press(session, "G")?;
            session.get_by_text("Bot").wait_with_timeout(Some(10_000))?;
            press(session, key)?;
            session.get_by_text("Top").wait_with_timeout(Some(10_000))?;
            session.get_by_text("commit").wait_with_timeout(Some(10_000))?;
        }

        press(session, "G")?;
        session.get_by_text("Bot").wait_with_timeout(Some(10_000))?;
        for (up, down) in [("u", "d"), ("Ctrl+u", "Ctrl+d")] {
            press(session, up)?;
            session.get_by_text("Bot").wait_hidden(Some(10_000))?;
            press(session, down)?;
            session.get_by_text("Bot").wait_with_timeout(Some(10_000))?;
        }
        Ok(())
    })
}

#[test]
fn streamed_commit_starts_at_top() -> Result<(), Box<dyn std::error::Error>> {
    terminal_test("commit", "wrap.diff", 28, 6, None, |session| {
        session.execute(Operation::WaitTitle {
            text: "new-header-tail.txt".into(),
            regex: false,
            not: false,
            timeout_ms: Some(10_000),
        })?;
        session.get_by_text("Top").wait_with_timeout(Some(10_000))?;
        session.get_by_text("commit").wait_with_timeout(Some(10_000))?;
        session.execute(Operation::Resize { cols: 29, rows: 6 })?;
        session.get_by_text("commit 0123456789abc").wait_with_timeout(Some(10_000))?;
        session.get_by_text("Top").wait_with_timeout(Some(10_000))?;
        Ok(())
    })
}

#[test]
fn oversized_single_file_starts_at_top_and_reaches_bottom() -> Result<(), Box<dyn std::error::Error>> {
    terminal_test("single-file", "wrap-single-file.diff", 28, 6, None, |session| {
        session.get_by_text("Top").wait_with_timeout(Some(10_000))?;
        session.get_by_text("diff --git").wait_with_timeout(Some(10_000))?;
        for (down, up) in [("G", "g"), ("End", "Home")] {
            press(session, down)?;
            session.get_by_text("Bot").wait_with_timeout(Some(10_000))?;
            session.get_by_text("EADER_TAIL.txt").wait_with_timeout(Some(10_000))?;
            press(session, up)?;
            session.get_by_text("Top").wait_with_timeout(Some(10_000))?;
            session.get_by_text("diff --git").wait_with_timeout(Some(10_000))?;
        }
        Ok(())
    })
}

#[test]
fn file_jump_shows_start_of_wrapped_header() -> Result<(), Box<dyn std::error::Error>> {
    terminal_test("file-jump", "wrap.diff", 50, 40, None, |session| {
        session.get_by_text("Binary file").wait_with_timeout(Some(10_000))?;
        session.execute(Operation::Resize { cols: 28, rows: 6 })?;
        press(session, "G")?;
        session.get_by_text("Bot").wait_with_timeout(Some(10_000))?;
        press(session, "[")?;
        session.get_by_text("diff --git").wait_with_timeout(Some(10_000))?;
        Ok(())
    })
}

#[test]
fn hunk_jumps_show_start_of_wrapped_header() -> Result<(), Box<dyn std::error::Error>> {
    terminal_test("hunk-jump", "wrap.diff", 50, 40, None, |session| {
        session.get_by_text("Binary file").wait_with_timeout(Some(10_000))?;
        session.execute(Operation::Resize { cols: 28, rows: 6 })?;
        for (start, state, jump) in [
            ("g", "Top", "}"), ("G", "Bot", "{"),
            ("g", "Top", ")"), ("G", "Bot", "("),
        ] {
            press(session, start)?;
            session.get_by_text(state).wait_with_timeout(Some(10_000))?;
            press(session, jump)?;
            session.get_by_text("@@ -1,2 +1,2 @@").wait_with_timeout(Some(10_000))?;
        }
        Ok(())
    })
}

#[test]
fn screen_jumps_select_visible_wrapped_rows() -> Result<(), Box<dyn std::error::Error>> {
    // A fresh session for each key: copying the same text again does not
    // change the clipboard, so a reused session cannot tell the copies apart.
    for key in ["H", "M", "L"] {
        terminal_test(&format!("screen-jump-{key}"), "wrap.diff", 50, 40, None, |session| {
            session.get_by_text("Binary file").wait_with_timeout(Some(10_000))?;
            session.execute(Operation::Resize { cols: 28, rows: 6 })?;
            press(session, "g")?;
            session.get_by_text("Top").wait_with_timeout(Some(10_000))?;
            // Every body row shows a segment of the wrapped commit header.
            press(session, key)?;
            press(session, "c")?;
            session.execute(Operation::WaitClipboard { timeout_ms: Some(10_000) })?;
            match session.execute(Operation::GetClipboard)? {
                OperationResult::Clipboard(text) if text.starts_with("commit ") => {}
                other => return Err(format!("{key} copied {other:?}").into()),
            }
            session.get_by_text("Top").wait_with_timeout(Some(10_000))?;
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn screen_middle_clamps_to_short_document() -> Result<(), Box<dyn std::error::Error>> {
    // No row wraps at this width, and the document is shorter than the body,
    // so the middle screen row is below the last row.
    terminal_test("screen-middle", "wrap.diff", 200, 40, None, |session| {
        session.get_by_text("Binary file —").wait_with_timeout(Some(10_000))?;
        press(session, "M")?;
        press(session, "c")?;
        session.execute(Operation::WaitClipboard { timeout_ms: Some(10_000) })?;
        match session.execute(Operation::GetClipboard)? {
            OperationResult::Clipboard(text) if text.starts_with("Binary file — no textual diff") => Ok(()),
            other => Err(format!("M copied {other:?}").into()),
        }
    })
}

#[test]
fn prefetched_file_starts_at_top() -> Result<(), Box<dyn std::error::Error>> {
    let repo = std::env::temp_dir().join(format!("drift-wrap-prefetch-{}", std::process::id()));
    std::fs::create_dir(&repo)?;
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let git = |args: &[&str]| -> Result<(), Box<dyn std::error::Error>> {
            let output = Command::new("git").current_dir(&repo).args(args).output()?;
            if !output.status.success() {
                return Err(format!("git {args:?}: {}", String::from_utf8_lossy(&output.stderr)).into());
            }
            Ok(())
        };
        git(&["init", "-q"])?;
        let name = "START_long_file_name_that_wraps_across_many_visual_rows_and_ends_with_HEADER_TAIL.txt";
        std::fs::write(repo.join(name), "content\n")?;
        git(&["add", "--", name])?;
        terminal_test("prefetch", "wrap-single-file.diff", 28, 6, Some(&repo), |session| {
            session.get_by_text("Top").wait_with_timeout(Some(10_000))?;
            session.get_by_text("diff --git").wait_with_timeout(Some(10_000))?;
            Ok(())
        })
    })();
    let cleanup = std::fs::remove_dir_all(&repo);
    result?;
    cleanup?;
    Ok(())
}
