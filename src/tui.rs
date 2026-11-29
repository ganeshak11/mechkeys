use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;

const SOCKET_PATH: &str = "/tmp/mechkeys.sock";

struct RawModeGuard {
    orig_termios: libc::termios,
}

impl RawModeGuard {
    fn new() -> io::Result<Self> {
        unsafe {
            let mut orig: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(libc::STDIN_FILENO, &mut orig) != 0 {
                return Err(io::Error::last_os_error());
            }

            let mut raw = orig;
            raw.c_lflag &= !(libc::ECHO | libc::ICANON | libc::ISIG | libc::IEXTEN);
            raw.c_iflag &= !(libc::IXON | libc::ICRNL);
            raw.c_cflag |= libc::CS8;
            raw.c_cc[libc::VMIN] = 1;
            raw.c_cc[libc::VTIME] = 0;

            if libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &raw) != 0 {
                return Err(io::Error::last_os_error());
            }

            Ok(Self { orig_termios: orig })
        }
    }
}

impl Drop for RawModeGuard {
    fn drop(&mut self) {
        unsafe {
            libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &self.orig_termios);
            print!("\x1b[?25h\x1b[0m\n");
            let _ = io::stdout().flush();
        }
    }
}

pub struct ProfileItem {
    pub key: char,
    pub id: &'static str,
    pub name: &'static str,
    pub tag: &'static str,
    pub specs: &'static str,
    pub desc: &'static str,
}

pub const CLASSIC_PROFILES: &[ProfileItem] = &[
    ProfileItem {
        key: '1',
        id: "cherry_mx_brown_abs",
        name: "Cherry MX Brown",
        tag: "TACTILE",
        specs: "55g",
        desc: "gentle tactile bump • deep thock",
    },
    ProfileItem {
        key: '2',
        id: "cherry_mx_red_abs",
        name: "Cherry MX Red",
        tag: "LINEAR",
        specs: "45g",
        desc: "smooth rapid travel • soft bottom-out",
    },
    ProfileItem {
        key: '3',
        id: "kailh_box_white",
        name: "Kailh Box White",
        tag: "CLICKY",
        specs: "50g",
        desc: "dual click-bar • high sharp snap",
    },
    ProfileItem {
        key: '4',
        id: "glorious_panda",
        name: "Glorious Panda",
        tag: "TACTILE",
        specs: "67g",
        desc: "snappy heavy bump • creamy acoustic",
    },
    ProfileItem {
        key: '5',
        id: "unicomp_classic",
        name: "IBM Model M (1985)",
        tag: "BUCKLING",
        specs: "70g",
        desc: "mechanical spring ping • vintage click",
    },
    ProfileItem {
        key: '6',
        id: "nk_cream",
        name: "NovelKeys Cream",
        tag: "POM_LIN",
        specs: "55g",
        desc: "self-lubricating stem • creamy clack",
    },
    ProfileItem {
        key: '7',
        id: "tealios_v2",
        name: "Tealios v2",
        tag: "BOUTIQUE",
        specs: "67g",
        desc: "ultra-smooth travel • marble bottom",
    },
    ProfileItem {
        key: '0',
        id: "off",
        name: "Audio Mute",
        tag: "STEALTH",
        specs: "0dB",
        desc: "silence all keystroke audio output",
    },
];

pub const MEME_PROFILES: &[ProfileItem] = &[
    ProfileItem {
        key: '1',
        id: "pop_cat",
        name: "Pop Cat",
        tag: "MEME",
        specs: "POP",
        desc: "acoustic mouth pop on every keystroke",
    },
    ProfileItem {
        key: '2',
        id: "windows_xp",
        name: "Windows XP",
        tag: "CHAOS",
        specs: "DING",
        desc: "ding on typing • usb chime • error on enter",
    },
    ProfileItem {
        key: '3',
        id: "vine_boom",
        name: "Vine Boom",
        tag: "JUMPSCARE",
        specs: "BOOM",
        desc: "subtle tap • massive boom on space/enter",
    },
    ProfileItem {
        key: '4',
        id: "voice_demo",
        name: "Voice Synth",
        tag: "SPEECH",
        specs: "TTS",
        desc: "real-time speech phonetic synthesizer",
    },
    ProfileItem {
        key: '5',
        id: "rosenclick",
        name: "Rosen Click",
        tag: "NOICE",
        specs: "NOICE",
        desc: "michael rosen crisp mouth clicks",
    },
];

