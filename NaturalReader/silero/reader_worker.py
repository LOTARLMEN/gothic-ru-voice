"""Local Silero worker for NaturalReader. No text or audio is written to disk."""
import ctypes as c
from ctypes import wintypes as w
from pathlib import Path
import mmap
import os
import queue
import re
import struct
import sys
import threading
import time
from pronunciation import mark_stress

ROOT = Path(__file__).resolve().parent
(ROOT / "temp").mkdir(exist_ok=True)
os.environ["TEMP"] = os.environ["TMP"] = str(ROOT / "temp")
os.environ["TORCH_HOME"] = str(ROOT / "torch")
kernel = c.WinDLL("kernel32")
kernel.OpenProcess.restype = w.HANDLE
kernel.WaitForSingleObject.argtypes = [w.HANDLE, w.DWORD]
kernel.CloseHandle.argtypes = [w.HANDLE]
winmm = c.WinDLL("winmm")
RATE = 24000


def adjust_tempo(samples, rate):
    """Time-scale mono 24 kHz speech by waveform similarity overlap-add."""
    import numpy as np
    rate = max(-10, min(10, rate))
    if not rate or len(samples) < 1440:
        return samples
    speed = 1 + rate * (0.10 if rate > 0 else 0.04)
    size = round(len(samples) / speed)
    # 20 ms frames with 10 ms overlap. Match adjacent waveforms near the
    # desired position, keeping the input clock independent of match offsets.
    hop, radius = 240, 216
    source = np.pad(samples, (0, 4 * hop))
    result = np.empty(size + hop * 2, dtype=np.float32)
    result[:2*hop] = source[:2*hop]
    fade = np.linspace(0, 1, hop, dtype=np.float32)
    for pos in range(hop, size, hop):
        middle = round(pos * speed)
        lo = max(0, middle - radius)
        region = source[lo:middle + radius + hop]
        tail = result[pos:pos + hop]
        # Minimize squared error in the overlap, including silent boundaries.
        energy = np.empty(len(region) + 1, dtype=np.float64)
        energy[0] = 0
        np.cumsum(region * region, dtype=np.float64, out=energy[1:])
        cost = energy[hop:] - energy[:-hop] - 2 * np.correlate(region, tail, 'valid')
        start = lo + int(cost.argmin())
        tail += fade * (source[start:start + hop] - tail)
        result[pos + hop:pos + 2*hop] = source[start + hop:start + 2*hop]
    return result[:size]


def log(message):
    try:
        with (ROOT / "reader_worker.log").open("a", encoding="utf-8") as file:
            print(time.strftime("%Y-%m-%d %H:%M:%S"), message, file=file)
    except OSError:
        pass


class Header(c.Structure):
    _fields_ = [("data", c.c_char_p), ("size", w.DWORD), ("recorded", w.DWORD),
                ("user", c.c_size_t), ("flags", w.DWORD), ("loops", w.DWORD),
                ("next", c.c_void_p), ("reserved", c.c_size_t)]


class Output:
    def __init__(self):
        self.handle = w.HANDLE()
        self.buffers = []
        fmt = struct.pack("<HHIIHHH", 1, 1, RATE, RATE*2, 2, 16, 0)
        if winmm.waveOutOpen(c.byref(self.handle), -1, fmt, 0, 0, 0):
            raise OSError("waveOutOpen")

    def send(self, raw):
        h = Header(raw, len(raw))
        if winmm.waveOutPrepareHeader(self.handle, c.byref(h), c.sizeof(h)):
            raise OSError("waveOutPrepareHeader")
        self.buffers.append(h)  # retains bytes until the audio device releases them
        if winmm.waveOutWrite(self.handle, c.byref(h), c.sizeof(h)):
            raise OSError("waveOutWrite")

    def reap(self):
        while self.buffers and self.buffers[0].flags & 1:
            h = self.buffers.pop(0)
            winmm.waveOutUnprepareHeader(self.handle, c.byref(h), c.sizeof(h))

    def close(self):
        winmm.waveOutReset(self.handle)
        for h in self.buffers:
            winmm.waveOutUnprepareHeader(self.handle, c.byref(h), c.sizeof(h))
        self.buffers.clear()
        winmm.waveOutClose(self.handle)


