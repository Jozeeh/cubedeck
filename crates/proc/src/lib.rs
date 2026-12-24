//! Ejecución de procesos Java: construcción del comando, lector de consola
//! en hilo con `mpsc` y cierre limpio al terminar el proceso.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::thread;
use std::time::Duration;

pub use mc::Level;

/// Datos necesarios para lanzar un servidor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launch {
    pub java: String,
    pub dir: PathBuf,
    pub args: Vec<String>,
}

/// Construye el comando con su directorio de trabajo y argumentos.
pub fn build_command(launch: &Launch) -> Command {
    let mut cmd = Command::new(&launch.java);
    cmd.args(&launch.args);
    if !launch.dir.as_os_str().is_empty() {
        cmd.current_dir(&launch.dir);
    }
    cmd
}

/// Divide un bloque de salida en líneas no vacías.
pub fn split_lines(chunk: &str) -> Vec<String> {
    chunk
        .lines()
        .map(|line| line.trim_end_matches('\r'))
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.to_string())
        .collect()
}

/// Línea de consola ya clasificada.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub level: Level,
    pub ready: bool,
    pub crash: bool,
    pub stderr: bool,
}

impl Line {
    pub fn from_text(text: impl Into<String>, stderr: bool) -> Line {
        let text = text.into();
        let level = mc::level_of(&text);
        let ready = mc::is_ready_line(&text);
        let crash = mc::is_crash_line(&text);
        Line {
            text,
            level,
            ready,
            crash,
            stderr,
        }
    }
}

/// Proceso en ejecución con lector de consola en segundo plano.
pub struct Process {
    stdin: Option<ChildStdin>,
    rx: Receiver<Line>,
    exit_rx: Receiver<io::Result<ExitStatus>>,
    pid: u32,
    waited: Option<ExitStatus>,
}

/// Lanza el proceso y conecta sus salidas a un canal de líneas.
///
/// El canal de líneas se cierra cuando stdout y stderr terminan. El estado de
/// salida se guarda en un segundo canal para poder esperarlo sin bloquear la UI.
pub fn spawn(launch: &Launch) -> io::Result<Process> {
    let mut cmd = build_command(launch);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn()?;
    let pid = child.id();
    let stdin = child.stdin.take();
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let (tx, rx) = mpsc::channel();
    if let Some(out) = stdout {
        spawn_reader(out, tx.clone(), false);
    }
    if let Some(err) = stderr {
        spawn_reader(err, tx.clone(), true);
    }
    drop(tx);

    let (exit_tx, exit_rx) = mpsc::channel();
    thread::spawn(move || {
        let status = child.wait();
        let _ = exit_tx.send(status);
    });

    Ok(Process {
        stdin,
        rx,
        exit_rx,
        pid,
        waited: None,
    })
}

fn spawn_reader<R: Read + Send + 'static>(reader: R, tx: mpsc::Sender<Line>, stderr: bool) {
    thread::spawn(move || {
        let buffered = BufReader::new(reader);
        for raw in buffered.lines() {
            let text = match raw {
                Ok(text) => text.trim_end_matches('\r').to_string(),
                Err(_) => break,
            };
            if text.trim().is_empty() {
                continue;
            }
            if tx.send(Line::from_text(text, stderr)).is_err() {
                break;
            }
        }
    });
}

impl Process {
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Recibe la siguiente línea; bloquea hasta que llegue o se cierre el canal.
    pub fn recv(&self) -> Result<Line, mpsc::RecvError> {
        self.rx.recv()
    }

    pub fn recv_timeout(&self, timeout: Duration) -> Result<Line, RecvTimeoutError> {
        self.rx.recv_timeout(timeout)
    }

    pub fn try_recv(&self) -> Result<Line, TryRecvError> {
        self.rx.try_recv()
    }

    /// Envía un comando por la entrada estándar del servidor.
    pub fn send(&mut self, command: &str) -> io::Result<()> {
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| io::Error::new(io::ErrorKind::BrokenPipe, "stdin no disponible"))?;
        stdin.write_all(command.as_bytes())?;
        stdin.write_all(b"\n")?;
        stdin.flush()
    }

    pub fn close_stdin(&mut self) {
        self.stdin = None;
    }

    /// Estado de salida si el proceso ya terminó, sin bloquear.
    pub fn try_exit(&mut self) -> Option<ExitStatus> {
        if self.waited.is_some() {
            return self.waited;
        }
        match self.exit_rx.try_recv() {
            Ok(Ok(status)) => {
                self.waited = Some(status);
                self.waited
            }
            Ok(Err(_)) => None,
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => None,
        }
    }

    /// Espera a que el proceso termine y devuelve su estado.
    pub fn wait(&mut self) -> io::Result<ExitStatus> {
        if let Some(status) = self.waited {
            return Ok(status);
        }
        match self.exit_rx.recv() {
            Ok(Ok(status)) => {
                self.waited = Some(status);
                Ok(status)
            }
            Ok(Err(e)) => Err(e),
            Err(_) => Err(io::Error::other("el proceso no reportó estado de salida")),
        }
    }

    /// Espera a que el proceso termine con límite de tiempo.
    pub fn wait_timeout(&mut self, timeout: Duration) -> Option<ExitStatus> {
        if let Some(status) = self.waited {
            return Some(status);
        }
        match self.exit_rx.recv_timeout(timeout) {
            Ok(Ok(status)) => {
                self.waited = Some(status);
                Some(status)
            }
            _ => None,
        }
    }

    /// Drena las líneas pendientes sin bloquear.
    pub fn drain(&self) -> Vec<Line> {
        let mut out = Vec::new();
        while let Ok(line) = self.rx.try_recv() {
            out.push(line);
        }
        out
    }
}

