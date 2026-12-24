"""Films the birds of `volee demo`, and their film of the night, in octants: birds.py VOLEE HOME OUT.gif

VHS draws its terminal with a font, and no font it takes has the octants. Here tmux holds the
screen of the real program, and each cell is drawn as a terminal that knows octants does: eight
square pixels. Run by render.sh, with `uv run --python 3.14 --with pillow` (Python 3.14 knows the
names of the octants) and ffmpeg.
"""
import re
import subprocess
import sys
import time
import unicodedata

from PIL import Image, ImageDraw, ImageFont

COLS, ROWS, PIXEL, RATE = 140, 40, 4, 6
WIDE, HIGH = 2 * PIXEL, 4 * PIXEL
INK, GROUND = (205, 214, 244), (17, 17, 27)
FONT = "JetBrainsMono Nerd Font"
# What each character that is not a letter fills of its eight pixels, two by two from the top.
SHAPES = {"▀": 0b1111, "▄": 0b11110000, "█": 255, "▌": 0b1010101, "▐": 0b10101010,
          "🮂": 0b11, "▂": 0b11000000, "▘": 0b101, "▝": 0b1010, "▖": 0b1010000, "▗": 0b10100000,
          "▞": 0b1011010, "▚": 0b10100101, "▛": 0b1011111, "▜": 0b10101111, "▙": 0b11110101,
          "▟": 0b11111010, "𜺨": 1, "𜺫": 2, "🯦": 0b10100, "🯧": 0b101000, "𜺣": 0b1000000,
          "𜺠": 0b10000000, "🮅": 0b111111, "▆": 0b11111100}


def shape(char):
    """The pixels of a block character, as bits, or None for text."""
    if char in SHAPES:
        return SHAPES[char]
    name = unicodedata.name(char, "")
    if name.startswith("BLOCK OCTANT-"):
        return sum(1 << (int(n) - 1) for n in name.partition("-")[2])
    return None


def cells(screen):
    """Each character of a captured screen, with its place and its two colors."""
    ink, ground = INK, GROUND  # tmux says a color once, whatever the line.
    for y, line in enumerate(screen.split("\n")[:ROWS]):
        x = 0
        for codes, char in re.findall(r"\x1b\[([0-9;]*)m|([^\x1b])", line):
            if char:
                yield x, y, char, ink, ground
                x += 1
                continue
            numbers = [int(n or 0) for n in codes.split(";")]
            while numbers:
                n = numbers.pop(0)
                if n in (38, 48) and numbers[:1] == [2]:
                    color, numbers = tuple(numbers[1:4]), numbers[4:]
                    ink, ground = (color, ground) if n == 38 else (ink, color)
                elif n in (0, 39, 49):
                    ink = INK if n != 49 else ink
                    ground = GROUND if n != 39 else ground


def draw(screen, font):
    image = Image.new("RGB", (COLS * WIDE, ROWS * HIGH), GROUND)
    pen = ImageDraw.Draw(image)
    for x, y, char, ink, ground in cells(screen):
        left, top = x * WIDE, y * HIGH
        pen.rectangle((left, top, left + WIDE - 1, top + HIGH - 1), fill=ground)
        filled = shape(char)
        if filled is None:
            pen.text((left + WIDE / 2, top + HIGH / 2), char, font=font, fill=ink, anchor="mm")
            continue
        for n in range(8):
            if filled >> n & 1:
                a, b = left + n % 2 * PIXEL, top + n // 2 * PIXEL
                pen.rectangle((a, b, a + PIXEL - 1, b + PIXEL - 1), fill=ink)
    return image


def main(volee, home, out):
    found = subprocess.run(["fc-match", "-f", "%{file}", FONT], capture_output=True, text=True, check=True)
    font = ImageFont.truetype(found.stdout, 13)

    def tmux(*args):
        return subprocess.run(["tmux", "-S", home + "/tmux", *args], capture_output=True, text=True, check=True).stdout

    program = ("exec env -u TMUX -u TMUX_PANE HOME={0} VOLEE_CONFIG_DIR={0}/config VOLEE_STATE_DIR={0}/state "
               "COLORTERM=truecolor TERM_PROGRAM=ghostty TERM_PROGRAM_VERSION=1.3.0 {1} demo")
    tmux("-f", "/dev/null", "new-session", "-d", "-x", str(COLS), "-y", str(ROWS), program.format(home, volee))
    frames = []
    try:
        tmux("set", "-g", "status", "off")
        time.sleep(3)
        tmux("send-keys", "b")
        time.sleep(0.5)
        start = time.monotonic()
        for n in range(39 * RATE):
            if n == 5 * RATE:
                tmux("send-keys", "r")
            frames.append(tmux("capture-pane", "-epN"))
            time.sleep(max(0, start + (n + 1) / RATE - time.monotonic()))
    finally:
        tmux("kill-server")
    encoder = subprocess.Popen(
        ["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
         "-s", "{}x{}".format(COLS * WIDE, ROWS * HIGH), "-r", str(RATE), "-i", "-", "-filter_complex",
         "split[a][b];[a]palettegen=max_colors=128:stats_mode=full[p];"
         "[b][p]paletteuse=dither=none:diff_mode=rectangle", out], stdin=subprocess.PIPE)
    for screen in frames:
        encoder.stdin.write(draw(screen, font).tobytes())
    encoder.stdin.close()
    sys.exit(encoder.wait())


if __name__ == "__main__":
    main(*sys.argv[1:])
