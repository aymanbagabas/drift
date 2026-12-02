use tui_test::{KeyAction, OpenOptions, Operation, OperationResult, RunOptions, Session};

fn press(session: &Session, key: &str) -> Result<(), tui_test::TuiTestError> {
    session.execute(Operation::Key {
        keys: vec![key.into()],
        action: KeyAction::Press,
    })?;
    Ok(())
}

#[test]
fn navigation_with_wrapped_headers() -> Result<(), Box<dyn std::error::Error>> {
    let session = Session::new(format!("drift-wrap-{}", std::process::id()));
    let defaults = OpenOptions::default();
    let (program, args) = if cfg!(windows) {
        ("cmd.exe", vec!["/D", "/S", "/C", "\"\"%DRIFT_TEST_BIN%\" --wrap --config \"%DRIFT_TEST_CONFIG%\" < \"%DRIFT_TEST_FIXTURE%\"\""])
    } else {
        ("sh", vec!["-c", "exec \"$DRIFT_TEST_BIN\" --wrap --config \"$DRIFT_TEST_CONFIG\" < \"$DRIFT_TEST_FIXTURE\""])
    };
    let root = env!("CARGO_MANIFEST_DIR");
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        session.run(RunOptions {
            backend: defaults.backend,
            program: program.into(),
            args: args.into_iter().map(str::to_string).collect(),
            profile: defaults.profile,
            style: defaults.style,
            cols: 50,
            rows: 40,
            cwd: Some(root.into()),
            env: vec![
                ("DRIFT_TEST_BIN".into(), env!("CARGO_BIN_EXE_drift").into()),
                ("DRIFT_TEST_CONFIG".into(), format!("{root}/themes/ansi.toml")),
                ("DRIFT_TEST_FIXTURE".into(), format!("{root}/tests/fixtures/wrap.diff")),
            ],
            wait_ready: Some(false),
            restart: false,
            timeouts: defaults.timeouts,
            recording: defaults.recording,
        })?;
        session.get_by_text("Binary file").wait_with_timeout(Some(10_000))?;
        session.execute(Operation::Resize { cols: 28, rows: 6 })?;

        for key in ["g", "Home"] {
            press(&session, "G")?;
            session.get_by_text("Bot").wait_with_timeout(Some(10_000))?;
            press(&session, key)?;
            session.get_by_text("commit").wait_with_timeout(Some(10_000))?;
        }

        press(&session, "G")?;
        session.get_by_text("Bot").wait_with_timeout(Some(10_000))?;
        for (up, down) in [("u", "d"), ("Ctrl+u", "Ctrl+d")] {
            press(&session, up)?;
            session.get_by_text("Bot").wait_hidden(Some(10_000))?;
            press(&session, down)?;
            session.get_by_text("Bot").wait_with_timeout(Some(10_000))?;
        }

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
