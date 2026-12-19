use crate::common::*;
use std::{os::unix::process::CommandExt, sync::mpsc};
pub fn spawn(cmd: &mut Command) -> Result<std::process::Child> {
    let parent = std::process::id();
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    // Only async-signal-safe syscalls between fork and exec. Check the race with parent death.
    unsafe {
        cmd.pre_exec(move || {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0
                || libc::getppid() != parent as i32
            {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    Ok(cmd.spawn()?)
}
pub fn kill(child: &mut std::process::Child) {
    unsafe {
        libc::kill(-(child.id() as i32), libc::SIGKILL);
    }
    let _ = child.wait();
}
pub fn pump(
    cmd: &mut Command,
    input: &[u8],
    stop: &AtomicBool,
    seconds: u64,
    mut receive: impl FnMut(&[u8], bool) -> Result<()>,
) -> Result<i32> {
    ensure!(!stop.load(Ordering::Relaxed), "Stopped.");
    let mut child = spawn(cmd)?;
    let mut writer = child.stdin.take().unwrap();
    let bytes = input.to_owned();
    thread::spawn(move || {
        let _ = writer.write_all(&bytes);
    });
    let (tx, rx) = mpsc::sync_channel(8);
    fn reader(
        mut pipe: impl Read + Send + 'static,
        tx: std::sync::mpsc::SyncSender<(Vec<u8>, bool)>,
        err: bool,
    ) {
        thread::spawn(move || {
            let mut buf = [0; 32768];
            while let Ok(n) = pipe.read(&mut buf) {
                if n == 0 || tx.send((buf[..n].to_vec(), err)).is_err() {
                    break;
                }
            }
        });
    }
    reader(child.stdout.take().unwrap(), tx.clone(), false);
    reader(child.stderr.take().unwrap(), tx, true);
    let start = Instant::now();
    let mut code = None;
    let result = (|| loop {
        ensure!(!stop.load(Ordering::Relaxed), "Stopped.");
        ensure!(
            start.elapsed() < Duration::from_secs(seconds),
            "Time limit reached."
        );
        if code.is_none() {
            if let Some(exit) = child.try_wait()? {
                code = Some(exit.code().unwrap_or(-1));
                kill(&mut child);
            }
        }
        match rx.recv_timeout(Duration::from_millis(25)) {
            Ok((buf, e)) => receive(&buf, e)?,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                if let Some(c) = code {
                    return Ok(c);
                } else {
                    thread::sleep(Duration::from_millis(2))
                }
            }
            _ => receive(&[], false)?,
        }
    })();
    if code.is_none() {
        kill(&mut child);
    }
    result
}
pub fn capture(
    cmd: &mut Command,
    input: &[u8],
    seconds: u64,
    max: usize,
) -> Result<(i32, Vec<u8>, Vec<u8>)> {
    let (mut out, mut err) = (vec![], vec![]);
    let code = pump(cmd, input, &AtomicBool::new(false), seconds, |bytes, e| {
        let target = if e { &mut err } else { &mut out };
        ensure!(target.len() + bytes.len() <= max, "Output limit reached.");
        target.extend(bytes);
        Ok(())
    })?;
    Ok((code, out, err))
}
