mod tui;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::thread;

use evdev::{Device, EventType, KeyCode};
use rodio::buffer::SamplesBuffer;
use rodio::mixer::Mixer;
use rodio::{Decoder, DeviceSinkBuilder, Source};
use serde::Deserialize;

const SOCKET_PATH: &str = "/tmp/mechkeys.sock";

#[derive(Clone)]
pub struct SoundSample {
    pub channels: rodio::ChannelCount,
    pub sample_rate: rodio::SampleRate,
    pub samples: Arc<Vec<f32>>,
}

#[derive(Deserialize)]
struct PackConfig {
    #[serde(default)]
    defaults: Vec<String>,
    #[serde(default)]
    mappings: HashMap<String, String>,
}

pub struct SoundPack {
    pub name: String,
    pub mappings: HashMap<u16, Arc<SoundSample>>,
    pub defaults: Vec<Arc<SoundSample>>,
}

impl SoundPack {
    pub fn load(pack_path: &Path) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let config_path = pack_path.join("config.json");
        let config_file = File::open(&config_path)?;
        let config: PackConfig = serde_json::from_reader(BufReader::new(config_file))?;

        let mut file_cache: HashMap<String, Arc<SoundSample>> = HashMap::new();
        let name = pack_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();

        let mut load_file = |filename: &str| -> Option<Arc<SoundSample>> {
            if let Some(sample) = file_cache.get(filename) {
                return Some(sample.clone());
            }

            let file_path = pack_path.join(filename);
            let file = File::open(&file_path).ok()?;
            let mut reader = BufReader::new(file);
            let mut bytes = Vec::new();
            reader.read_to_end(&mut bytes).ok()?;

            let cursor = std::io::Cursor::new(bytes);
            let decoder = Decoder::try_from(cursor).ok()?;
            let channels = decoder.channels();
            let sample_rate = decoder.sample_rate();
            let samples: Vec<f32> = decoder.collect();

            let sample = Arc::new(SoundSample {
                channels,
                sample_rate,
                samples: Arc::new(samples),
            });

            file_cache.insert(filename.to_string(), sample.clone());
            Some(sample)
        };

        let mut mappings = HashMap::new();
        for (code_str, filename) in config.mappings {
            if let Ok(code) = code_str.parse::<u16>() {
                if let Some(sample) = load_file(&filename) {
                    mappings.insert(code, sample);
                }
            }
        }

        let mut defaults = Vec::new();
        for filename in config.defaults {
            if let Some(sample) = load_file(&filename) {
                defaults.push(sample);
            }
        }

        if defaults.is_empty() && !mappings.is_empty() {
            if let Some(first) = mappings.values().next() {
                defaults.push(first.clone());
            }
        }

        Ok(Self {
            name,
            mappings,
            defaults,
        })
    }

    pub fn get_sample(&self, code: u16) -> Option<Arc<SoundSample>> {
        if let Some(sample) = self.mappings.get(&code) {
            return Some(sample.clone());
        }
        if !self.defaults.is_empty() {
            let idx = (code as usize) % self.defaults.len();
            return Some(self.defaults[idx].clone());
        }
        None
    }
}

pub struct AppState {
    pub soundpacks_dir: PathBuf,
    pub current_pack: Option<Arc<SoundPack>>,
    pub is_muted: AtomicBool,
}

/// The mixer of the currently open output stream. The audio engine swaps it
/// out whenever it has to reopen the stream (e.g. the default output moved to
/// Bluetooth earbuds), so readers always take the latest one per key press.
type SharedMixer = Arc<RwLock<Option<Mixer>>>;

fn play_click(sample: &SoundSample, mixer: &SharedMixer) {
    let guard = mixer.read().unwrap();
    let Some(mixer) = guard.as_ref() else {
        return; // no output stream right now; drop the click
    };
    let buffer = SamplesBuffer::new(
        sample.channels,
        sample.sample_rate,
        (*sample.samples).clone(),
    );
    mixer.add(buffer);
}

