#!/usr/bin/env python3
"""
MECHKEYS :: TERMINAL TUI DROPDOWN ENGINE
Minimalist, zero-cringe Linux developer aesthetic for KDE Plasma / Wayland.
"""

import sys
import socket
from PyQt6.QtWidgets import (
    QApplication, QWidget, QVBoxLayout, QHBoxLayout, QLabel, 
    QFrame, QStackedWidget, QPushButton, QGraphicsDropShadowEffect
)
from PyQt6.QtCore import Qt, QTimer, QEvent
from PyQt6.QtNetwork import QLocalServer
from PyQt6.QtGui import QColor, QFont, QKeyEvent

SOCKET_PATH = "/tmp/mechkeys.sock"

SWITCH_PROFILES = [
    {
        "id": "cherry_mx_brown_abs",
        "name": "cherry_mx_brown",
        "tag": "TACTILE",
        "specs": "55g",
        "desc": "gentle tactile bump • deep thock",
        "key": "1"
    },
    {
        "id": "cherry_mx_red_abs",
        "name": "cherry_mx_red",
        "tag": "LINEAR",
        "specs": "45g",
        "desc": "smooth rapid travel • soft bottom-out",
        "key": "2"
    },
    {
        "id": "kailh_box_white",
        "name": "kailh_box_white",
        "tag": "CLICKY",
        "specs": "50g",
        "desc": "dual click-bar • high sharp snap",
        "key": "3"
    },
    {
        "id": "glorious_panda",
        "name": "glorious_panda",
        "tag": "TACTILE",
        "specs": "67g",
        "desc": "snappy heavy bump • creamy acoustic",
        "key": "4"
    },
    {
        "id": "unicomp_classic",
        "name": "ibm_model_m_1985",
        "tag": "BUCKLING",
        "specs": "70g",
        "desc": "mechanical spring ping • vintage click",
        "key": "5"
    },
    {
        "id": "nk_cream",
        "name": "novelkeys_cream",
        "tag": "POM_LIN",
        "specs": "55g",
        "desc": "self-lubricating stem • deep creamy clack",
        "key": "6"
    },
    {
        "id": "tealios_v2",
        "name": "tealios_v2",
        "tag": "BOUTIQUE",
        "specs": "67g",
        "desc": "ultra-smooth travel • marble bottom-out",
        "key": "7"
    },
    {
        "id": "off",
        "name": "audio_mute",
        "tag": "STEALTH",
        "specs": "0dB",
        "desc": "silence all keystroke audio output",
        "key": "0"
    }
]

PRANK_PROFILES = [
    {
        "id": "pop_cat",
        "name": "pop_cat",
        "tag": "MEME",
        "specs": "POP",
        "desc": "acoustic mouth pop on every keystroke",
        "key": "1"
    },
    {
        "id": "windows_xp",
        "name": "windows_xp",
        "tag": "CHAOS",
        "specs": "DING",
        "desc": "ding on typing • usb chime • error on enter",
        "key": "2"
    },
    {
        "id": "vine_boom",
        "name": "vine_boom",
        "tag": "JUMPSCARE",
        "specs": "BOOM",
        "desc": "subtle tap • massive boom on space/enter",
        "key": "3"
    },
    {
        "id": "voice_demo",
        "name": "voice_synth",
        "tag": "SPEECH",
        "specs": "TTS",
        "desc": "real-time speech phonetic synthesizer",
        "key": "4"
    },
    {
        "id": "rosenclick",
        "name": "rosen_click",
        "tag": "MEME",
        "specs": "NICE",
        "desc": "michael rosen crisp tongue pop click",
        "key": "5"
    }
]

def send_ipc(command: str) -> str:
    try:
        client = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        client.settimeout(0.2)
        client.connect(SOCKET_PATH)
        client.sendall(command.strip().encode("utf-8"))
        response = client.recv(1024).decode("utf-8")
        client.close()
        return response.strip()
    except Exception as e:
        return f"ERR: {e}"

