"""tmux: screen reads, keys, control mode, with a real Claude Code.

Runs on a private server (tmux -L volee-live-test) with a clean environment,
and kills that server at the end. Usage: tmux_probe.py <directory of a trusted repo>
"""
import os, random, re, resource, select, subprocess, sys, tempfile, time

OUT = os.environ.get("OUT", tempfile.gettempdir())
SOCK = "volee-live-test"
NAME = "rc-test-volee-live"
CWD = sys.argv[1]
ENV = {k: os.environ[k] for k in ("HOME", "PATH", "USER", "SHELL") if k in os.environ}
ENV.update(TERM="xterm-256color", LANG="en_US.UTF-8")
T = ["tmux", "-L", SOCK, "-f", "/dev/null"]


def tmux(*a, **kw):
    return subprocess.run(T + list(a), env=ENV, capture_output=True, check=True, **kw).stdout


def pct(v, p):
    v = sorted(v)
    return v[min(len(v) - 1, int(round(p / 100 * (len(v) - 1))))]


def stats(ms):
    return "p50 %.2f ms, p95 %.2f ms, max %.2f ms (n=%d)" % (pct(ms, 50), pct(ms, 95), max(ms), len(ms))


class Control:
    """One `tmux -C` client: commands in, replies and %output out."""

    def __init__(self):
        self.p = subprocess.Popen(T + ["-C", "attach", "-f", "ignore-size", "-t", NAME], env=ENV,
                                  stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0)
        self.buf, self.outputs, self.bytes = b"", 0, 0
        self.reply()  # the attach itself

    def line(self, timeout=5):
        while b"\n" not in self.buf:
            if not select.select([self.p.stdout], [], [], timeout)[0]:
                return None
            d = os.read(self.p.stdout.fileno(), 1 << 16)
            if not d:
                raise EOFError
            self.buf += d
        line, self.buf = self.buf.split(b"\n", 1)
        if line.startswith(b"%output "):
            self.outputs += 1
            self.bytes += len(line)
        return line

    def reply(self):
        body, inside = [], False
        while True:
            line = self.line()
            if line is None:
                raise TimeoutError
            if line.startswith(b"%begin "):
                inside = True
            elif line.startswith(b"%end ") or line.startswith(b"%error "):
                if inside:
                    return b"\n".join(body)
            elif inside:
                body.append(line)

    def cmd(self, c):
        self.p.stdin.write(c.encode() + b"\n")
        return self.reply()

    def drain(self, seconds=0.0):
        end = time.perf_counter() + seconds
        while True:
            left = max(0, end - time.perf_counter())
            if self.line(left) is None:
                return

    def wait_output(self, mark, timeout=2):
        while self.outputs <= mark:
            line = self.line(timeout)
            if line is None:
                raise TimeoutError("no %output")

    def close(self):
        self.p.stdin.close()
        self.p.wait(5)


def screen():
    return tmux("capture-pane", "-p", "-t", NAME).decode()


def settle(quiet=0.6, limit=40):
    last, t, end = None, time.time(), time.time() + limit
    while time.time() < end:
        s = screen()
        if s != last:
            last, t = s, time.time()
        elif time.time() - t >= quiet:
            break
        time.sleep(0.1)
    return last


def box():
    lines = settle(0.4, 8).rstrip("\n").split("\n")
    rules = [i for i, l in enumerate(lines) if l.startswith("────")]
    lo = rules[-2] if len(rules) >= 2 else max(0, len(lines) - 8)
    return "\n".join("    | " + l.rstrip()[:110] for l in lines[lo + 1:] if l.strip() and not l.startswith("────")
                     and "ctx |" not in l and "] beta on" not in l)


def show(label):
    print(f"--- {label}\n{box()}")


def key(*k):
    tmux("send-keys", "-t", NAME, *k)


def text(s):
    tmux("send-keys", "-t", NAME, "-l", "--", s)


