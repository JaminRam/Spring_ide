//! Drain stdout and stderr independently. A bounded channel applies backpressure
//! to chatty tools without blocking the window or keeping unbounded scrollback.
use crate::Result;
use std::{
    io::Read,
    process::{Child, Command, Stdio},
    sync::mpsc::{sync_channel, Receiver},
    thread,
};

pub struct Job {
    child: Child,
    output: Receiver<Vec<u8>>,
    stopped: bool,
    exited: Option<std::time::Instant>,
}

impl Job {
    pub fn start(mut cmd: Command) -> Result<Self> {
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        let mut child = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Cannot start {:?}: {e}", cmd.get_program()))?;
        let (tx, output) = sync_channel(64);
        let pipes: [Box<dyn Read + Send>; 2] = [
            Box::new(child.stdout.take().unwrap()),
            Box::new(child.stderr.take().unwrap()),
        ];
        for mut pipe in pipes {
            let sender = tx.clone();
            thread::spawn(move || {
                let mut buf = [0; 4096];
                while let Ok(n) = pipe.read(&mut buf) {
                    if n == 0 || sender.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            });
        }
        Ok(Self {
            child,
            output,
            stopped: false,
            exited: None,
        })
    }

    pub fn stop(&mut self) {
        if self.child.try_wait().ok().flatten().is_some() {
            return;
        }
        self.stopped = true;
        #[cfg(unix)]
        {
            // The child leads its own process group, separate from the editor.
            let _ = Command::new("/bin/kill")
                .args(["-KILL", "--", &format!("-{}", self.child.id())])
                .status();
        }
        let _ = self.child.kill();
    }

    pub fn poll(&mut self, log: &mut String) -> bool {
        let mut eof = false;
        for _ in 0..128 {
            match self.output.try_recv() {
                Ok(chunk) => log.push_str(&String::from_utf8_lossy(&chunk)),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(_) => {
                    eof = true;
                    break;
                }
            }
        }
        if log.len() > 128 * 1024 {
            let mut start = log.len() - 96 * 1024;
            while !log.is_char_boundary(start) {
                start += 1
            }
            log.replace_range(..start, "[Earlier output truncated]\n");
        }
        match self.child.try_wait() {
            Ok(None) => false,
            Ok(Some(status)) => {
                // Detached descendants can retain a pipe after the command exits.
                if !eof
                    && self
                        .exited
                        .get_or_insert_with(std::time::Instant::now)
                        .elapsed()
                        .as_secs()
                        < 2
                {
                    return false;
                }
                log.push_str(&if self.stopped {
                    "\nStopped".into()
                } else {
                    format!("\n{status}")
                });
                true
            }
            Err(e) => {
                log.push_str(&e.to_string());
                true
            }
        }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        self.stop();
        let _ = self.child.wait();
    }
}