class TerminalRow(QFrame):
    def __init__(self, data, is_active, on_click):
        super().__init__()
        self.data = data
        self.is_active = is_active
        self.on_click = on_click
        self.is_hovered = False

        self.setFixedHeight(36)
        self.setCursor(Qt.CursorShape.PointingHandCursor)

        layout = QHBoxLayout(self)
        layout.setContentsMargins(12, 0, 12, 0)
        layout.setSpacing(10)

        # Indicator / Key index
        self.lbl_cursor = QLabel(">" if is_active else " ")
        self.lbl_cursor.setFixedWidth(12)
        self.lbl_cursor.setFont(QFont("monospace", 10, QFont.Weight.Bold))

        self.lbl_key = QLabel(f"[{data['key']}]")
        self.lbl_key.setFixedWidth(30)
        self.lbl_key.setFont(QFont("monospace", 10, QFont.Weight.Bold))

        self.lbl_name = QLabel(data["name"])
        self.lbl_name.setFixedWidth(145)
        self.lbl_name.setFont(QFont("monospace", 10, QFont.Weight.Medium))

        self.lbl_tag = QLabel(f"[{data['tag']}]")
        self.lbl_tag.setFixedWidth(80)
        self.lbl_tag.setFont(QFont("monospace", 9))

        self.lbl_specs = QLabel(data["specs"])
        self.lbl_specs.setFixedWidth(40)
        self.lbl_specs.setFont(QFont("monospace", 9))

        self.lbl_desc = QLabel(data["desc"])
        self.lbl_desc.setFont(QFont("monospace", 9))

        layout.addWidget(self.lbl_cursor)
        layout.addWidget(self.lbl_key)
        layout.addWidget(self.lbl_name)
        layout.addWidget(self.lbl_tag)
        layout.addWidget(self.lbl_specs)
        layout.addWidget(self.lbl_desc)
        layout.addStretch()

        self.lbl_status = QLabel("[*] ACTIVE" if is_active else "")
        self.lbl_status.setFont(QFont("monospace", 9, QFont.Weight.Bold))
        layout.addWidget(self.lbl_status)

        self.apply_theme()

    def set_active(self, active: bool):
        self.is_active = active
        self.apply_theme()

    def apply_theme(self):
        if self.is_active:
            self.setStyleSheet("""
                QFrame {
                    background: #111b15;
                    border: 1px solid #00ff88;
                    border-radius: 2px;
                }
            """)
            self.lbl_cursor.setText(">")
            self.lbl_cursor.setStyleSheet("color: #00ff88;")
            self.lbl_key.setStyleSheet("color: #00ff88;")
            self.lbl_name.setStyleSheet("color: #ffffff; font-weight: bold;")
            self.lbl_tag.setStyleSheet("color: #00ff88;")
            self.lbl_specs.setStyleSheet("color: #94a3b8;")
            self.lbl_desc.setStyleSheet("color: #cbd5e1;")
            self.lbl_status.setText("[*] ACTIVE")
            self.lbl_status.setStyleSheet("color: #00ff88;")
        elif self.is_hovered:
            self.setStyleSheet("""
                QFrame {
                    background: #161c28;
                    border: 1px solid #38bdf8;
                    border-radius: 2px;
                }
            """)
            self.lbl_cursor.setText(">")
            self.lbl_cursor.setStyleSheet("color: #38bdf8;")
            self.lbl_key.setStyleSheet("color: #38bdf8;")
            self.lbl_name.setStyleSheet("color: #f8fafc;")
            self.lbl_tag.setStyleSheet("color: #38bdf8;")
            self.lbl_specs.setStyleSheet("color: #e2e8f0;")
            self.lbl_desc.setStyleSheet("color: #94a3b8;")
            self.lbl_status.setText("")
        else:
            self.setStyleSheet("""
                QFrame {
                    background: transparent;
                    border: 1px solid transparent;
                    border-radius: 2px;
                }
            """)
            self.lbl_cursor.setText(" ")
            self.lbl_cursor.setStyleSheet("color: transparent;")
            self.lbl_key.setStyleSheet("color: #64748b;")
            self.lbl_name.setStyleSheet("color: #cbd5e1;")
            self.lbl_tag.setStyleSheet("color: #64748b;")
            self.lbl_specs.setStyleSheet("color: #475569;")
            self.lbl_desc.setStyleSheet("color: #64748b;")
            self.lbl_status.setText("")

    def set_hover(self, state: bool):
        self.is_hovered = state
        self.apply_theme()

    def mousePressEvent(self, event):
        if event.button() == Qt.MouseButton.LeftButton:
            self.on_click(self.data["id"])

    def enterEvent(self, event):
        self.set_hover(True)
        super().enterEvent(event)

    def leaveEvent(self, event):
        self.set_hover(False)
        super().leaveEvent(event)

