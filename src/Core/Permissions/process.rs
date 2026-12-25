// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

//! One supervised pipe exchange. Only trusted, enrolled code runs as this user.
use super::*;
use std::{
    io::{Read, Write},
    process::{Child, Command, Stdio},
    thread,
    time::Instant,
};

pub fn executable(args: &[String]) -> Result<&Path> {
    let p = Path::new(args.first().context("empty adapter command")?);
    ensure!(
        p.is_absolute() && p.is_file(),
        "choose an absolute executable"
    );
    for parent in p.ancestors() {
        ensure!(!fsutil::is_link(parent)?, "linked executable path");
    }
    #[cfg(windows)]
    ensure!(
        p.extension().is_some_and(|v| v.eq_ignore_ascii_case("exe")),
        "expected a native executable"
    );
    Ok(p)
}

#[cfg(windows)]
pub(crate) mod platform {
    use super::*;
    use std::os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    };
    use windows_sys::Win32::{
        Foundation::INVALID_HANDLE_VALUE,
        System::{Diagnostics::ToolHelp::*, JobObjects::*, Threading::*},
    };

    pub fn launch(cmd: &mut Command) -> Result<(Child, OwnedHandle)> {
        // The child cannot run before it is inside the job. The parent owns the
        // only job handle. Windows closes it even if this process crashes.
        unsafe {
            let raw = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            ensure!(!raw.is_null(), "cannot create process job");
            let group = OwnedHandle::from_raw_handle(raw);
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            ensure!(
                SetInformationJobObject(
                    raw,
                    JobObjectExtendedLimitInformation,
                    (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                    std::mem::size_of_val(&limits) as u32
                ) != 0,
                "cannot configure process job"
            );
            let mut child = cmd
                .creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW)
                .spawn()?;
            if AssignProcessToJobObject(raw, child.as_raw_handle()) == 0 {
                let e = std::io::Error::last_os_error();
                let _ = child.kill();
                let _ = child.wait();
                return Err(e.into());
            }
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
            ensure!(
                snapshot != INVALID_HANDLE_VALUE,
                "thread snapshot unavailable"
            );
            let snapshot = OwnedHandle::from_raw_handle(snapshot);
            let mut entry: THREADENTRY32 = std::mem::zeroed();
            entry.dwSize = std::mem::size_of_val(&entry) as u32;
            let mut ok = Thread32First(snapshot.as_raw_handle(), &mut entry);
            while ok != 0 {
                if entry.th32OwnerProcessID == child.id() {
                    let handle = OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID);
                    ensure!(!handle.is_null(), "cannot start adapter thread");
                    let handle = OwnedHandle::from_raw_handle(handle);
                    ensure!(
                        ResumeThread(handle.as_raw_handle()) == 1,
                        "adapter start failed"
                    );
                    return Ok((child, group));
                }
                ok = Thread32Next(snapshot.as_raw_handle(), &mut entry);
            }
            anyhow::bail!("missing suspended adapter thread")
        }
    }
}
#[cfg(unix)]
pub(crate) mod platform {
    use super::*;
    use std::os::unix::process::CommandExt;
    pub struct Group(i32);
    impl Drop for Group {
        fn drop(&mut self) {
            // Only the private process group created by launch.
            unsafe {
                libc::kill(-self.0, libc::SIGKILL);
            }
        }
    }
    pub fn launch(cmd: &mut Command) -> Result<(Child, Group)> {
        let child = cmd.process_group(0).spawn()?;
        let id = i32::try_from(child.id())?;
        Ok((child, Group(id)))
    }
}

pub fn minimal_env(cmd: &mut Command) {
    cmd.env_clear();
    for key in ["SystemRoot", "WINDIR", "TEMP", "TMP", "TMPDIR", "PATH"] {
        if let Some(v) = env::var_os(key) {
            cmd.env(key, v);
        }
    }
}
pub fn exchange(
    dir: &Path,
    args: &[String],
    extra: &[&str],
    input: Vec<u8>,
    until: Instant,
    limit: u64,
    mut check: impl FnMut() -> Result<()>,
) -> Result<Vec<u8>> {
    ensure!(input.len() <= 1024 * 1024, "adapter input too large");
    let mut cmd = Command::new(executable(args)?);
    cmd.args(&args[1..])
        .args(extra)
        .env_clear()
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for key in ["SystemRoot", "WINDIR", "TEMP", "TMP", "TMPDIR"] {
        if let Some(v) = env::var_os(key) {
            cmd.env(key, v);
        }
    }
    check()?;
    ensure!(Instant::now() < until, "adapter timed out");
    let (mut child, group) = platform::launch(&mut cmd)?;
    let mut stdin = child.stdin.take().context("adapter stdin")?;
    let mut stdout = child
        .stdout
        .take()
        .context("adapter stdout")?
        .take(limit + 1);
    let writer = thread::spawn(move || stdin.write_all(&input));
    let reader = thread::spawn(move || {
        let mut data = Vec::new();
        stdout.read_to_end(&mut data).map(|_| data)
    });
    let result = (|| {
        let mut response = None;
        let mut reader = Some(reader);
        loop {
            check()?;
            ensure!(Instant::now() < until, "adapter timed out");
            if reader.as_ref().is_some_and(|r| r.is_finished()) {
                let data = reader
                    .take()
                    .unwrap()
                    .join()
                    .map_err(|_| anyhow::anyhow!("adapter reader failed"))??;
                ensure!(data.len() as u64 <= limit, "oversized adapter response");
                response = Some(data);
            }
            if let Some(status) = child.try_wait()? {
                ensure!(status.success(), "adapter failed: {status}");
                if writer.is_finished()
                    && let Some(bytes) = response.take()
                {
                    writer
                        .join()
                        .map_err(|_| anyhow::anyhow!("adapter writer failed"))??;
                    return Ok(bytes);
                }
            }
            thread::sleep(Duration::from_millis(15));
        }
    })();
    drop(group);
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}
