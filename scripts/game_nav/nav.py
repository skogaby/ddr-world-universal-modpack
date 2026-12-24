#!/usr/bin/env python3
"""nav.py -- the engine behind the game_nav shell scripts (python3 stdlib only).

Each script is a thin wrapper around one subcommand here. A run keeps ONE
SpiceAPI connection open, and decides what to do from the game's own log
(`log.txt`: the hook's scene-change lines plus the game's ENTRYFLOW card-in
state machine), polled every 50 ms. Nothing needs the window, the display or
the focus.

Instances: `main` is the normal install; `a`, `b`, `c` are the test-rig clones
(`C:\\ddr_battle_<x>\\contents`). See README.md.
"""
from __future__ import annotations

import base64
import filecmp
import json
import os
import re
import shlex
import shutil
import signal
import socket
import subprocess
import sys
import time

POLL = 0.05
HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
DLL = "ddr_world_hook.dll"
TMP = "/tmp"

SCENES = {
    "NOW_LOADING": 0, "HARDWARE_CHECK": 1, "TITLE": 14, "TITLE_SCREEN": 14, "ATTRACT_DEMO": 16,
    "LANGUAGE_TO_MODE_INTERSTITIAL": 18, "EAM_ENTRY": 19, "MODE_SELECT": 20, "CAUTION": 21,
    "CAUTION_TO_SONG_INTERSTITIAL": 24, "SONG_SELECT": 25, "SONG_TO_STAGE_INTERSTITIAL": 26,
    "STAGE_INDICATOR": 27, "GAMEPLAY": 28, "STAGE_RESULT": 29, "RESULTS_DETAIL": 30,
    "STAGE_WAIT": 31, "FINAL_RESULTS": 32, "FINAL_TO_THANKS_INTERSTITIAL": 33, "EAM_EXIT": 34,
    "THANK_YOU": 35, "START_TO_LANGUAGE_INTERSTITIAL": 41, "LANGUAGE_SELECT": 42,
}
TITLE, DEMO, ENTRY, MODE, CAUTION, SONGS, GAMEPLAY = 14, 16, 19, 20, 21, 25, 28


class NavError(Exception):
    pass


def say(msg):
    print(msg, flush=True)


# --------------------------------------------------------------------------
# Instances
# --------------------------------------------------------------------------

BOTTLES = os.path.expanduser("~/Library/Application Support/CrossOver/Bottles")
MAIN_DIR = os.environ.get("DDR_WORLD_INSTALL") or os.path.join(BOTTLES, "bemani/drive_c/ddr_world/contents")
WINE = os.environ.get("WINE_BIN") or "/Applications/CrossOver.app/Contents/SharedSupport/CrossOver/bin/wine"

# suffix of the PCBID, port, player 1 card, player 2 card. Ports are two apart:
# spice2x also listens on port + 1 (its WebSocket API).
RIG = {
    "a": ("84A", 1341, "E0040159F4D19F72", "E0040159F4D19F74"),
    "b": ("84B", 1343, "E0040159F4D19F73", "E0040159F4D19F75"),
    "c": ("84C", 1345, "E0040159F4D19F74", "E0040159F4D19F75"),
}
PCBID_BASE = "01201000026FDC3AB"


def drive_c():
    """drive_c of the bottle holding the main install."""
    m = re.match(r"(.*/drive_c)/", MAIN_DIR + "/")
    return m.group(1) if m else os.path.join(BOTTLES, "bemani/drive_c")


def rig_dir(name):
    return os.path.join(drive_c(), "ddr_battle_" + name, "contents")