class MechkeysDropdownUI(QWidget):
    def __init__(self):
        super().__init__()

        self.setWindowFlags(
            Qt.WindowType.FramelessWindowHint |
            Qt.WindowType.WindowStaysOnTopHint |
            Qt.WindowType.Tool
        )
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)

        self.current_tab = 0
        self.selected_idx = 0
        self.switch_rows = []
        self.prank_rows = []
        self._can_autoclose = False

        self.fetch_state()
        self.init_ui()

    def refresh_state(self):
        self.fetch_state()
        for row in self.switch_rows:
            is_act = (self.is_muted and row.data["id"] == "off") or (not self.is_muted and row.data["id"] == self.active_profile)
            row.set_active(is_act)
        for row in self.prank_rows:
            is_act = (not self.is_muted and row.data["id"] == self.active_profile)
            row.set_active(is_act)
        self.update_tab_styles()

    def changeEvent(self, event):
        if event.type() == QEvent.Type.ActivationChange:
            if not self.isActiveWindow():
                self.hide()
        super().changeEvent(event)

    def fetch_state(self):
        raw = send_ipc("STATUS")
        self.active_profile = "cherry_mx_brown_abs"
        self.is_muted = False
        if "Active:" in raw:
            try:
                parts = raw.split("Active:", 1)[1].split("(")
                self.active_profile = parts[0].strip()
                if "Muted: true" in raw:
                    self.is_muted = True
            except Exception:
                pass

        # If active profile is a prank, default to prank tab
        prank_ids = [p["id"] for p in PRANK_PROFILES]
        if self.active_profile in prank_ids:
            self.current_tab = 1

    def init_ui(self):
        self.setFixedWidth(560)

        main_layout = QVBoxLayout(self)
        main_layout.setContentsMargins(8, 8, 8, 8)

        # Terminal Outer Box
        container = QFrame()
        container.setObjectName("terminalContainer")
        container.setStyleSheet("""
            QFrame#terminalContainer {
                background-color: #0b0e14;
                border: 1px solid #1e2430;
                border-top: 2px solid #00ff88;
                border-radius: 4px;
            }
        """)

        # Drop Shadow
        shadow = QGraphicsDropShadowEffect(self)
        shadow.setBlurRadius(24)
        shadow.setColor(QColor(0, 0, 0, 200))
        shadow.setOffset(0, 8)
        container.setGraphicsEffect(shadow)

        container_layout = QVBoxLayout(container)
        container_layout.setContentsMargins(14, 12, 14, 12)
        container_layout.setSpacing(10)

        # Terminal Header
        hdr = QHBoxLayout()
        hdr.setContentsMargins(0, 0, 0, 0)
        
        lbl_brand = QLabel("// MECHKEYS :: SWITCH_ENGINE")
        lbl_brand.setFont(QFont("monospace", 10, QFont.Weight.Bold))
        lbl_brand.setStyleSheet("color: #00ff88; letter-spacing: 1px;")

        lbl_sock = QLabel(SOCKET_PATH)
        lbl_sock.setFont(QFont("monospace", 9))
        lbl_sock.setStyleSheet("color: #475569;")

        hdr.addWidget(lbl_brand)
        hdr.addStretch()
        hdr.addWidget(lbl_sock)
        container_layout.addLayout(hdr)

        # Divider
        div = QFrame()
        div.setFrameShape(QFrame.Shape.HLine)
        div.setStyleSheet("background: #1e2430; max-height: 1px;")
        container_layout.addWidget(div)

        # Mode Tabs
        tab_bar = QHBoxLayout()
        tab_bar.setSpacing(6)

        self.btn_switches = QPushButton("[1] MECHANICAL_SWITCHES")
        self.btn_pranks = QPushButton("[2] PRANK_PAYLOADS")

        for btn in (self.btn_switches, self.btn_pranks):
            btn.setFont(QFont("monospace", 9, QFont.Weight.Bold))
            btn.setCursor(Qt.CursorShape.PointingHandCursor)
            btn.setFixedHeight(28)

        self.btn_switches.clicked.connect(lambda: self.switch_to_tab(0))
        self.btn_pranks.clicked.connect(lambda: self.switch_to_tab(1))

        tab_bar.addWidget(self.btn_switches)
        tab_bar.addWidget(self.btn_pranks)
        tab_bar.addStretch()
        container_layout.addLayout(tab_bar)

        # Stacked Pages
        self.stack = QStackedWidget()

        # Page 0: Switches
        page0 = QWidget()
        page0_layout = QVBoxLayout(page0)
        page0_layout.setContentsMargins(0, 4, 0, 4)
        page0_layout.setSpacing(3)

        for i, item in enumerate(SWITCH_PROFILES):
            is_active = (self.is_muted and item["id"] == "off") or (not self.is_muted and item["id"] == self.active_profile)
            if is_active and self.current_tab == 0:
                self.selected_idx = i
            row = TerminalRow(item, is_active, self.select_profile)
            self.switch_rows.append(row)
            page0_layout.addWidget(row)
        self.stack.addWidget(page0)

        # Page 1: Pranks
        page1 = QWidget()
        page1_layout = QVBoxLayout(page1)
        page1_layout.setContentsMargins(0, 4, 0, 4)
        page1_layout.setSpacing(3)

        for i, item in enumerate(PRANK_PROFILES):
            is_active = (self.is_muted and item["id"] == "off") or (not self.is_muted and item["id"] == self.active_profile)
            if is_active and self.current_tab == 1:
                self.selected_idx = i
            row = TerminalRow(item, is_active, self.select_profile)
            self.prank_rows.append(row)
            page1_layout.addWidget(row)
        self.stack.addWidget(page1)

        container_layout.addWidget(self.stack)

        # Terminal Footer / Cheatsheet
        div2 = QFrame()
        div2.setFrameShape(QFrame.Shape.HLine)
        div2.setStyleSheet("background: #1e2430; max-height: 1px;")
        container_layout.addWidget(div2)

        footer = QHBoxLayout()
        footer.setContentsMargins(0, 2, 0, 0)
        lbl_hint = QLabel("[0-7] SELECT   [Tab/←/→] MODE   [↑/↓] NAV   [ESC] EXIT")
        lbl_hint.setFont(QFont("monospace", 8, QFont.Weight.Medium))
        lbl_hint.setStyleSheet("color: #475569; letter-spacing: 0.5px;")
        footer.addWidget(lbl_hint)
        container_layout.addLayout(footer)

        main_layout.addWidget(container)

        self.update_tab_styles()
        self.position_window()

        QTimer.singleShot(350, self._arm_autoclose)

    def _arm_autoclose(self):
        self._can_autoclose = True

    def changeEvent(self, event):
        if event.type() == event.Type.ActivationChange:
            if self._can_autoclose and not self.isActiveWindow():
                self.close()
        super().changeEvent(event)

    def update_tab_styles(self):
        active_tab_style = """
            QPushButton {
                background: #161c28;
                color: #38bdf8;
                border: 1px solid #38bdf8;
                border-radius: 2px;
                padding: 0 10px;
            }
        """
        inactive_tab_style = """
            QPushButton {
                background: transparent;
                color: #64748b;
                border: 1px solid #1e2430;
                border-radius: 2px;
                padding: 0 10px;
            }
            QPushButton:hover {
                color: #94a3b8;
                border: 1px solid #334155;
            }
        """
        if self.current_tab == 0:
            self.btn_switches.setStyleSheet(active_tab_style)
            self.btn_pranks.setStyleSheet(inactive_tab_style)
        else:
            self.btn_switches.setStyleSheet(inactive_tab_style)
            self.btn_pranks.setStyleSheet(active_tab_style)

        self.stack.setCurrentIndex(self.current_tab)

        rows = self.active_rows()
        if 0 <= self.selected_idx < len(rows):
            rows[self.selected_idx].set_hover(True)

    def switch_to_tab(self, tab_idx):
        if self.current_tab != tab_idx:
            old_rows = self.active_rows()
            if 0 <= self.selected_idx < len(old_rows) and not old_rows[self.selected_idx].is_active:
                old_rows[self.selected_idx].set_hover(False)

            self.current_tab = tab_idx
            self.selected_idx = 0
            for i, row in enumerate(self.active_rows()):
                if row.is_active:
                    self.selected_idx = i
                    break
            self.update_tab_styles()

    def active_rows(self):
        return self.switch_rows if self.current_tab == 0 else self.prank_rows

    def active_profiles(self):
        return SWITCH_PROFILES if self.current_tab == 0 else PRANK_PROFILES

    def position_window(self):
        screen = QApplication.primaryScreen().geometry()
        x = (screen.width() - self.width()) // 2
        y = 45
        self.move(x, y)

    def select_profile(self, profile_id):
        if profile_id == "off":
            send_ipc("SET off")
            self.notify("MECHKEYS", "MUTE_STATE: ENABLED [0dB]")
        else:
            send_ipc(f"SET {profile_id}")
            all_profiles = SWITCH_PROFILES + PRANK_PROFILES
            name = next((p["name"] for p in all_profiles if p["id"] == profile_id), profile_id)
            self.notify("MECHKEYS", f"SWITCH_PROFILE: {name.upper()}")
        self.hide()

    def notify(self, title, msg):
        import subprocess
        try:
            subprocess.Popen(["notify-send", title, msg, "-t", "1000", "-a", "MechKeys"])
        except Exception:
            pass

    def keyPressEvent(self, event: QKeyEvent):
        key = event.key()
        text = event.text()

        KEY_MAP = {
            "1": Qt.Key.Key_1,
            "2": Qt.Key.Key_2,
            "3": Qt.Key.Key_3,
            "4": Qt.Key.Key_4,
            "5": Qt.Key.Key_5,
            "6": Qt.Key.Key_6,
            "7": Qt.Key.Key_7,
            "0": Qt.Key.Key_0,
        }

        if key in (Qt.Key.Key_Tab, Qt.Key.Key_Right, Qt.Key.Key_Left):
            self.switch_to_tab(1 - self.current_tab)
            return

        profiles = self.active_profiles()
        for item in profiles:
            k = item["key"]
            if text == k or key == KEY_MAP.get(k):
                self.select_profile(item["id"])
                return

        rows = self.active_rows()
        if key == Qt.Key.Key_Escape:
            self.hide()
        elif key == Qt.Key.Key_Down:
            if not rows[self.selected_idx].is_active:
                rows[self.selected_idx].set_hover(False)
            self.selected_idx = (self.selected_idx + 1) % len(rows)
            rows[self.selected_idx].set_hover(True)
        elif key == Qt.Key.Key_Up:
            if not rows[self.selected_idx].is_active:
                rows[self.selected_idx].set_hover(False)
            self.selected_idx = (self.selected_idx - 1 + len(rows)) % len(rows)
            rows[self.selected_idx].set_hover(True)
        elif key in (Qt.Key.Key_Return, Qt.Key.Key_Enter, Qt.Key.Key_Space):
            chosen = profiles[self.selected_idx]["id"]
            self.select_profile(chosen)
        else:
            super().keyPressEvent(event)

