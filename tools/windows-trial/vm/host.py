"""Trial only: the Linux side of the virtual machine. Takes a picture of its screen every 20 seconds and presses keys a
person would press on the keyboard (Win+L, the sign-in password), when the check inside asks with a file.

usage: host.py CTL_DIR SHARE_DIR MINUTES   (ends when SHARE_DIR/out/done.txt is there: 0, or the time is over: 1,
or the Windows setup shows the same picture for 5 minutes: 2)
A request is SHARE_DIR/ask/NAME.txt with lines "key meta_l l" or "type text"; it is renamed to NAME.ok when done.
"""
import json
import pathlib
import socket
import sys
import time

ctl, share, minutes = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), float(sys.argv[3])


def qmp(command, **arguments):
    with socket.socket(socket.AF_UNIX) as s:
        s.settimeout(20)
        s.connect(str(ctl / "qmp.sock"))
        f = s.makefile("rw")
        f.readline()
        for message in ({"execute": "qmp_capabilities"}, {"execute": command, "arguments": arguments}):
            f.write(json.dumps(message) + "\n")
            f.flush()
            while True:
                answer = json.loads(f.readline())
                if "return" in answer:
                    break
                if "error" in answer:
                    raise RuntimeError(answer["error"])


def press(*names):
    qmp("send-key", keys=[{"type": "qcode", "data": n} for n in names])
    time.sleep(0.15)


def type_text(text):
    for c in text:
        if c.isalpha() and c.isupper():
            press("shift", c.lower())
        elif c.isalnum():
            press(c)
        else:
            press({"-": "minus", " ": "spc", ".": "dot"}[c])


def answer_requests():
    for ask in sorted((share / "ask").glob("*.txt")):
        for line in ask.read_text(encoding="utf-8-sig").splitlines():
            word, _, rest = line.strip().partition(" ")
            print("asked:", word, rest if word == "key" else "", flush=True)
            if word == "key":
                press(*rest.split())
            elif word == "type":
                type_text(rest)
            elif word == "wait":
                time.sleep(float(rest))
        ask.rename(ask.with_suffix(".ok"))


end, shot = time.time() + minutes * 60, 0.0
last, changed = b"", time.time()
while time.time() < end:
    if (share / "out" / "done.txt").exists():
        print("the check in the virtual machine is over")
        sys.exit(0)
    try:
        answer_requests()
        if time.time() - shot > 20:
            shot = time.time()
            name = f"{time.strftime('%H%M%S')}.png"
            qmp("screendump", filename=f"/ctl/screens/{name}", format="png")
            time.sleep(1)
            picture = (ctl / "screens" / name).read_bytes()
            if picture != last:
                last, changed = picture, time.time()
            elif not (share / "out" / "installed.txt").exists() and time.time() - changed > 300:
                print("the Windows setup stands still")
                sys.exit(2)
    except (OSError, RuntimeError, ValueError) as e:
        print("not ready:", e, flush=True)
        time.sleep(15)
    time.sleep(1)
print("the time is over")
sys.exit(1)