try:
    tmux("new-session", "-d", "-s", NAME, "-x", "200", "-y", "50", "-c", CWD, "claude", "--model", "haiku")
    time.sleep(3)
    settle(1.5)
    print(tmux("-V").decode().strip())
    text("Run the bash command `ls -la` then answer with a 3x3 markdown table and one line with emoji and CJK (🚀 漢字 ✅).")
    time.sleep(0.3); key("Enter"); time.sleep(2); settle(2.0)
    print(screen())
    vt = tmux("capture-pane", "-p", "-e", "-t", NAME)
    open(os.path.join(OUT, "tmux-frame.vt"), "wb").write(vt)
    print("capture -e bytes", len(vt), "lines", vt.count(b"\n"), "truecolor", vt.count(b"38;2;"), "indexed", vt.count(b"38;5;"))
    FMT = "#{cursor_x} #{cursor_y} flag=#{cursor_flag} shape=#{cursor_shape} alternate=#{alternate_on} #{pane_width}x#{pane_height} history=#{history_size}"
    print("cursor:", tmux("display-message", "-p", "-t", NAME, FMT).decode().strip())
    print("options:", tmux("show-options", "-g", "extended-keys").decode().strip(),
          tmux("show-options", "-g", "default-terminal").decode().strip())

    print("\n== cost of one read")
    for label, args in [("process: capture-pane -p -e", ["capture-pane", "-p", "-e", "-t", NAME]),
                        ("process: capture + cursor", ["capture-pane", "-p", "-e", "-t", NAME, ";",
                                                      "display-message", "-p", "-t", NAME, "#{cursor_x} #{cursor_y}"])]:
        ms = []
        for _ in range(200):
            t = time.perf_counter(); tmux(*args); ms.append((time.perf_counter() - t) * 1000)
        print(f"{label:34} {stats(ms)}")
    c = Control()
    ms = []
    for _ in range(200):
        t = time.perf_counter(); c.cmd(f"capture-pane -p -e -t {NAME}"); ms.append((time.perf_counter() - t) * 1000)
    print(f"{'control mode: capture-pane -p -e':34} {stats(ms)}")
    print("pane with a control client attached:", tmux("display-message", "-p", "-t", NAME, "#{pane_width}x#{pane_height}").decode().strip())

    print("\n== idle stream")
    c.drain(1); n = c.outputs; c.drain(20)
    print(f"%output lines in 20 idle seconds: {c.outputs - n}")

    print("\n== keys")
    show("start")
    text("alpha beta"); show("send-keys -l 'alpha beta'")
    key("BSpace"); show("BSpace")
    key("Left", "Left", "Left"); text("X"); show("Left x3, X")
    key("Right", "Right", "Right"); text("Y"); show("Right x3, Y")
    key("Up"); show("Up"); key("Down"); show("Down")
    key("Escape"); show("Escape (vim NORMAL expected)")
    text("i"); show("i")
    key("C-c"); show("C-c"); time.sleep(1.5)
    text("/hel"); key("Tab"); show("/hel Tab"); key("C-c"); time.sleep(1.5)
    for _ in range(4):
        key("BTab"); show("BTab (shift+tab)")
    text("one"); key("S-Enter"); text("two"); show("one S-Enter two (extended-keys off)")
    key("C-c"); time.sleep(1.5)
    tmux("set-option", "-s", "extended-keys", "on")
    text("one"); key("S-Enter"); text("two"); show("one S-Enter two (extended-keys on, set after claude started)")
    settle(1); key("C-c"); time.sleep(1.5)
    subprocess.run(T + ["load-buffer", "-b", "volee", "-"], env=ENV, input=b"line one\nline two\nline three", check=True)
    tmux("paste-buffer", "-p", "-d", "-b", "volee", "-t", NAME); show("load-buffer + paste-buffer -p, 3 lines")
    key("C-c"); time.sleep(1.5)

    print("\n== key to screen (idle input box)")
    def box_line(s):
        return [l for l in s.split("\n") if l.startswith("❯")][-1].rstrip()

    def run(label, send, read, wait=False, hz=None, n=60):
        ms = []
        for i in range(n):
            bs = i % 2
            time.sleep(random.uniform(0.15, 0.3))
            before = box_line(read())
            c.drain()
            t = tick = time.perf_counter()
            send(bs)
            while True:
                if wait:
                    c.wait_output(mark[0])
                if hz:
                    tick += 1 / hz
                    time.sleep(max(0, tick - time.perf_counter()))
                if box_line(read()) != before:
                    break
                if time.perf_counter() - t > 3:
                    raise SystemExit(f"{label}: nothing after 3 s")
            ms.append((time.perf_counter() - t) * 1000)
        print(f"{label:46} {stats(ms)}")

    cread = lambda: c.cmd(f"capture-pane -p -t {NAME}").decode()
    psend = lambda bs: key("BSpace") if bs else text("a")

    mark = [0]

    def csend(bs):
        mark[0] = c.outputs
        c.cmd(f"send-keys -t {NAME} BSpace" if bs else f"send-keys -t {NAME} -l a")

    run("process per call: send-keys + capture-pane", psend, screen)

    run("control mode: send, capture on %output", csend, cread, wait=True)
    for hz in (10, 30):
        run(f"control mode: send, poll at {hz} Hz", csend, cread, hz=hz)

    print("\n== CPU, 30 s each (one core = 100 %)")
    server = int(tmux("display-message", "-p", "#{pid}"))

    def cpu(pid):
        secs = 0.0
        for part in subprocess.check_output(["ps", "-o", "time=", "-p", str(pid)]).decode().strip().split(":"):
            secs = secs * 60 + float(part)
        return secs

    def mine():
        a, b = resource.getrusage(resource.RUSAGE_SELF), resource.getrusage(resource.RUSAGE_CHILDREN)
        return a.ru_utime + a.ru_stime + b.ru_utime + b.ru_stime

    for label, read, hz in [("no polling", None, 0), ("control mode at 10 Hz", cread, 10), ("control mode at 30 Hz", cread, 30),
                            ("process per call at 10 Hz", screen, 10), ("process per call at 30 Hz", screen, 30)]:
        s0, m0, t0, tick = cpu(server), mine(), time.perf_counter(), time.perf_counter()
        while time.perf_counter() - t0 < 30:
            if read:
                read(); c.drain(); tick += 1 / hz
                time.sleep(max(0, tick - time.perf_counter()))
            else:
                c.drain(1)
        w = time.perf_counter() - t0
        print(f"{label:30} client {100 * (mine() - m0) / w:5.2f} % | tmux server {100 * (cpu(server) - s0) / w:5.2f} %")

    print("\n== stream while answering")
    c.drain(1); n, b = c.outputs, c.bytes
    text("Write a 300 word story about a lighthouse, in English."); key("Enter")
    t0 = time.time(); c.drain(12)
    print(f"%output: {c.outputs - n} lines, {c.bytes - b} bytes (escaped) in 12 s")
    print("sample:", tmux("capture-pane", "-p", "-t", NAME).decode().strip().split("\n")[-1])

    print("\n== smaller client, gone pane")
    c.close()
    tmux("kill-session", "-t", NAME)
    r = subprocess.run(T + ["capture-pane", "-p", "-t", NAME], env=ENV, capture_output=True)
    print("capture after kill-session:", r.returncode, r.stderr.decode().strip())

    print("\n== Shift+Enter with extended-keys on before claude starts")
    tmux("new-session", "-d", "-s", "rc-test-keep", "sleep", "600")
    tmux("set-option", "-s", "extended-keys", "on")
    tmux("new-session", "-d", "-s", NAME, "-x", "200", "-y", "50", "-c", CWD, "claude", "--model", "haiku")
    time.sleep(3); settle(1.5)
    text("one"); key("S-Enter"); text("two"); show("one S-Enter two")
    tmux("send-keys", "-t", NAME, "-H", "1b", "5b", "31", "33", "3b", "32", "75"); text("three"); show("then CSI 13;2u sent as bytes (-H), three")
finally:
    subprocess.run(T + ["kill-server"], env=ENV, capture_output=True)