def chunks(text):
    for line in re.split(r"(?<=[.!?…])\s+|[\r\n]+", text):
        line = " ".join(line.split())
        while line:
            limit = 160
            end = len(line)
            if end > limit:
                end = line.rfind(" ", 0, limit)
                if end < 1:
                    end = limit
            part, line = line[:end], line[end:].lstrip()
            if re.search(r"[а-яёa-z0-9]", part, re.I):
                yield part


def generate(mem, audio, quit_event):
    started = time.monotonic()
    try:
        import torch
        torch.set_num_threads(4)
        torch.set_num_interop_threads(1)
        model = torch.package.PackageImporter((ROOT / "v5_ru.pt").open("rb")).load_pickle("tts_models", "model")

        @torch.inference_mode()
        def render(part, voice, rate, volume):
            signal = model.apply_tts(text=part, speaker=voice, sample_rate=RATE)
            samples = adjust_tempo(signal.numpy(), rate)
            return (samples.clip(-1, 1) * (32767 * volume / 100)).astype("<i2").tobytes()

        render("Добрый вечер.", "aidar", 0, 100)
        log(f"ready {time.monotonic()-started:.2f}s")
        struct.pack_into("<i", mem, 8, 1)
        seen = 0
        while not quit_event.wait(.015):
            seq, _, _, _, index, rate, volume, length = struct.unpack_from("<8i", mem)
            if seq == seen or seq & 1:
                continue
            seen = seq
            if index not in (4, 5) or not 0 < length <= 262144:
                continue
            text = mem[32:32+length*2].decode("utf-16-le", errors="replace")

            def current():
                return not quit_event.is_set() and struct.unpack_from("<i", mem)[0] == seq

            def submit(data):
                while current():
                    try:
                        audio.put((seq, data), timeout=.04)
                        return
                    except queue.Full:
                        pass

            try:
                text = mark_stress(text)
            except (OSError, ValueError):
                log("dictionary unavailable or invalid")
            voice = ("aidar", "eugene")[index-4]
            count = 0
            for part in chunks(text):
                if not current():
                    break
                try:
                    raw = render(part, voice, rate, volume)
                except Exception as exc:
                    log(f"synthesis failed {type(exc).__name__}")
                    continue
                if raw:
                    submit(raw)
                    count += 1
            submit(None if count else False)
    except Exception as exc:
        log(f"worker failed {type(exc).__name__}")
        struct.pack_into("<i", mem, 8, -1)


def main(name, pid):
    parent = kernel.OpenProcess(0x100000, False, int(pid))
    if not parent:
        return
    mem = mmap.mmap(-1, 524320, tagname=name)
    audio = queue.Queue(2)
    quit_event = threading.Event()
    worker = threading.Thread(target=generate, args=(mem, audio, quit_event), daemon=True)
    worker.start()
    output = None
    active = 0
    ending = False
    try:
        while kernel.WaitForSingleObject(parent, 15) == 258:
            seq, done, ready, _, cmd = struct.unpack_from("<5i", mem)
            if ready < 0 or (not seq & 1 and cmd == -2):
                break
            if active != seq:
                if output:
                    output.close()
                    output = None
                active, ending = seq, False
            if output:
                output.reap()
            if ending and (not output or not output.buffers):
                if output:
                    output.close()
                    output = None
                struct.pack_into("<i", mem, 4, seq)
                ending = False
            if output and len(output.buffers) >= 2:
                continue
            try:
                ticket, raw = audio.get_nowait()
            except queue.Empty:
                continue
            if ticket != seq or ticket == done:
                continue
            if raw is False:
                struct.pack_into("<i", mem, 12, seq)
                ending = True
            elif raw is None:
                ending = True
            else:
                try:
                    if not output:
                        output = Output()
                        log(f"playing voice {cmd}")
                    output.send(raw)
                except OSError as exc:
                    log(f"audio failed {exc}")
                    struct.pack_into("<i", mem, 12, seq)
                    struct.pack_into("<i", mem, 4, seq)
                    if output:
                        output.close()
                        output = None
    finally:
        quit_event.set()
        if output:
            output.close()
        kernel.CloseHandle(parent)
        worker.join(timeout=2)
        log("stopped")


if __name__ == "__main__":
    main(*sys.argv[1:])