MENU_SOCKET = "/tmp/mechkeys_menu.sock"

def try_send_toggle():
    try:
        client = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        client.settimeout(0.1)
        client.connect(MENU_SOCKET)
        client.sendall(b"TOGGLE\n")
        client.close()
        return True
    except Exception:
        return False

def main():
    is_daemon = "--daemon" in sys.argv or "-d" in sys.argv
    
    # If already running, send instant toggle command and exit
    if not is_daemon and try_send_toggle():
        sys.exit(0)

    app = QApplication(sys.argv)
    app.setQuitOnLastWindowClosed(False)

    window = MechkeysDropdownUI()

    server = QLocalServer()
    QLocalServer.removeServer(MENU_SOCKET)
    if not server.listen(MENU_SOCKET):
        print(f"Warning: Could not listen on {MENU_SOCKET}")

    def on_client_connected():
        conn = server.nextPendingConnection()
        if conn:
            conn.waitForReadyRead(50)
            data = conn.readAll().data().decode("utf-8").strip()
            conn.disconnectFromServer()
            if data == "HIDE":
                window.hide()
            elif data == "SHOW":
                window.refresh_state()
                window.position_window()
                window.show()
                window.raise_()
                window.activateWindow()
            else: # TOGGLE
                if window.isVisible():
                    window.hide()
                else:
                    window.refresh_state()
                    window.position_window()
                    window.show()
                    window.raise_()
                    window.activateWindow()

    server.newConnection.connect(on_client_connected)

    if not is_daemon:
        window.position_window()
        window.show()
        window.raise_()
        window.activateWindow()

    sys.exit(app.exec())

if __name__ == "__main__":
    main()