/// Mata un proceso por PID junto con su árbol de hijos.
pub fn kill_pid(pid: u32) -> io::Result<()> {
    #[cfg(windows)]
    {
        let status = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other(format!("taskkill terminó con {status}")))
        }
    }
    #[cfg(not(windows))]
    {
        let status = Command::new("kill")
            .args(["-9", &pid.to_string()])
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other(format!("kill terminó con {status}")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn split_lines_drops_empty_lines_and_carriage_returns() {
        assert_eq!(
            split_lines("uno\r\n\r\ndos\n   \ntres\r\n"),
            vec!["uno".to_string(), "dos".to_string(), "tres".to_string()]
        );
        assert!(split_lines("").is_empty());
        assert!(split_lines("\n\r\n").is_empty());
    }

    #[test]
    fn build_command_carries_cwd_and_args() {
        let dir = tempfile::tempdir().unwrap();
        let launch = Launch {
            java: "java".into(),
            dir: dir.path().to_path_buf(),
            args: vec![
                "-Xms512M".into(),
                "-Xmx512M".into(),
                "-jar".into(),
                "server.jar".into(),
                "nogui".into(),
            ],
        };
        let cmd = build_command(&launch);
        assert_eq!(cmd.get_current_dir(), Some(dir.path()));
        let args: Vec<String> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().to_string())
            .collect();
        assert_eq!(
            args,
            vec!["-Xms512M", "-Xmx512M", "-jar", "server.jar", "nogui"]
        );
        assert_eq!(cmd.get_program().to_string_lossy(), "java");
    }

    #[test]
    fn line_classification_uses_mc_rules() {
        let ready = Line::from_text(
            "[12:04:06 INFO]: Done (3.482s)! For help, type \"help\"",
            false,
        );
        assert!(ready.ready);
        assert!(!ready.crash);
        assert_eq!(ready.level, Level::Info);

        let crash = Line::from_text("[12:05:00 ERROR]: java.lang.OutOfMemoryError: Java heap space", true);
        assert!(crash.crash);
        assert!(crash.stderr);
        assert_eq!(crash.level, Level::Error);

        let warn = Line::from_text("[12:04:14 WARN] config.yml — línea 42: <arrows> sin indentación", false);
        assert_eq!(warn.level, Level::Warn);
        assert!(!warn.ready);
    }

    #[cfg(windows)]
    #[test]
    fn echo_process_produces_lines_and_finishes_without_hanging() {
        let dir = tempfile::tempdir().unwrap();
        let launch = Launch {
            java: "cmd".into(),
            dir: dir.path().to_path_buf(),
            args: vec!["/c".into(), "echo hola & echo mundo".into()],
        };
        let mut process = spawn(&launch).unwrap();
        let mut lines = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match process.recv_timeout(Duration::from_millis(100)) {
                Ok(line) => lines.push(line.text),
                Err(RecvTimeoutError::Timeout) => {
                    if Instant::now() > deadline {
                        panic!("el proceso de prueba no cerró su salida a tiempo");
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        let status = process.wait_timeout(Duration::from_secs(10)).expect("estado de salida");
        assert!(status.success());
        assert_eq!(lines, vec!["hola ".to_string(), "mundo".to_string()]);
    }

    #[cfg(windows)]
    #[test]
    fn stderr_is_captured_with_stderr_flag() {
        let dir = tempfile::tempdir().unwrap();
        let launch = Launch {
            java: "cmd".into(),
            dir: dir.path().to_path_buf(),
            args: vec!["/c".into(), "echo fallo 1>&2".into()],
        };
        let mut process = spawn(&launch).unwrap();
        let mut lines = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match process.recv_timeout(Duration::from_millis(100)) {
                Ok(line) => lines.push(line),
                Err(RecvTimeoutError::Timeout) => {
                    if Instant::now() > deadline {
                        panic!("timeout esperando líneas");
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        let _ = process.wait();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].stderr);
        assert_eq!(lines[0].text, "fallo ");
    }

    #[cfg(not(windows))]
    #[test]
    fn echo_process_produces_lines_and_finishes() {
        let dir = tempfile::tempdir().unwrap();
        let launch = Launch {
            java: "sh".into(),
            dir: dir.path().to_path_buf(),
            args: vec!["-c".into(), "echo hola; echo mundo 1>&2".into()],
        };
        let mut process = spawn(&launch).unwrap();
        let mut lines = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match process.recv_timeout(Duration::from_millis(100)) {
                Ok(line) => lines.push(line),
                Err(RecvTimeoutError::Timeout) => {
                    if Instant::now() > deadline {
                        panic!("timeout esperando líneas");
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        let status = process.wait_timeout(Duration::from_secs(10)).unwrap();
        assert!(status.success());
        assert!(lines.iter().any(|l| l.text == "hola"));
        assert!(lines.iter().any(|l| l.text == "mundo" && l.stderr));
    }
}
