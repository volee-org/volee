"""Minimal Rex control and data connections (stdlib only). Probe code, not production.

Target pane: RS (session:<uuid>) and RB (block:<uuid>). The session label must
start with "rc-test-": the probes refuse to touch anything else.
"""
import base64, json, os, socket, struct, subprocess, tempfile, time

# Where the probes write what they capture: never inside the repository.
OUT = os.environ.get("OUT", tempfile.gettempdir())
SOCK = os.path.expanduser("~/Library/Application Support/rex/server.sock")
ENV = {k: v for k, v in os.environ.items() if k not in ("REX_BLOCK", "REX_SESSION")}


class WS:
    def __init__(self, path, protocol):
        self.s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.s.connect(SOCK)
        key = base64.b64encode(os.urandom(16)).decode()
        self.s.sendall((f"GET {path} HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\n"
                        f"Connection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n"
                        f"Sec-WebSocket-Protocol: {protocol}\r\n\r\n").encode())
        self.buf = b""
        while b"\r\n\r\n" not in self.buf:
            self.buf += self.s.recv(65536)
        head, self.buf = self.buf.split(b"\r\n\r\n", 1)
        if b"101" not in head.split(b"\r\n")[0]:
            raise RuntimeError(head.decode())

    def send(self, data, opcode=1):
        mask = os.urandom(4)
        n = len(data)
        head = bytes([0x80 | opcode])
        if n < 126:
            head += bytes([0x80 | n])
        elif n < 65536:
            head += bytes([0x80 | 126]) + struct.pack(">H", n)
        else:
            head += bytes([0x80 | 127]) + struct.pack(">Q", n)
        key = (mask * (n // 4 + 1))[:n]
        body = (int.from_bytes(data, "big") ^ int.from_bytes(key, "big")).to_bytes(n, "big") if n else b""
        self.s.sendall(head + mask + body)

    def _need(self, n):
        while len(self.buf) < n:
            chunk = self.s.recv(1 << 20)
            if not chunk:
                raise EOFError("closed")
            self.buf += chunk

    def recv(self):
        """One whole message: (opcode, payload). Pings are answered."""
        out, first = b"", None
        while True:
            self._need(2)
            b0, b1 = self.buf[0], self.buf[1]
            n, off = b1 & 0x7F, 2
            if n == 126:
                self._need(4); n, off = struct.unpack(">H", self.buf[2:4])[0], 4
            elif n == 127:
                self._need(10); n, off = struct.unpack(">Q", self.buf[2:10])[0], 10
            self._need(off + n)
            payload, self.buf = self.buf[off:off + n], self.buf[off + n:]
            op = b0 & 0x0F
            if op == 9:
                self.send(payload, 10)
                return 9, b""  # or a silent stream would block here for good
            if op == 8:
                raise EOFError("close %d %s" % (struct.unpack(">H", payload[:2])[0], payload[2:]))
            if op != 0:
                first = op
            out += payload
            if b0 & 0x80:
                return first, out

    def close(self):
        try:
            self.send(struct.pack(">H", 1000), 8)
            self.s.close()
        except OSError:
            pass


class Control:
    def __init__(self):
        self.ws = WS("/api/control", "rex.control.v1")
        self.ws.send(json.dumps({"type": "hello", "api_revision": 19,
                                 "client": {"kind": "other", "name": "volee-probe"}}).encode())
        self.welcome = json.loads(self.ws.recv()[1])  # the server speaks first
        self.n = 0
        self.events = []
        self.rs, self.rb = os.environ["RS"], os.environ["RB"]

    def call(self, method, payload=None):
        self.n += 1
        rid = str(self.n)
        msg = {"type": "request", "id": rid, "method": method}
        if payload is not None:
            msg["payload"] = payload
        self.ws.send(json.dumps(msg).encode())
        while True:
            op, raw = self.ws.recv()
            if op != 1:
                continue
            m = json.loads(raw)
            if m["type"] == "response" and m["id"] == rid:
                if m.get("error"):
                    raise RuntimeError(f"{method}: {m['error']}")
                return m.get("payload")
            if m["type"] == "event":
                self.events.append((time.perf_counter(), m["payload"]))

    def attach(self):
        view = self.call("session.attach", {"session_id": self.rs})["view"]
        if not view.get("label", "").startswith("rc-test-"):
            raise SystemExit("refusing: not a test session: %r" % view.get("label"))
        return view

    def block(self, method, **args):
        p = {"session_id": self.rs, "block_id": self.rb}
        if args:
            p["args"] = args
        return self.call("com.superlogical.terminal." + method, p)

    def screen(self):
        return self.block("format", format="vt", extra_cursor=True)["content"]

    def text(self):
        return self.block("format", format="text")["content"]

    def write(self, data):
        return self.block("write", data=data)

    def event(self, kind, payload):
        return self.call("block.event", {"session_id": self.rs, "block_id": self.rb,
                                         "event": {"type": kind, "payload": payload}})

    def status(self):
        r = self.block("program_status")
        return r

    def data(self):
        """Open the terminal byte stream. Returns (ws, nonce)."""
        t = self.call("data.connect", {"session_id": self.rs, "block_id": self.rb,
                                       "data_ref_id": "terminal", "subprotocol": "rex.data.terminal.v1"})["ticket"]
        ws = WS("/api/data", "rex.data.terminal.v1")
        ws.send(b"\x01" + base64.urlsafe_b64decode(t + "=" * (-len(t) % 4)), 2)
        _, w = ws.recv()
        if w[0] != 0x81:
            raise RuntimeError("rejected %r" % w)
        return ws, struct.unpack("<Q", w[24:32])[0]


def rex(*args, **kw):
    return subprocess.run(["rex", *args], env=ENV, capture_output=True, check=True, **kw).stdout


def pct(values, p):
    v = sorted(values)
    return v[min(len(v) - 1, int(round(p / 100 * (len(v) - 1))))]


def stats(ms):
    return "p50 %.2f ms, p95 %.2f ms, max %.2f ms (n=%d)" % (pct(ms, 50), pct(ms, 95), max(ms), len(ms))