fn query_current_profile() -> (String, bool) {
    if let Ok(mut stream) = UnixStream::connect(SOCKET_PATH) {
        let _ = stream.write_all(b"STATUS\n");
        let mut buf = [0u8; 256];
        if let Ok(n) = stream.read(&mut buf) {
            let s = String::from_utf8_lossy(&buf[..n]);
            let is_muted = s.contains("Muted: true");
            let active = if let Some(pos) = s.find("Active: ") {
                let rest = &s[pos + 8..];
                if let Some(end) = rest.find(' ') {
                    rest[..end].to_string()
                } else {
                    rest.trim().to_string()
                }
            } else {
                "unknown".to_string()
            };
            return (active, is_muted);
        }
    }
    ("unknown".to_string(), false)
}

fn send_switch_cmd(id: &str) -> Result<String, io::Error> {
    let mut stream = UnixStream::connect(SOCKET_PATH)?;
    let cmd = format!("SET {}\n", id);
    stream.write_all(cmd.as_bytes())?;
    let mut buf = [0u8; 256];
    let n = stream.read(&mut buf)?;
    Ok(String::from_utf8_lossy(&buf[..n]).trim().to_string())
}

// Safe character-based padding that NEVER panics on UTF-8 multi-byte characters
fn safe_pad(s: &str, target_width: usize) -> String {
    let count = s.chars().count();
    if count >= target_width {
        s.chars().take(target_width).collect()
    } else {
        let mut out = String::with_capacity(s.len() + (target_width - count));
        out.push_str(s);
        for _ in 0..(target_width - count) {
            out.push(' ');
        }
        out
    }
}