/// Owns the output stream for the life of the daemon.
///
/// cpal reports a broken stream through the error callback, and keeps calling
/// it for as long as the dead stream exists (an ALSA PCM whose device vanished
/// fails every poll). Previously that meant thousands of log lines a second,
/// forever. Now the first error flags the stream as dead, this thread drops it
/// and opens a fresh one on the current default device, with backoff while no
/// device can be opened.
fn start_audio_engine(mixer: SharedMixer) {
    thread::spawn(move || {
        let mut backoff = std::time::Duration::from_millis(500);
        const MAX_BACKOFF: std::time::Duration = std::time::Duration::from_secs(30);
        let mut first_open = true;

        loop {
            let failed = Arc::new(AtomicBool::new(false));
            let cb_failed = failed.clone();
            let error_callback = move |err: rodio::cpal::StreamError| {
                // An underrun is a one-off glitch; ALSA recovers by itself and
                // reopening would only cut off clicks that are playing.
                if matches!(err, rodio::cpal::StreamError::BufferUnderrun) {
                    return;
                }
                // Log once per stream; later calls are the same error repeating.
                if !cb_failed.swap(true, Ordering::Relaxed) {
                    eprintln!("🔇 Audio stream error ({err}); reopening output...");
                }
            };

            let sink = DeviceSinkBuilder::from_default_device()
                .and_then(|b| b.with_error_callback(error_callback).open_stream());

            let mut sink = match sink {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("⚠️ Failed to open audio output: {e}; retrying in {backoff:?}");
                    thread::sleep(backoff);
                    backoff = (backoff * 2).min(MAX_BACKOFF);
                    continue;
                }
            };
            sink.log_on_drop(false);
            *mixer.write().unwrap() = Some(sink.mixer().clone());
            if first_open {
                println!("🔊 Audio output ready");
                first_open = false;
            } else {
                println!("🔊 Audio output reopened");
            }

            // Watch the stream; a healthy one never sets the flag.
            let opened_at = std::time::Instant::now();
            while !failed.load(Ordering::Relaxed) {
                thread::sleep(std::time::Duration::from_millis(250));
            }

            *mixer.write().unwrap() = None;
            drop(sink);

            // A stream that died right after opening means the device is still
            // unusable: back off. One that ran a while gets a quick retry.
            if opened_at.elapsed() > std::time::Duration::from_secs(10) {
                backoff = std::time::Duration::from_millis(500);
            }
            thread::sleep(backoff);
            backoff = (backoff * 2).min(MAX_BACKOFF);
        }
    });
}

fn find_keyboard_paths() -> Vec<PathBuf> {
    let mut keyboards = Vec::new();
    for (path, device) in evdev::enumerate() {
        let is_kbd = device.supported_keys().map_or(false, |keys| {
            keys.contains(KeyCode::KEY_SPACE) && keys.contains(KeyCode::KEY_A)
        });
        if is_kbd {
            keyboards.push(path);
        }
    }
    keyboards
}