class Instance:
    def __init__(self, name, over):
        env = os.environ.get
        self.name = name
        if name == "main":
            d = dict(dir=MAIN_DIR, port=1337, pcbid=PCBID_BASE + "849", url="http://127.0.0.1:5720",
                     card="E0040159F4D19F72", card2="E0040159F4D19F73")
        elif re.fullmatch(r"[a-z0-9_-]+", name):
            d = dict(dir=rig_dir(name), url="http://127.0.0.1:5721")
            if name in RIG:
                suffix, d["port"], d["card"], d["card2"] = RIG[name]
                d["pcbid"] = PCBID_BASE + suffix
            # settings recorded by setup_instance.sh for a clone outside the table
            try:
                with open(os.path.join(os.path.dirname(d["dir"]), "instance.json")) as f:
                    d.update(json.load(f))
            except OSError:
                pass
        else:
            raise NavError("bad instance name '%s' (want main, a, b, ...)" % name)
        d["pin"] = "1337"
        for key in ("dir", "port", "pcbid", "url", "card", "card2", "pin"):
            if env("GAME_NAV_" + key.upper()):
                d[key] = env("GAME_NAV_" + key.upper())
            if over.get(key):
                d[key] = over[key]
        for key in ("port", "pcbid", "card", "card2"):
            if not d.get(key):
                raise NavError("instance '%s' has no built-in settings: pass --port and --pcbid (and --card) "
                               "or create it with setup_instance.sh" % name)
        self.dir = os.path.abspath(os.path.expanduser(d["dir"]))
        self.port = int(d["port"])
        self.pcbid, self.url, self.card, self.card2, self.pin = d["pcbid"], d["url"], d["card"], d["card2"], d["pin"]
        self.host = over.get("host") or "127.0.0.1"
        self.password = over.get("password") or env("GAME_NAV_PASSWORD") or ""
        self.log = os.path.join(self.dir, "log.txt")
        self.config = os.path.join(self.dir, "mod-config.json")
        tag = "" if name == "main" else "_" + name
        self.run_log = "%s/ddr_run%s.log" % (TMP, tag)
        self.shot_prefix = "%s/ddr%s" % (TMP, tag)
        m = re.match(r".*/Bottles/([^/]+)/drive_c/(.*)", self.dir)
        self.bottle = env("GAME_NAV_BOTTLE") or (m.group(1) if m else "bemani")
        self.exe = ("C:\\" + m.group(2).replace("/", "\\") if m else "Z:" + self.dir.replace("/", "\\")) + "\\spice64.exe"

    def pids(self):
        """This instance's own processes (the game, and CrossOver's launcher
        waiting on it) -- matched on the full path of ITS spice64.exe, never on
        the bare name, so no other instance is ever included."""
        out = subprocess.run(["ps", "axww", "-o", "pid=,command="], capture_output=True).stdout.decode("utf-8", "replace")
        game, helpers = [], []
        want = self.exe.lower()
        for line in out.splitlines():
            pid, _, cmd = line.strip().partition(" ")
            low = cmd.strip().lower().replace("/", "\\")
            if low.startswith(want):
                game.append(int(pid))
            elif re.match(r"(\S*\\)?spice64\.exe(\s|$)", low) and ":" not in low.split()[0]:
                # started by relative path: tell instances apart by working directory
                cwd = subprocess.run(["lsof", "-a", "-p", pid, "-d", "cwd", "-Fn"], capture_output=True).stdout.decode()
                if any(l[1:] and os.path.realpath(l[1:]) == os.path.realpath(self.dir)
                       for l in cwd.splitlines() if l.startswith("n")):
                    game.append(int(pid))
            elif want in low and "crossover" in low.split(" --")[0] and "wine" in low.split(" --")[0]:
                helpers.append(int(pid))
        return game, helpers

    def running(self):
        return bool(self.pids()[0])

    def describe(self):
        return ("instance %s: port %d, pcbid %s, server %s, card %s (2P %s), exe %s"
                % (self.name, self.port, self.pcbid, self.url, self.card, self.card2, self.exe))


# --------------------------------------------------------------------------
# SpiceAPI
# --------------------------------------------------------------------------

class RC4:
    def __init__(self, key):
        self.s, self.a, self.b = list(range(256)), 0, 0
        j = 0
        for i in range(256):
            j = (j + self.s[i] + key[i % len(key)]) % 256
            self.s[i], self.s[j] = self.s[j], self.s[i]

    def crypt(self, data):
        s, a, b, out = self.s, self.a, self.b, bytearray(data)
        for i in range(len(out)):
            a = (a + 1) % 256
            b = (b + s[a]) % 256
            s[a], s[b] = s[b], s[a]
            out[i] ^= s[(s[a] + s[b]) % 256]
        self.a, self.b = a, b
        return bytes(out)


class Spice:
    """One SpiceAPI connection: JSON messages, NUL-terminated, optional RC4."""

    def __init__(self, inst, timeout=10.0):
        self.id = 0
        self.sock = socket.create_connection((inst.host, inst.port), timeout=timeout)
        self.sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        self.cipher = RC4(inst.password.encode()) if inst.password else None
        self.buf = b""

    def call(self, module, function, *params):
        self.id += 1
        msg = json.dumps({"id": self.id, "module": module, "function": function, "params": list(params)}).encode() + b"\0"
        self.sock.sendall(self.cipher.crypt(msg) if self.cipher else msg)
        while b"\0" not in self.buf:
            data = self.sock.recv(1 << 16)
            if not data:
                raise ConnectionError("SpiceAPI closed the connection (wrong --password, or the game exited)")
            self.buf += self.cipher.crypt(data) if self.cipher else data
        raw, _, self.buf = self.buf.partition(b"\0")
        if not raw:
            raise ConnectionError("SpiceAPI rejected the request (wrong --password?)")
        res = json.loads(raw)
        if res.get("errors"):
            raise NavError("SpiceAPI %s.%s: %s" % (module, function, res["errors"]))
        return res.get("data", [])

    def press(self, *names, hold=0.08):
        """Press and release the named buttons together."""
        self.call("buttons", "write", *[[n, 1.0] for n in names])
        time.sleep(hold)
        self.call("buttons", "write_reset", *[[n] for n in names])

    def keypad(self, unit, digits, hold=0.1, gap=0.1):
        for c in digits:
            self.call("keypads", "set", unit, c)
            time.sleep(hold)
            self.call("keypads", "set", unit)
            time.sleep(gap)

    def screenshot(self, path, divide=1, quality=70):
        data = self.call("capture", "get_jpg", 0, quality, divide)
        if len(data) < 4:
            raise NavError("no frame captured yet")
        with open(path, "wb") as f:
            f.write(base64.b64decode(data[3]))


