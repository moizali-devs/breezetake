//! A small client for the engine process.
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::Result;

/// How a cancelled call ends.
pub const CANCELLED: &str = "CANCELLED";
const POLL: Duration = Duration::from_millis(80);
/// A single answer that takes longer than this means the engine hangs. Long work runs as jobs, which answer at once.
const ANSWER_WITHIN: Duration = Duration::from_secs(180);

/// Where the engine is and where it keeps its files.
#[derive(Clone, Debug)]
pub struct EngineConfig {
    pub exe: PathBuf,
    /// Speech models and transcripts.
    pub data: PathBuf,
    /// Whether the engine can download models itself; a prebuilt Nuzky used for tests cannot.
    pub fetches: bool,
    /// Extra environment, for tests with a prebuilt engine.
    pub env: Vec<(String, String)>,
}

impl EngineConfig {
    pub fn models(&self) -> PathBuf {
        self.data.join("models")
    }

    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.exe);
        command.args(args).env("NUZKY_DATA_DIR", &self.data).envs(self.env.iter().cloned());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        command
    }
}

pub struct Engine {
    child: Child,
    input: Option<ChildStdin>,
    answers: Receiver<Value>,
    last: i64,
    cancel: Arc<AtomicBool>,
}

impl Engine {
    /// Opens `project` in its own engine process. `folder` takes the engine's cache and log.
    pub fn start(config: &EngineConfig, project: &Path, folder: &Path, cancel: Arc<AtomicBool>) -> Result<Self> {
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(folder.join("engine.log"))
            .map_err(|e| format!("WORK_FOLDER: {e}"))?;
        let mut command = config.command(&["mcp", "--project"]);
        command.arg(project).arg("--allow-write").arg("--cache").arg(folder.join("cache"));
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(log)
            .spawn()
            .map_err(|e| format!("ENGINE_MISSING: {e}"))?;
        keep_awake(child.id());
        let (send, answers) = channel();
        let output = child.stdout.take().expect("the engine's output is piped");
        std::thread::spawn(move || {
            for line in BufReader::new(output).split(b'\n') {
                let Ok(line) = line else { break };
                let Ok(message) = serde_json::from_slice::<Value>(&line) else { continue };
                if send.send(message).is_err() {
                    break;
                }
            }
        });
        let input = child.stdin.take();
        let mut engine = Self { child, input, answers, last: 0, cancel };
        engine.request(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {},
                "clientInfo": {"name": "talking-cut", "version": env!("CARGO_PKG_VERSION")}}),
        )?;
        engine.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        Ok(engine)
    }

    fn send(&mut self, message: &Value) -> Result<()> {
        let input = self.input.as_mut().ok_or("ENGINE_STOPPED")?;
        let mut line = message.to_string();
        line.push('\n');
        input.write_all(line.as_bytes()).and_then(|()| input.flush()).map_err(|e| format!("ENGINE_STOPPED: {e}"))
    }

    fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        self.last += 1;
        let id = self.last;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        let asked = Instant::now();
        loop {
            self.check_cancel()?;
            match self.answers.recv_timeout(POLL) {
                Ok(mut answer) if answer["id"] == id && answer.get("method").is_none() => {
                    if let Some(error) = answer.get("error") {
                        return Err(format!("{method}: {error}"));
                    }
                    return Ok(answer["result"].take());
                }
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) if asked.elapsed() < ANSWER_WITHIN => {}
                Err(RecvTimeoutError::Timeout) => return Err("ENGINE_STUCK".into()),
                Err(RecvTimeoutError::Disconnected) => return Err("ENGINE_STOPPED".into()),
            }
        }
    }

    fn check_cancel(&self) -> Result<()> {
        if self.cancel.load(Ordering::Relaxed) { Err(CANCELLED.into()) } else { Ok(()) }
    }

    /// The tool's whole answer, pictures included.
    pub fn call_raw(&mut self, tool: &str, arguments: Value) -> Result<Value> {
        let answer = self.request("tools/call", json!({"name": tool, "arguments": arguments}))?;
        if answer["isError"] == true {
            return Err(answer["content"][0]["text"].as_str().unwrap_or("TOOL_FAILED").to_owned());
        }
        Ok(answer)
    }

    pub fn call(&mut self, tool: &str, arguments: Value) -> Result<Value> {
        let mut answer = self.call_raw(tool, arguments)?;
        if !answer["structuredContent"].is_null() {
            return Ok(answer["structuredContent"].take());
        }
        let text = answer["content"][0]["text"].as_str().unwrap_or("{}");
        Ok(serde_json::from_str(text).unwrap_or_else(|_| json!({"text": text})))
    }

    /// Calls a tool that works as a job and waits for its result, reporting how far it is, 0 to 1.
    pub fn job(&mut self, tool: &str, arguments: Value, progress: &mut dyn FnMut(f32)) -> Result<Value> {
        let mut state = self.call(tool, arguments)?;
        let Some(id) = state["job_id"].as_str().map(str::to_owned) else { return Ok(state) };
        loop {
            match state["status"].as_str() {
                Some("running" | "queued") | None => {}
                Some("done" | "completed" | "succeeded" | "finished") => return Ok(state["result"].take()),
                Some(_) => return Err(state["error"].as_str().unwrap_or("TOOL_FAILED").to_owned()),
            }
            if let Some(done) = state["progress"].as_f64() {
                progress(done as f32);
            }
            std::thread::sleep(Duration::from_millis(200));
            self.check_cancel()?;
            state = self.call("job", json!({"job_id": id, "action": "get"}))?;
        }
    }

    /// Lets the engine save and end by itself.
    pub fn close(mut self) {
        self.input = None;
        let asked = Instant::now();
        while asked.elapsed() < Duration::from_secs(20) {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Engine {
    /// A cancelled or failed stage ends here: nothing in its folder is needed any more.
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}

/// A Mac left alone falls asleep in the middle of a long video; `caffeinate` holds it awake while the engine runs.
fn keep_awake(pid: u32) {
    if cfg!(target_os = "macos") {
        let watch = Command::new("/usr/bin/caffeinate").args(["-i", "-w", &pid.to_string()]).spawn();
        if let Ok(mut watch) = watch {
            std::thread::spawn(move || watch.wait());
        }
    }
}
