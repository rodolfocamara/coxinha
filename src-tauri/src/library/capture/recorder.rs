//! One private control socket per library. Only the inherited channel can start audio.
use super::{millis, Meters};
use anyhow::{ensure, Context, Result};
use coxinha_core::capture::{writer_lock, PulseCapture, Track};
use coxinha_core::store::Store;
use serde_json::{json, Value};
use std::{
    fs::File,
    io::{BufRead, BufReader, Read, Write},
    os::{
        fd::{AsFd, AsRawFd, OwnedFd},
        unix::{
            fs::FileTypeExt,
            net::{UnixListener, UnixStream},
            process::CommandExt,
        },
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const GRACE: Duration = Duration::from_secs(90);
const SHORT: Duration = Duration::from_secs(2);
pub(super) const STATUS: u8 = b'?';
pub(super) const PAUSE: u8 = b'p';
pub(super) const RESUME: u8 = b'r';
pub(super) const KEEP: u8 = b'k';
pub(in crate::library) const LIVE_PAUSE: u8 = b'l';
pub(in crate::library) const LIVE_RESUME: u8 = b'u';
pub(super) const STOP: u8 = b's';
pub(super) const INTERRUPT: u8 = b'i';

// Linux limits Unix socket names to 107 bytes even in deeply nested profiles.
fn socket(dir: &File) -> PathBuf {
    format!("/proc/self/fd/{}/recorder-v1.sock", dir.as_raw_fd()).into()
}
fn read<T: serde::de::DeserializeOwned>(stream: &UnixStream, timeout: Duration) -> Result<T> {
    stream.set_read_timeout(Some(timeout))?;
    let mut line = String::new();
    BufReader::new(stream.take(65536)).read_line(&mut line)?;
    Ok(serde_json::from_str(&line)?)
}
fn write(stream: &mut UnixStream, msg: &impl serde::Serialize) -> Result<()> {
    stream.set_write_timeout(Some(Duration::from_millis(100)))?;
    let mut line = serde_json::to_vec(msg)?;
    line.push(b'\n');
    stream.write_all(&line)?;
    Ok(())
}
pub(super) fn request(root: &Path, cmd: u8) -> Result<Value> {
    let dir = File::open(root.join("private"))?;
    let mut stream = UnixStream::connect(socket(&dir)).context("recorder unavailable")?;
    stream.write_all(&[cmd])?;
    let timeout = if matches!(cmd, STOP | INTERRUPT) {
        Duration::from_secs(120)
    } else {
        SHORT
    };
    read(&stream, timeout)
}

pub(super) fn launch(store: &Store, id: &str, mic: &str, output: &str) -> Result<Value> {
    let exe = std::env::current_exe()?;
    let mut command = if std::env::var_os("INVOCATION_ID").is_some() {
        // A service restart kills everything in its own cgroup, even orphaned children.
        let mut scope = Command::new("systemd-run");
        scope
            .args(["--user", "--scope", "--quiet", "--collect", "--"])
            .arg(exe);
        scope
    } else {
        Command::new(exe)
    };
    let (mut parent, child) = UnixStream::pair()?;
    let mut process = command
        .arg("--record-v1")
        .arg(&store.root)
        .process_group(0)
        .stdin(Stdio::from(OwnedFd::from(child)))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    drop(command); // Close the launcher copy of the child socket, including on startup failure.
    std::thread::spawn(move || {
        let _ = process.wait();
    });
    ensure!(
        read::<String>(&parent, Duration::from_secs(10))? == "ready",
        "incompatible recorder"
    );
    store.reserve_recording(id)?;
    write(&mut parent, &(id, mic, output))?;
    read(&parent, Duration::from_secs(15))
}

pub(crate) fn run(root: &Path) -> Result<()> {
    let mut parent = UnixStream::from(std::io::stdin().as_fd().try_clone_to_owned()?);
    let _guard = writer_lock(root)?.context("another recorder owns this library")?;
    let dir = File::open(root.join("private"))?;
    let path = socket(&dir);
    if let Ok(metadata) = path.symlink_metadata() {
        ensure!(metadata.file_type().is_socket(), "invalid recorder socket");
        std::fs::remove_file(&path)?;
    }
    let listener = UnixListener::bind(&path)?;
    listener.set_nonblocking(true)?;
    write(&mut parent, &"ready")?;
    let (id, mic, output): (String, String, String) = read(&parent, Duration::from_secs(10))?;
    let capture = PulseCapture::start_reserved(root, &id, &mic, &output)?;
    let session = Session {
        id,
        capture,
        paused: false,
        keep: false,
        live_paused: false,
        meters: Meters::default(),
        checkpoint: Instant::now(),
    };
    // Losing the launching desktop after authorization must not drop the streams.
    let _ = write(&mut parent, &session.status());
    drop(parent);
    let result = session.serve(&listener);
    let _ = std::fs::remove_file(path);
    result
}

struct Session {
    id: String,
    capture: PulseCapture,
    paused: bool,
    keep: bool,
    live_paused: bool,
    meters: Meters,
    checkpoint: Instant,
}
impl Session {
    fn status(&self) -> Value {
        let now = Instant::now();
        let mut mic = self.meters.json(0, now);
        mic["speechAgoMs"] = json!(self.meters.speech.map(|t| millis(now, t)));
        let mut output = self.meters.json(1, now);
        output["soundAgoMs"] = json!(self.meters.output_sound.map(|t| millis(now, t)));
        json!({
            "meetingId": self.id,
            "paused": self.paused,
            "keepRecording": self.keep,
            "livePaused": self.live_paused,
            "elapsedMs": self.capture.elapsed_ns() / 1_000_000,
            "mic": mic,
            "output": output,
        })
    }
    fn pump(&mut self) -> Result<()> {
        if self.checkpoint.elapsed().as_secs() >= 1 {
            self.capture.recording.request_checkpoint()?;
            self.checkpoint = Instant::now();
        }
        if let Some((track, peak)) = self.capture.pump()? {
            self.meters.record(
                usize::from(matches!(track, Track::Output)),
                peak,
                Instant::now(),
            );
        }
        Ok(())
    }
    fn serve(mut self, listener: &UnixListener) -> Result<()> {
        let mut last = Instant::now();
        while last.elapsed() < GRACE && self.pump().is_ok() {
            let (mut stream, _) = match listener.accept() {
                Ok(pair) => pair,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                Err(_) => break,
            };
            stream.set_read_timeout(Some(Duration::from_millis(20)))?;
            let mut command = [0u8];
            if stream.read_exact(&mut command).is_err() {
                continue;
            }
            match command[0] {
                STOP | INTERRUPT => {
                    let manifest = self.capture.finish_raw(command[0] == INTERRUPT)?;
                    return write(&mut stream, &manifest);
                }
                PAUSE | RESUME => {
                    let paused = command[0] == PAUSE;
                    if paused != self.paused {
                        if self.capture.pause(paused).is_err() {
                            break;
                        }
                        self.paused = paused;
                    }
                }
                KEEP => self.keep = true,
                LIVE_PAUSE | LIVE_RESUME => self.live_paused = command[0] == LIVE_PAUSE,
                STATUS => {}
                _ => continue,
            }
            if write(&mut stream, &self.status()).is_ok() {
                last = Instant::now();
            }
        }
        self.capture.finish_raw(true)?;
        Ok(())
    }
}