def connect(inst, timeout=10.0):
    """Connect, and refuse a port that belongs to a different instance."""
    api = Spice(inst, timeout)
    info = api.call("info", "launcher")
    args = (info[0] if info else {}).get("args") or [""]
    exe = str(args[0]).replace("/", "\\").lower()
    if inst.host in ("127.0.0.1", "localhost") and re.match(r"[a-z]:\\", exe) and exe != inst.exe.lower():
        raise NavError("port %d is served by %s, not by instance %s" % (inst.port, args[0], inst.name))
    return api


# --------------------------------------------------------------------------
# Log following
# --------------------------------------------------------------------------

SCENE_RE = re.compile(rb"Scene change hook: prev=(-?\d+) .*?next=(\d+) next_name=(\S+)")


class Log:
    """Follow log.txt across truncation / replacement (a new launch)."""

    def __init__(self, inst, from_start=False):
        self.path = inst.log
        self.f, self.pos, self.partial, self.head = None, 0, b"", b""
        self.scene, self.scene_name = None, None
        if not from_start:
            self.poll()  # consumes what is there; leaves `scene` = the current one

    def poll(self):
        """New complete lines since the last poll (raw bytes)."""
        try:
            st = os.stat(self.path)
            if self.f is not None:
                old = os.fstat(self.f.fileno())
                self.f.seek(0)
                if old.st_ino != st.st_ino or st.st_size < self.pos or self.f.read(len(self.head)) != self.head:
                    self.f.close()
                    self.f = None
            if self.f is None:
                self.f = open(self.path, "rb")
                self.pos, self.partial = 0, b""
                self.scene = self.scene_name = None
                self.head = self.f.read(64)
            elif len(self.head) < 64:
                self.f.seek(0)
                self.head = self.f.read(64)
        except OSError:
            return []
        self.f.seek(self.pos)
        data = self.f.read()
        if not data:
            return []
        self.pos += len(data)
        lines = (self.partial + data).split(b"\n")
        self.partial = lines.pop()
        for line in lines:
            m = SCENE_RE.search(line)
            if m:
                self.scene, self.scene_name = int(m.group(2)), m.group(3).decode()
        return lines


class Nav:
    """A running instance: API connection + log follower + waits."""

    def __init__(self, inst, need_api=True):
        self.inst = inst
        if not inst.running() and inst.host in ("127.0.0.1", "localhost"):
            raise NavError("instance %s is not running (launch.sh%s)"
                           % (inst.name, "" if inst.name == "main" else " --instance " + inst.name))
        self.log = Log(inst)
        self.alive_at = time.monotonic()
        self.api = None
        if need_api:
            try:
                self.api = connect(inst)
            except OSError as e:
                raise NavError("SpiceAPI on port %d not answering (%s)" % (inst.port, e))

    def where(self):
        return "scene %s %s" % (self.log.scene, self.log.scene_name)

    def check_alive(self):
        if time.monotonic() - self.alive_at > 1.0:
            if not self.inst.running():
                raise NavError("the game process exited while waiting (last: %s; see %s)" % (self.where(), self.inst.log))
            self.alive_at = time.monotonic()

    def until(self, what, cond, timeout, act=None, every=0.3):
        """Poll the log until cond(lines) is true. `act` is repeated every
        `every` seconds meanwhile (cond is always checked before acting)."""
        end = time.monotonic() + timeout
        next_act = 0.0
        while True:
            got = cond(self.log.poll())
            if got:
                return got
            now = time.monotonic()
            if now >= end:
                raise NavError("timed out after %gs waiting for %s (now at %s)" % (timeout, what, self.where()))
            self.check_alive()
            if act and now >= next_act:
                act()
                next_act = time.monotonic() + every
            else:
                time.sleep(POLL)

    def until_scene(self, scenes, timeout, act=None, every=0.3, what=None):
        """Until one of `scenes` is current or was passed through."""
        def cond(lines):
            for line in lines:
                m = SCENE_RE.search(line)
                if m and int(m.group(2)) in scenes:
                    return True
            return self.log.scene in scenes
        self.until(what or "scene " + "/".join(map(str, sorted(scenes))), cond, timeout, act, every)


def has(pattern):
    rx = re.compile(pattern.encode())
    return lambda lines: any(rx.search(l) for l in lines)


# --------------------------------------------------------------------------
# Flows
# --------------------------------------------------------------------------

def server_up(url):
    m = re.match(r"https?://([^:/]+)(?::(\d+))?", url)
    try:
        socket.create_connection((m.group(1), int(m.group(2) or 80)), timeout=1).close()
        return True
    except OSError:
        return False