fn start_keyboard_listener(path: PathBuf, state: Arc<RwLock<AppState>>, mixer: SharedMixer) {
    thread::spawn(move || {
        let mut device = match Device::open(&path) {
            Ok(d) => d,
            Err(e) => {
                eprintln!("⚠️ Failed to open keyboard device {:?}: {}", path, e);
                return;
            }
        };

        println!("⚡ Listening to keyboard {:?} at {:?}", device.name(), path);

        loop {
            match device.fetch_events() {
                Ok(events) => {
                    for event in events {
                        if event.event_type() == EventType::KEY && event.value() == 1 {
                            // Key Press Down
                            let code = event.code();
                            let state_guard = state.read().unwrap();
                            if !state_guard.is_muted.load(Ordering::Relaxed) {
                                if let Some(ref pack) = state_guard.current_pack {
                                    if let Some(sample) = pack.get_sample(code) {
                                        play_click(&sample, &mixer);
                                    }
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    eprintln!("Keyboard {:?} disconnected: {}", path, e);
                    break;
                }
            }
        }
    });
}

fn start_ipc_server(state: Arc<RwLock<AppState>>) {
    let _ = std::fs::remove_file(SOCKET_PATH);
    let listener = UnixListener::bind(SOCKET_PATH).expect("Failed to bind Unix socket");
    println!("🔌 IPC Socket active at {}", SOCKET_PATH);

    thread::spawn(move || {
        for stream in listener.incoming() {
            if let Ok(mut stream) = stream {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_ok() {
                    let cmd = line.trim();
                    let parts: Vec<&str> = cmd.split_whitespace().collect();
                    let mut response = String::new();

                    match parts.get(0).copied() {
                        Some("SET") => {
                            if let Some(pack_name) = parts.get(1) {
                                if *pack_name == "off" || *pack_name == "OFF" {
                                    let state_guard = state.read().unwrap();
                                    state_guard.is_muted.store(true, Ordering::Relaxed);
                                    response = "Muted (Sound OFF)\n".to_string();
                                } else {
                                    let dir = state.read().unwrap().soundpacks_dir.clone();
                                    let pack_path = dir.join(pack_name);
                                    match SoundPack::load(&pack_path) {
                                        Ok(pack) => {
                                            let mut state_guard = state.write().unwrap();
                                            state_guard.current_pack = Some(Arc::new(pack));
                                            state_guard.is_muted.store(false, Ordering::Relaxed);
                                            response = format!("Switched to: {}\n", pack_name);
                                            println!("Switched to profile: {}", pack_name);
                                        }
                                        Err(e) => {
                                            response = format!("Error loading pack: {}\n", e);
                                        }
                                    }
                                }
                            }
                        }
                        Some("TOGGLE") => {
                            let state_guard = state.read().unwrap();
                            let current = state_guard.is_muted.load(Ordering::Relaxed);
                            state_guard.is_muted.store(!current, Ordering::Relaxed);
                            response = format!("Muted: {}\n", !current);
                        }
                        Some("STATUS") => {
                            let state_guard = state.read().unwrap();
                            let muted = state_guard.is_muted.load(Ordering::Relaxed);
                            let name = state_guard
                                .current_pack
                                .as_ref()
                                .map(|p| p.name.as_str())
                                .unwrap_or("none");
                            response = format!("Active: {} (Muted: {})\n", name, muted);
                        }
                        Some("LIST") => {
                            let dir = state.read().unwrap().soundpacks_dir.clone();
                            if let Ok(entries) = std::fs::read_dir(dir) {
                                for entry in entries.flatten() {
                                    if entry.path().is_dir()
                                        && entry.path().join("config.json").exists()
                                    {
                                        if let Some(name) = entry.file_name().to_str() {
                                            response.push_str(name);
                                            response.push('\n');
                                        }
                                    }
                                }
                            }
                        }
                        _ => {
                            response =
                                "Unknown command. Valid: SET <name>, TOGGLE, STATUS, LIST\n"
                                    .to_string();
                        }
                    }

                    let _ = stream.write_all(response.as_bytes());
                }
            }
        }
    });
}

fn send_ipc_cmd(cmd: &str) -> Result<String, Box<dyn std::error::Error>> {
    let mut stream = UnixStream::connect(SOCKET_PATH)?;
    stream.write_all(format!("{}\n", cmd).as_bytes())?;
    let mut reader = BufReader::new(stream);
    let mut response = String::new();
    reader.read_to_string(&mut response)?;
    Ok(response)
}

fn run_kwin_script(code: &str) -> bool {
    let path = "/tmp/kwin_mechkeys_action.js";
    if std::fs::write(path, code).is_err() {
        return false;
    }
    let load_out = std::process::Command::new("qdbus")
        .args([
            "org.kde.KWin",
            "/Scripting",
            "org.kde.kwin.Scripting.loadScript",
            path,
            "mk_action",
        ])
        .output();

    if let Ok(out) = load_out {
        if out.status.success() {
            let _ = std::process::Command::new("qdbus")
                .args(["org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting.start"])
                .output();
            let _ = std::process::Command::new("qdbus")
                .args([
                    "org.kde.KWin",
                    "/Scripting",
                    "org.kde.kwin.Scripting.unloadScript",
                    "mk_action",
                ])
                .output();
            return true;
        }
    }
    false
}

fn minimize_self() {
    use std::io::Write;
    print!("\x1b[2t");
    let _ = std::io::stdout().flush();
    let script = r#"
var windows = workspace.windowList();
for (var i = 0; i < windows.length; i++) {
    var w = windows[i];
    if (w.resourceClass === "mechkeys_tui" || w.caption.indexOf("MechKeys Switch Selector") !== -1) {
        w.minimized = true;
        break;
    }
}
"#;
    run_kwin_script(script);
}

fn open_kde_menu() {
    let is_tty = unsafe { libc::isatty(libc::STDIN_FILENO) == 1 };
    if is_tty {
        let _ = tui::run_tui();
        return;
    }

    let toggle_script = r#"
var found = false;
var windows = workspace.windowList();
for (var i = 0; i < windows.length; i++) {
    var w = windows[i];
    if (w.resourceClass === "mechkeys_tui" || w.caption.indexOf("MechKeys Switch Selector") !== -1) {
        found = true;
        if (w === workspace.activeWindow && !w.minimized) {
            w.minimized = true;
        } else {
            w.minimized = false;
            workspace.activeWindow = w;
        }
        break;
    }
}
"#;

    let check_proc = std::process::Command::new("pgrep")
        .args(["-f", "mechkeys loop"])
        .output();
    let is_running = check_proc.map(|o| !o.stdout.is_empty()).unwrap_or(false);

    if is_running {
        run_kwin_script(toggle_script);
        return;
    }

    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/ganeshak11".to_string());
    let bin = format!("{}/.local/bin/mechkeys", home);
    let _ = std::process::Command::new("kitty")
        .args([
            "--class=mechkeys_tui",
            "--title=MechKeys Switch Selector",
            "-o", "remember_window_size=no",
            "-o", "initial_window_width=86c",
            "-o", "initial_window_height=16c",
            "-o", "background_image=none",
            "-o", "background=#07090e",
            "-o", "window_padding_width=6",
            "-o", "hide_window_decorations=yes",
            "-e", &bin, "loop",
        ])
        .spawn();
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let subcommand = args.get(1).map(|s| s.as_str()).unwrap_or("daemon");

    match subcommand {
        "loop" => {
            loop {
                let _ = tui::run_tui();
                minimize_self();
                std::thread::sleep(std::time::Duration::from_millis(150));
            }
        }
        "tui" => {
            let _ = tui::run_tui();
            return Ok(());
        }
        "menu" => {
            open_kde_menu();
            return Ok(());
        }
        "set" => {
            if let Some(name) = args.get(2) {
                let res = send_ipc_cmd(&format!("SET {}", name))?;
                print!("{}", res);
            } else {
                eprintln!("Usage: mechkeys set <profile_name|off>");
            }
            return Ok(());
        }
        "toggle" => {
            let res = send_ipc_cmd("TOGGLE")?;
            print!("{}", res);
            return Ok(());
        }
        "status" => {
            let res = send_ipc_cmd("STATUS")?;
            print!("{}", res);
            return Ok(());
        }
        "list" => {
            let res = send_ipc_cmd("LIST")?;
            print!("{}", res);
            return Ok(());
        }
        "daemon" | _ => {}
    }

    println!("🚀 Starting MechKeys Ultra-Low-Latency Audio Daemon...");

    let exe_dir = std::env::current_exe()?
        .parent()
        .unwrap()
        .to_path_buf();
    let mut soundpacks_dir = exe_dir.join("soundpacks");
    if !soundpacks_dir.exists() {
        soundpacks_dir = PathBuf::from("/home/ganeshak11/dev/Projects/mechkeys/soundpacks");
    }

    println!("📁 Soundpacks path: {:?}", soundpacks_dir);

    let default_profile = "cherry_mx_brown_abs";
    println!("📦 Pre-loading profile: {} into RAM...", default_profile);
    let initial_pack = match SoundPack::load(&soundpacks_dir.join(default_profile)) {
        Ok(pack) => {
            println!(
                "✅ Profile '{}' loaded: {} scancodes mapped in RAM",
                default_profile,
                pack.mappings.len()
            );
            Some(Arc::new(pack))
        }
        Err(e) => {
            eprintln!("⚠️ Failed to load default profile: {}", e);
            None
        }
    };

    let state = Arc::new(RwLock::new(AppState {
        soundpacks_dir,
        current_pack: initial_pack,
        is_muted: AtomicBool::new(false),
    }));

    // Start Audio Engine
    let mixer: SharedMixer = Arc::new(RwLock::new(None));
    start_audio_engine(mixer.clone());

    // Start IPC Socket
    start_ipc_server(state.clone());

    // Find and listen to all hardware keyboards
    let keyboards = find_keyboard_paths();
    if keyboards.is_empty() {
        eprintln!("❌ No keyboards found in /dev/input/! Are you in the 'input' group?");
    } else {
        for kbd_path in keyboards {
            start_keyboard_listener(kbd_path, state.clone(), mixer.clone());
        }
    }

    println!("\n✨ MechKeys is LIVE! Type on your keyboard to hear the mechanical switches!");
    println!("💡 Tip: Run `mechkeys menu` in another terminal or bind it to a shortcut to switch switches!\n");

    loop {
        thread::sleep(std::time::Duration::from_secs(3600));
    }
}
