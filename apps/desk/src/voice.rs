use crate::{accounts::which, common::*, process};
pub fn configured() -> Option<PathBuf> {
    let path = PathBuf::from(env::var_os("ARIMA_WHISPER_MODEL")?);
    which("whisper-cli")?;
    which("arecord")?;
    (path.is_absolute() && path.is_file()).then_some(path)
}
#[derive(Default)]
pub struct Audio {
    speech: Stop,
    mic: Stop,
}
fn capture(model: &Path, stop: &Stop, send: &Emit) -> Result<String> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("clip.wav");
    let code = process::pump(
        Command::new("arecord")
            .args([
                "-q", "-d", "6", "-f", "S16_LE", "-r", "16000", "-c", "1", "-t", "wav",
            ])
            .arg(&path),
        &[],
        stop,
        8,
        |_, _| Ok(()),
    )?;
    ensure!(
        code == 0 && !stop.load(Ordering::Acquire),
        "Check your microphone."
    );
    send(json!({"type":"voice","state":"processing"}));
    let mut text = vec![];
    let code = process::pump(
        Command::new("whisper-cli")
            .arg("-m")
            .arg(model)
            .args(["-l", "auto", "-nt", "-f"])
            .arg(&path),
        &[],
        stop,
        35,
        |chunk, err| {
            if !err && text.len() < 6000 {
                text.extend_from_slice(chunk)
            }
            Ok(())
        },
    )?;
    ensure!(code == 0, "Check your local model.");
    Ok(limit(utf8(&text).trim(), 6000))
}
impl Audio {
    pub fn stop(&self) {
        for flag in [&self.mic, &self.speech] {
            flag.store(true, Ordering::Release)
        }
    }
    pub fn dictate(&mut self, start: bool, send: Emit) -> Result<()> {
        if !start {
            self.mic.store(true, Ordering::Release);
            send(json!({"type":"voice","state":"off"}));
            return Ok(());
        }
        ensure!(
            Arc::strong_count(&self.mic) == 1 || self.mic.load(Ordering::Relaxed),
            "Dictation already active."
        );
        let path = configured().context("Local voice input unavailable.")?;
        self.stop();
        send(json!({"type":"speech","active":false}));
        self.mic = Stop::default();
        let stop = self.mic.clone();
        send(json!({"type":"voice","state":"listening"}));
        thread::spawn(move || {
            let result = capture(&path, &stop, &send);
            if !stop.swap(true, Ordering::AcqRel) {
                send(match result {
                    Ok(t) => json!({"type":"voice","state":"off","text":t}),
                    Err(_) => {
                        json!({"type":"voice","state":"off","error":"Could not transcribe locally. Check the microphone and model."})
                    }
                })
            }
        });
        Ok(())
    }
    pub fn speak(&mut self, text: &str, lang: &str, send: Emit) -> Result<()> {
        self.speech.store(true, Ordering::Release);
        if text.is_empty() {
            send(json!({"type":"speech","active":false}));
            return Ok(());
        }
        ensure!(
            matches!(lang, "en" | "ta") && text.chars().count() <= 700,
            "Invalid briefing."
        );
        let mut cmd = Command::new("espeak-ng");
        cmd.args(["-v", lang, "--stdin"]);
        self.speech = Stop::default();
        let stop = self.speech.clone();
        let text = text.to_string();
        send(json!({"type":"speech","active":true}));
        thread::spawn(move || {
            let result = process::pump(&mut cmd, text.as_bytes(), &stop, 45, |_, _| Ok(()));
            if !stop.load(Ordering::Acquire) {
                send(json!({"type":"speech","active":false}));
                if !matches!(result, Ok(0)) {
                    send(
                        json!({"type":"error","message":"Local speech unavailable. Check eSpeak NG and your audio device."}),
                    );
                }
            }
        });
        Ok(())
    }
}
impl Drop for Audio {
    fn drop(&mut self) {
        self.stop()
    }
}
#[test]
fn audio_bounds() {
    let mut audio = Audio::default();
    let emit: Emit = Arc::new(|_| {});
    assert!(audio.speak("word", "--help", emit.clone()).is_err());
    assert!(audio.speak(&"a".repeat(701), "ta", emit.clone()).is_err());
    audio.dictate(false, emit).unwrap();
    assert!(audio.mic.load(Ordering::Relaxed));
}