def cmd_launch(inst, args):
    timeout = float(take_opt(args, "--timeout") or 240)
    no_wait = take_flag(args, "--no-wait")
    extra = args
    if inst.running():
        nav = Nav(inst, need_api=False)
        say("Game already running (instance %s, %s)." % (inst.name, nav.where()))
        return
    if not os.path.exists(os.path.join(inst.dir, "spice64.exe")):
        raise NavError("no spice64.exe in the %s folder -- setup_instance.sh creates a clone" % inst.name)
    for port in (inst.port, inst.port + 1):
        try:
            socket.create_connection(("127.0.0.1", port), timeout=1).close()
        except OSError:
            continue
        raise NavError("port %d is already in use (the game needs PORT and PORT + 1)" % port)
    if not server_up(inst.url):
        msg = "e-amusement server %s is not answering" % inst.url
        if inst.name == "main":
            say("WARNING: " + msg)
        else:
            raise NavError(msg + " (~/.cache/ddr-battle-rig/server.sh start)")
    # -icmphook is VITAL under Wine/CrossOver: it fakes the AVS ICMP keepalive
    # (Wine cannot create the raw ICMP socket). Without it the network status
    # sticks at CHECKING and PASELI is NOT AVAILABLE -- login/payment impossible.
    # -audiohookdisable is equally vital when non_native_os_support.movie_mode is
    # "fallback" (real DirectShow graphs): spice2x's audio hooks wrap the
    # MMDevice/IAudioClient objects Wine's builtin winmm consumes during quartz's
    # audio-renderer enumeration, crashing the first movie-graph build (stack:
    # winmm<-devenum<-quartz). Game audio is WASAPI and unaffected.
    # -z (not -k) loads the hook DLL EARLY, before the launcher boots ea3: with
    # -k it arrives moments before `ea3_boot` and LayeredFS can miss the game's
    # `startup.arc` open.
    cmd = [WINE, "--bottle", inst.bottle, "--wait-children", inst.exe, "-runas", "user", "-w",
           "-p", inst.pcbid, "-url", inst.url, "-api", str(inst.port)]
    if inst.password:
        cmd += ["-apipass", inst.password]
    cmd += ["-icmphook", "-z", DLL, "-audiohookdisable"]
    if inst.name != "main" and "-toast" not in extra:
        cmd += ["-toast", "off"]  # no "API client connected" boxes over screenshots
    cmd += extra
    start = time.monotonic()
    for attempt in (1, 2):
        child = spawn(inst, cmd)
        say("Launching instance %s (pid %d, port %d, wine output %s)..." % (inst.name, child.pid, inst.port, inst.run_log))
        if no_wait:
            return
        if boot(inst, child, start, timeout):
            # keep the Mac and its display awake for as long as the game runs
            subprocess.Popen(["caffeinate", "-di", "-w", str(inst.pids()[0][0])], stdin=subprocess.DEVNULL,
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
            break
        stop(inst, (signal.SIGKILL,))
        if attempt == 2:
            raise NavError("hung during boot twice (see %s)" % inst.log)
        say("Hung during boot; starting again")
    while True:  # the API is up well before the title; this only confirms it is ours
        try:
            connect(inst, 5)
            break
        except OSError as e:
            if time.monotonic() - start > timeout:
                raise NavError("title reached but SpiceAPI not answering: %s" % e)
            time.sleep(0.2)
    say("Game is at the title/attract screen (%.1fs)." % (time.monotonic() - start))


HUNG_AFTER = 20.0  # seconds without a log line; a normal boot pauses for 5 at most


def spawn(inst, cmd):
    if inst.name != "main" and os.path.exists(inst.log):
        os.replace(inst.log, os.path.join(inst.dir, "log.prev.txt"))
    with open(inst.run_log, "wb") as out:
        return subprocess.Popen(cmd, cwd=inst.dir, stdin=subprocess.DEVNULL, stdout=out,
                                stderr=subprocess.STDOUT, start_new_session=True)


def boot(inst, child, start, timeout):
    """Follow the boot to the title. False = the process hung."""
    log = Log(inst)
    old_head = log.head
    seen_process = fresh = False
    checked = grew = time.monotonic()
    while True:
        now = time.monotonic()
        if log.poll():
            grew = now
        # main's previous log stays in place until the game replaces it
        fresh = fresh or (log.f is not None and log.head != old_head)
        if fresh and log.scene is not None and TITLE <= log.scene <= DEMO:
            return True
        if now - checked > 1.0:
            checked = now
            up = inst.running()
            seen_process = seen_process or up
            if (seen_process and not up) or (not seen_process and child.poll() is not None):
                raise NavError("the game exited during boot (see %s and %s)" % (inst.run_log, inst.log))
        if now - start > timeout:
            raise NavError("no title screen within %gs (last scene: %s)" % (timeout, log.scene_name))
        if fresh and now - grew > HUNG_AFTER:
            return False
        time.sleep(POLL)


def stop(inst, signals):
    # SpiceAPI's control.exit needs an API password, and does no more than
    # TerminateProcess anyway, so the process is signalled directly.
    if not any(inst.pids()):
        say("Instance %s is not running. Nothing to do." % inst.name)
        return
    start = time.monotonic()
    for sig in signals:
        for pid in sum(inst.pids(), []):
            try:
                os.kill(pid, sig)
            except ProcessLookupError:
                pass
        for _ in range(30):
            if not any(inst.pids()):
                say("Instance %s stopped (%.1fs, %s)." % (inst.name, time.monotonic() - start, sig.name))
                return
            time.sleep(0.1)
    raise NavError("instance %s still has processes: %s" % (inst.name, inst.pids()))


def cmd_shutdown(inst, args):
    stop(inst, (signal.SIGTERM, signal.SIGKILL))


def cmd_kill(inst, args):
    stop(inst, (signal.SIGKILL,))


def card_in(nav, cards):
    """Title/attract -> scene 20 (MODE SELECT) with one or two cards in.
    `cards` = [(card id, pin), ...]; index = side."""
    api = nav.api
    scene = nav.log.scene
    if scene is None or scene < TITLE:
        say("Waiting for the title screen...")
        nav.until_scene({TITLE, DEMO}, 120)
    elif scene not in (TITLE, 15, DEMO):
        raise NavError("not at the title/attract screen (at %s) -- restart_inplace.sh gets there" % nav.where())

    say("Inserting card 1...")
    nav.until_scene({41, 42}, 15, act=lambda: api.call("card", "insert", 0, cards[0][0]), every=3.0,
                    what="the card to be read")
    nav.until_scene({42}, 15)
    nav.until_scene({18, ENTRY}, 15, act=lambda: api.press("P1 Start"), every=0.15, what="the language screen to close")

    # From here the game's ENTRYFLOW lines say exactly where each side is.
    pending = {side: "card" for side in range(len(cards))}
    starts = ["P%d Start" % (side + 1) for side in range(len(cards))]
    typed_at = {}
    inserted_at = None

    def step(lines):
        nonlocal inserted_at
        for raw in lines:
            line = raw.decode("ascii", "replace")
            if nav.log.scene == MODE and "setEAPassCardlessStop() P2 stop" in line:
                return True  # MODE SELECT has closed the readers: it takes input now
            if "START SCAN EAMUSEMENTPASS.2" in line and len(cards) > 1 and inserted_at is None:
                say("Inserting card 2...")
                api.call("card", "insert", 1, cards[1][0])
                inserted_at = time.monotonic()
            m = re.search(r"ENTRYFLOW: (\w+)[ .]PLAYER ([12])", line)
            if not m:
                continue
            state, side = m.group(1), int(m.group(2)) - 1
            if side not in pending:
                continue
            if state == "ALREADYEAPASS_INPUTPASSWORD":
                pending[side] = "pin"
            elif state == "ALREADYEAPASS_ACCESS":
                pending[side] = "login"
            elif state in ("CREDIT_EACOIN_CHECKIN_SUCCESS", "CREDIT_READY"):
                pending[side] = "profile"
            elif state == "CREDIT_EACOIN_SELECTMODE":
                pending[side] = "done"
            elif "NEWEAPASS" in state or "REGIST" in state:
                raise NavError("card %s has no profile on this server (ENTRYFLOW %s)" % (cards[side][0], state))
        return False

    def act():
        if nav.log.scene == MODE:
            return
        for side, state in pending.items():
            if state == "pin" and time.monotonic() - typed_at.get(side, 0) > 2.5:
                if side in typed_at:
                    say("PIN %d not taken, typing it again" % (side + 1))
                else:
                    time.sleep(0.3)  # digits typed while the window unfolds are lost
                api.keypad(side, cards[side][1])
                typed_at[side] = time.monotonic()
        ready = [starts[s] for s, st in pending.items() if st == "profile"]
        if ready:
            api.press(*ready)
        elif all(st == "done" for st in pending.values()):
            # alone, the game waits for a second player: a long press goes on
            api.press(*starts, hold=1.1 if len(cards) == 1 else 0.1)

    nav.until_scene({ENTRY}, 15)
    try:
        nav.until("MODE SELECT", step, 45, act=act, every=0.15)
    except NavError as e:
        raise NavError("%s; card-in state: %s" % (e, pending))
    time.sleep(0.4)  # the cards slide in
    say("At MODE SELECT.")


def players(inst, args):
    two = take_flag(args, "--two")
    pin2 = take_opt(args, "--pin2") or inst.pin
    if len(args) not in (0, 2):
        raise NavError("usage: ... [--two [--card2 CARD] [--pin2 PIN]] [<CARD_ID> <PIN>]")
    cards = [(args[0], args[1]) if args else (inst.card, inst.pin)]
    if two:
        cards.append((inst.card2, pin2))
    return cards


def cmd_to_mode_select(inst, args):
    cards = players(inst, args)
    start = time.monotonic()
    card_in(Nav(inst), cards)
    say("Done (%.1fs)." % (time.monotonic() - start))


PLANS = {"premium": 1, "normal": 2, "galaxy": 3}  # Menu Down presses from [Back]


def pay(nav, sides, plan="galaxy"):
    """MODE SELECT -> payment window(s) -> SELECT MUSIC."""
    api = nav.api
    paid = has(r"ENTRYFLOW: CREDIT_EXTENDVALIDATION PLAYER")
    start = ["P%d Start" % (s + 1) for s in range(sides)]
    down = ["P%d Menu Down" % (s + 1) for s in range(sides)]
    say("Paying (%s play with PASELI)..." % plan)
    api.press(*start)
    for _ in range(5):
        time.sleep(0.5)  # the window opens (no log line marks it), cursor on [Back]
        for _ in range(PLANS[plan]):
            api.press(*down)
            time.sleep(0.1)
        api.press(*start)
        try:
            nav.until("the payment", paid, 1.5)
            break
        except NavError:
            pass  # a press fell into a transition: the window is open again, or for the first time
    else:
        raise NavError("the payment was never taken (at %s) -- screenshot.sh shows the screen" % nav.where())
    # paid, each side still has to press Start on "Next"
    nav.until_scene({CAUTION}, 20, act=lambda: api.press(*start), every=0.4)
    say("Paid. Loading song select...")
    nav.until_scene({SONGS}, 60)
    nav.until("the song wheel", has(r"Music UI Prepare"), 15)
    time.sleep(SETTLE)  # shutter opening; input is ignored until it has


SETTLE = 1.0


def cmd_to_song_select(inst, args):
    plan = take_opt(args, "--plan") or "galaxy"
    if plan not in PLANS:
        raise NavError("--plan is one of " + ", ".join(PLANS))
    cards = players(inst, args)
    start = time.monotonic()
    nav = Nav(inst)
    if nav.log.scene != MODE:  # after to_mode_select.sh, only the payment is left
        card_in(nav, cards)
    pay(nav, len(cards), plan)
    shot = "%s_song_select.jpg" % inst.shot_prefix
    nav.api.screenshot(shot)
    say("At song select (%.1fs). Reference screenshot: %s" % (time.monotonic() - start, shot))


def cmd_start_song(inst, args):
    two, playing = take_flag(args, "--two"), take_flag(args, "--playing")
    start = time.monotonic()
    nav = Nav(inst)
    if nav.log.scene != SONGS:
        raise NavError("not at song select (at %s)" % nav.where())
    names = ["P1 Start", "P2 Start"] if two else ["P1 Start"]
    # first press: difficulty panel; second: confirm. Repeated until taken.
    nav.until_scene({26, 27, GAMEPLAY}, 20, act=lambda: nav.api.press(*names), every=0.4,
                    what="the song to be confirmed (is the options overlay open?)")
    nav.until_scene({GAMEPLAY}, 60)
    if playing:
        nav.until("the song to play", has(PLAYING), 60)
    shot = "%s_gameplay.jpg" % inst.shot_prefix
    nav.api.screenshot(shot)
    say("In gameplay%s (%.1fs). Screenshot: %s" % (
        ", song playing" if playing else "; the intro splash is still up", time.monotonic() - start, shot))


PLAYING = r"GamePlayActor::onRec.* game play"


def cmd_open_options(inst, args):
    side = int(args[0]) if args else 0
    nav = Nav(inst)
    if nav.log.scene != SONGS:
        raise NavError("not at song select (at %s)" % nav.where())
    say("Toggling P%d options overlay (keypad 9)..." % (side + 1))
    nav.api.keypad(side, "9", hold=0.12)
    time.sleep(1.0)
    shot = "%s_options.jpg" % inst.shot_prefix
    nav.api.screenshot(shot)
    say("Verification screenshot: " + shot)


def cmd_restart_inplace(inst, args):
    start = time.monotonic()
    nav = Nav(inst)
    if nav.log.scene is None:
        raise NavError("still booting")
    say("Opening the operator menu...")
    nav.until("the operator menu", has(r"ArkTestModeInstance is entered"), 20,
              act=lambda: nav.api.press("Test"), every=3.0)
    time.sleep(0.5)
    # the cursor starts on I/O CHECK; Menu Up wraps to the last item, GAME MODE
    nav.api.press("P1 Menu Up")
    time.sleep(0.2)
    nav.api.press("P1 Start")
    nav.until("GAME MODE to be selected", has(r"ArkTestModeInstance is leaved"), 5)
    say("Soft restart triggered.")
    nav.until_scene({TITLE}, 120)
    say("Game is back at the title/attract screen (%.1fs)." % (time.monotonic() - start))


# --------------------------------------------------------------------------
# Instance setup
# --------------------------------------------------------------------------

def cmd_setup(inst, args):
    if inst.name == "main":
        raise NavError("usage: setup_instance.sh NAME   (NAME = a, b, c or a new name with --port and --pcbid)")
    root = os.path.dirname(inst.dir)
    if os.path.isdir(inst.dir):
        say("Clone exists already.")
    else:
        if not os.path.exists(os.path.join(MAIN_DIR, "spice64.exe")):
            raise NavError("no game at $DDR_WORLD_INSTALL")
        os.makedirs(root, exist_ok=True)
        part = inst.dir + ".partial"
        shutil.rmtree(part, ignore_errors=True)
        say("Cloning (copy-on-write)...")
        # cp -c = clonefile: no data copied, no space used until a file changes
        subprocess.run(["cp", "-cRp", MAIN_DIR, part], check=True)
        os.rename(part, inst.dir)
        set_config(inst, ["fps_unlock.selected=60", 'resolution.output="1280x720"', "mods.smx-hardware=false"])
    if inst.name not in RIG:
        with open(os.path.join(root, "instance.json"), "w") as f:
            json.dump({"port": inst.port, "pcbid": inst.pcbid, "url": inst.url, "card": inst.card,
                       "card2": inst.card2}, f, indent=1)
    say(inst.describe())


def cmd_deploy_dll(inst, args):
    data = take_flag(args, "--data-mods")
    src = args[0] if args else os.path.join(REPO, "target/x86_64-pc-windows-msvc/release", DLL)
    if not os.path.exists(src):
        raise NavError("no DLL at %s (./build.sh with ONLY=dll)" % src)
    if inst.running():
        raise NavError("instance %s is running; shutdown.sh --instance %s first" % (inst.name, inst.name))
    if not os.path.isdir(inst.dir):
        raise NavError("instance %s does not exist (setup_instance.sh %s)" % (inst.name, inst.name))
    dst = os.path.join(inst.dir, DLL)
    shutil.copyfile(src, dst + ".new")
    os.replace(dst + ".new", dst)
    say("%s -> instance %s (built %s, %d bytes)" % (
        DLL, inst.name, time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(os.path.getmtime(src))), os.path.getsize(dst)))
    if data:
        # tracked and new files only: git-ignored art and caches stay behind
        out = subprocess.run(["git", "-C", REPO, "ls-files", "-z", "--cached", "--others", "--exclude-standard", "data_mods"],
                             capture_output=True, check=True).stdout.decode()
        count = 0
        for rel in filter(None, out.split("\0")):
            a, b = os.path.join(REPO, rel), os.path.join(inst.dir, rel)
            if os.path.isfile(a) and not (os.path.isfile(b) and filecmp.cmp(a, b, shallow=False)):
                os.makedirs(os.path.dirname(b), exist_ok=True)
                shutil.copyfile(a, b)
                count += 1
                if count <= 20:
                    say("  " + rel)
        say("%d data_mods file(s) updated" % count)