pub fn run_tui() -> io::Result<()> {
    let _guard = RawModeGuard::new()?;

    // Hide cursor & clear screen completely
    print!("\x1b[?25l\x1b[2J\x1b[H");
    io::stdout().flush()?;

    let (active_id, is_muted) = query_current_profile();
    let mut tab = 0; // 0 = Classic, 1 = Memes
    let mut selected_idx = 0;

    // INNER CONTENT WIDTH: 80 characters
    // Entire box is 82 characters from ┌ to ┐
    loop {
        let items = if tab == 0 { CLASSIC_PROFILES } else { MEME_PROFILES };
        if selected_idx >= items.len() {
            selected_idx = 0;
        }

        // Full redraw: clear screen and move to top
        print!("\x1b[2J\x1b[H");

        println!("\x1b[1;36m┌──────────────────────────────────────────────────────────────────────────────────┐\x1b[0m\x1b[K");
        println!("\x1b[1;36m│\x1b[0m \x1b[1;37m⚡ MECHKEYS :: SWITCH SELECTOR\x1b[0m                         \x1b[90m[Tab] Mode   [q / Esc] Quit\x1b[0m \x1b[1;36m│\x1b[0m\x1b[K");
        println!("\x1b[1;36m├──────────────────────────────────────────────────────────────────────────────────┤\x1b[0m\x1b[K");

        // Tabs
        if tab == 0 {
            println!("\x1b[1;36m│\x1b[0m  \x1b[1;32;4m[1] MECHANICAL SWITCHES\x1b[0m          \x1b[90m[2] MEME & CHAOS SOUNDS\x1b[0m                                 \x1b[1;36m│\x1b[0m\x1b[K");
        } else {
            println!("\x1b[1;36m│\x1b[0m  \x1b[90m[1] MECHANICAL SWITCHES\x1b[0m          \x1b[1;35;4m[2] MEME & CHAOS SOUNDS\x1b[0m                                 \x1b[1;36m│\x1b[0m\x1b[K");
        }
        println!("\x1b[1;36m├──────────────────────────────────────────────────────────────────────────────────┤\x1b[0m\x1b[K");

        // Profile List - exactly 8 rows for constant uniform height
        for row_i in 0..8 {
            if row_i < items.len() {
                let item = &items[row_i];
                let is_cursor = row_i == selected_idx;
                let is_active = (item.id == "off" && is_muted) || (item.id == active_id && !is_muted);

                let cursor_glyph = if is_cursor { "❯" } else { " " };
                let key_badge = format!("[{}]", item.key);
                let tag_badge = format!("[{}]", safe_pad(item.tag, 8));
                let specs_text = safe_pad(item.specs, 4);
                let name_padded = safe_pad(item.name, 20);
                let desc_padded = safe_pad(item.desc, 32);

                let status_badge = if is_active {
                    "● ACTIVE"
                } else {
                    "        "
                };

                // Apply ANSI styling while keeping exact visible spacing (80 visible chars)
                let c_cursor = if is_cursor { "\x1b[1;33m" } else { " " };
                let c_key = "\x1b[1;36m";
                let c_name = if is_cursor {
                    "\x1b[1;37;7m"
                } else if is_active {
                    "\x1b[1;32m"
                } else {
                    "\x1b[37m"
                };
                let c_tag = "\x1b[90m";
                let c_specs = "\x1b[1;33m";
                let c_desc = "\x1b[36m";
                let c_status = if is_active { "\x1b[1;32m" } else { "" };
                let rst = "\x1b[0m";

                println!(
                    "\x1b[1;36m│\x1b[0m {}{}{} {}{}{} {}{}{} {}{}{} {}{}{} {}{}{} {}{}{} \x1b[1;36m│\x1b[0m\x1b[K",
                    c_cursor, cursor_glyph, rst,
                    c_key, key_badge, rst,
                    c_name, name_padded, rst,
                    c_tag, tag_badge, rst,
                    c_specs, specs_text, rst,
                    c_desc, desc_padded, rst,
                    c_status, status_badge, rst
                );
            } else {
                // Empty placeholder row
                println!("\x1b[1;36m│\x1b[0m                                                                                  \x1b[1;36m│\x1b[0m\x1b[K");
            }
        }

        println!("\x1b[1;36m├──────────────────────────────────────────────────────────────────────────────────┤\x1b[0m\x1b[K");
        let curr = &items[selected_idx];
        let specs_badge = format!("\x1b[1;33m{:<5}\x1b[0m", curr.specs);
        let desc_full = safe_pad(curr.desc, 58);

        println!(
            "\x1b[1;36m│\x1b[0m \x1b[90mSpecs:\x1b[0m {}  \x1b[90mProfile:\x1b[0m \x1b[36m{}\x1b[0m \x1b[1;36m│\x1b[0m\x1b[K",
            specs_badge, desc_full
        );
        println!("\x1b[1;36m└──────────────────────────────────────────────────────────────────────────────────┘\x1b[0m\x1b[K");
        io::stdout().flush()?;

        // Read single key
        let mut key_buf = [0u8; 3];
        let bytes_read = io::stdin().read(&mut key_buf)?;
        if bytes_read == 0 {
            break;
        }

        match key_buf[0] {
            b'q' | b'Q' | 27 if bytes_read == 1 => {
                break;
            }
            27 if bytes_read == 3 && key_buf[1] == b'[' => {
                match key_buf[2] {
                    b'A' => {
                        if selected_idx > 0 {
                            selected_idx -= 1;
                        } else {
                            selected_idx = items.len() - 1;
                        }
                    }
                    b'B' => {
                        if selected_idx + 1 < items.len() {
                            selected_idx += 1;
                        } else {
                            selected_idx = 0;
                        }
                    }
                    _ => {}
                }
            }
            b'k' | b'K' => {
                if selected_idx > 0 {
                    selected_idx -= 1;
                } else {
                    selected_idx = items.len() - 1;
                }
            }
            b'j' | b'J' => {
                if selected_idx + 1 < items.len() {
                    selected_idx += 1;
                } else {
                    selected_idx = 0;
                }
            }
            b'\t' => {
                tab = 1 - tab;
                selected_idx = 0;
            }
            b'\r' | b'\n' | b' ' => {
                let target = items[selected_idx].id;
                let _ = send_switch_cmd(target);
                let _ = std::process::Command::new("notify-send")
                    .args([
                        "⌨️ MechKeys",
                        &format!("Switched to: {}", items[selected_idx].name),
                        "-t", "1200",
                        "-a", "MechKeys"
                    ])
                    .spawn();
                break;
            }
            ch if (ch >= b'0' && ch <= b'9') => {
                let char_key = ch as char;
                if let Some(target) = items.iter().find(|i| i.key == char_key) {
                    let _ = send_switch_cmd(target.id);
                    let _ = std::process::Command::new("notify-send")
                        .args([
                            "⌨️ MechKeys",
                            &format!("Switched to: {}", target.name),
                            "-t", "1200",
                            "-a", "MechKeys"
                        ])
                        .spawn();
                    break;
                }
            }
            _ => {}
        }
    }

    Ok(())
}