def set_config(inst, pairs):
    with open(inst.config, encoding="utf-8") as f:
        config = json.load(f)
    for pair in pairs:
        key, eq, text = pair.partition("=")
        parts = key.split(".")
        node = config
        for p in parts[:-1]:
            node = node.get(p) if isinstance(node, dict) else None
            if node is None:
                if not eq:
                    raise NavError("no such key: " + key)
                node = config
                for q in parts[:-1]:
                    node = node.setdefault(q, {})
                break
        if not eq:
            say("%s = %s" % (key, json.dumps(node[parts[-1]]) if parts[-1] in node else "(not set)"))
            continue
        try:
            value = json.loads(text)
        except ValueError:
            value = text
        old = node.get(parts[-1])
        node[parts[-1]] = value
        say("%s: %s -> %s" % (key, json.dumps(old), json.dumps(value)))
    if any("=" in p for p in pairs):
        with open(inst.config + ".new", "w", encoding="utf-8") as f:
            json.dump(config, f, indent=2, ensure_ascii=False)
        os.replace(inst.config + ".new", inst.config)


def cmd_set_config(inst, args):
    force = take_flag(args, "--force")
    if not args:
        raise NavError("usage: set_config.sh key.path=value ...   (key.path alone prints it)")
    if any("=" in a for a in args) and inst.running() and not force:
        raise NavError("instance %s is running: the hook reads the file at boot and may rewrite it "
                       "(--force edits anyway)" % inst.name)
    set_config(inst, args)


# --------------------------------------------------------------------------
# Small commands
# --------------------------------------------------------------------------

def cmd_screenshot(inst, args):
    out = args[0] if args else "%s_screenshot_%s.jpg" % (inst.shot_prefix, time.strftime("%Y%m%d_%H%M%S"))
    connect(inst).screenshot(out)
    say(out)


def cmd_press(inst, args):
    hold = float(take_opt(args, "--hold") or 0.1)
    times = int(take_opt(args, "--times") or 1)
    gap = float(take_opt(args, "--gap") or 0.15)
    keypad = take_opt(args, "--keypad")
    if not args:
        raise NavError('usage: press.sh "P1 Start" [more buttons, pressed together] [--hold S] [--times N] [--gap S]'
                       '   or: press.sh --keypad 0|1 DIGITS')
    api = connect(inst)
    if keypad is not None:
        api.keypad(int(keypad), args[0])
        return
    for i in range(times):
        if i:
            time.sleep(gap)
        api.press(*args, hold=hold)


def cmd_scene(inst, args):
    nav = Nav(inst, need_api=False)
    if nav.log.scene is None:
        raise NavError("no scene logged yet (still booting)")
    say("%d %s" % (nav.log.scene, nav.log.scene_name))


def cmd_wait_scene(inst, args):
    if not args:
        raise NavError("usage: wait_scene.sh SCENE[,SCENE...] [timeout seconds]")
    want = set()
    for s in args[0].split(","):
        if s.upper() in SCENES:
            want.add(SCENES[s.upper()])
        elif s.isdigit():
            want.add(int(s))
        else:
            raise NavError("unknown scene '%s' (a number or one of %s)" % (s, ", ".join(SCENES)))
    nav = Nav(inst, need_api=False)
    hit = []

    def cond(lines):
        for line in lines:
            m = SCENE_RE.search(line)
            if m and int(m.group(2)) in want:
                hit.append("%s %s" % (m.group(2).decode(), m.group(3).decode()))
                return True
        return False
    if nav.log.scene in want:
        hit.append("%d %s" % (nav.log.scene, nav.log.scene_name))
    else:
        nav.until("scene " + args[0], cond, float(args[1]) if len(args) > 1 else 60)
    say(hit[0])


def cmd_wait_log(inst, args):
    since = take_flag(args, "--since-start")
    if not args:
        raise NavError("usage: wait_log.sh REGEX [timeout seconds] [--since-start]")
    rx = re.compile(args[0].encode())
    nav = Nav(inst, need_api=False)
    if since:
        nav.log = Log(inst, from_start=True)
    found = []

    def cond(lines):
        for line in lines:
            if rx.search(line):
                found.append(line.decode("utf-8", "replace").rstrip())
                return True
        return False
    nav.until("a log line matching /%s/" % args[0], cond, float(args[1]) if len(args) > 1 else 60)
    say(found[0])


def cmd_running(inst, args):
    if not inst.running():
        sys.exit(1)


def cmd_env(inst, args):
    """Shell assignments for lib.sh."""
    for k, v in (("INSTANCE", inst.name), ("HOST", inst.host), ("PORT", inst.port), ("PASSWORD", inst.password),
                 ("DDR_DIR", inst.dir), ("PCBID", inst.pcbid), ("SERVER_URL", inst.url), ("CARD", inst.card),
                 ("CARD2", inst.card2), ("SHOT_PREFIX", inst.shot_prefix)):
        say("%s=%s" % (k, shlex.quote(str(v))))
    say("REST_ARGS=(%s)" % " ".join(shlex.quote(a) for a in args))


# --------------------------------------------------------------------------
# Command line
# --------------------------------------------------------------------------

def take_flag(args, name):
    if name in args:
        args.remove(name)
        return True
    return False


def take_opt(args, name):
    if name not in args:
        return None
    i = args.index(name)
    if i + 1 >= len(args):
        raise NavError(name + " needs a value")
    value = args[i + 1]
    del args[i:i + 2]
    return value


COMMANDS = {
    "launch": cmd_launch, "shutdown": cmd_shutdown, "kill": cmd_kill, "env": cmd_env, "running": cmd_running,
    "to_mode_select": cmd_to_mode_select, "screenshot": cmd_screenshot, "press": cmd_press, "scene": cmd_scene,
    "to_song_select": cmd_to_song_select, "start_song": cmd_start_song, "open_options": cmd_open_options,
    "restart_inplace": cmd_restart_inplace, "setup": cmd_setup, "deploy_dll": cmd_deploy_dll,
    "set_config": cmd_set_config, "wait_scene": cmd_wait_scene, "wait_log": cmd_wait_log,
}
# These change or stop something: without a chosen instance they refuse,
# rather than defaulting to the normal install.
EXPLICIT = {"kill", "deploy_dll", "set_config"}


def main(argv):
    name, args = argv[0], argv[1:]
    over = {}
    for key in ("host", "port", "password", "dir", "pcbid", "url", "card", "card2", "pin"):
        value = take_opt(args, "--" + key)
        if value is not None:
            over[key] = value
    chosen = take_opt(args, "--instance") or os.environ.get("GAME_NAV_INSTANCE")
    if name == "setup" and args:
        chosen = args.pop(0)
    if name in EXPLICIT and not chosen:
        raise NavError("choose the instance: --instance a|b|main (or GAME_NAV_INSTANCE)")
    COMMANDS[name](Instance(chosen or "main", over), args)


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except (NavError, OSError, ValueError) as e:
        print("ERROR: %s" % e, file=sys.stderr)
        sys.exit(1)
    except KeyboardInterrupt:
        sys.exit(130)
