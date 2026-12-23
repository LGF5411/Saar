"""Насколько точно и быстро слышит saar-voice: python voice/measure.py <программа> <модель> <папка с wav> <список tsv> [сколько] [потоков]

Список — как в наборе FLEURS: имя файла во второй колонке, сказанное — в четвёртой. Печатает долю ошибок в словах, скорость и память.
"""
import ctypes, json, os, re, struct, subprocess, sys, time


def wav(path):
    """Моно 16 кГц: 16-битные целые или float32 (так записан FLEURS)."""
    data = open(path, "rb").read()
    at, kind, bits, rate, channels = 12, 1, 16, 16000, 1
    while at + 8 <= len(data):
        name, size = data[at:at + 4], struct.unpack("<I", data[at + 4:at + 8])[0]
        body = data[at + 8:at + 8 + size]
        if name == b"fmt ":
            kind, channels, rate, _, _, bits = struct.unpack("<HHIIHH", body[:16])
        if name == b"data":
            assert (rate, channels) == (16000, 1), (path, rate, channels)
            if bits == 32:
                return body[:len(body) // 4 * 4]
            whole = struct.unpack(f"<{len(body) // 2}h", body[:len(body) // 2 * 2])
            return struct.pack(f"<{len(whole)}f", *(x / 32768 for x in whole))
        at += 8 + size + size % 2
    raise ValueError(path)


def plain(text):
    return re.sub(r"[^\w\s]", " ", text.lower().replace("ё", "е")).replace("_", " ").split()


def apart(a, b):
    """Сколько слов заменить, добавить и убрать, чтобы из одного получилось другое."""
    row = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        last, row[0] = row[0], i
        for j, y in enumerate(b, 1):
            last, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, last + (x != y))
    return row[-1]


def memory(pid):
    """Память процесса в МБ: сейчас, своя (без файла модели) и самая большая. Только Windows."""
    if os.name != "nt":
        return {}
    class Counters(ctypes.Structure):
        _fields_ = [("cb", ctypes.c_uint32), ("faults", ctypes.c_uint32)] + [(n, ctypes.c_size_t) for n in ("peak", "now", "a", "b", "c", "d", "pagefile", "peakfile", "private")]
    kernel, c = ctypes.WinDLL("kernel32"), Counters()
    kernel.OpenProcess.restype = ctypes.c_void_p
    handle = kernel.OpenProcess(0x0410, False, pid)
    kernel.K32GetProcessMemoryInfo(ctypes.c_void_p(handle), ctypes.byref(c), ctypes.sizeof(c))
    kernel.CloseHandle(ctypes.c_void_p(handle))
    return {"working": c.now >> 20, "private": c.private >> 20, "peak": c.peak >> 20}


class Voice:
    def __init__(self, program, model, threads):
        self.began = time.time()
        self.run = subprocess.Popen([program, model, str(threads)], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        said = self.answer()
        assert "ready" in said, said
        self.ready = time.time() - self.began

    def answer(self):
        return json.loads(self.run.stdout.readline() or '{"error":"программа закрылась"}')

    def hear(self, sound):
        self.run.stdin.write(struct.pack("<I", len(sound) // 4) + sound)
        self.run.stdin.flush()
        return self.answer()

    def close(self):
        self.run.stdin.close()
        return self.run.wait(20)


def main():
    program, model, folder, listing = sys.argv[1:5]
    count, threads = (int(sys.argv[i]) if len(sys.argv) > i else d for i, d in ((5, 150), (6, 0)))
    said, rows = {}, []
    for line in open(listing, encoding="utf8"):
        cells = line.rstrip("\n").split("\t")
        said.setdefault(cells[1], cells[3])
    voice = Voice(program, model, threads)
    wrong = total = 0
    audio = spent = 0.0
    waits, worst = [], []
    for name in sorted(said):
        if len(rows) >= count:
            break
        path = os.path.join(folder, name)
        if not os.path.exists(path):
            continue
        sound = wav(path)
        began = time.time()
        got = voice.hear(sound)
        took = time.time() - began
        assert "text" in got, (name, got)
        a, b = plain(said[name]), plain(got["text"])
        miss = apart(a, b)
        wrong, total, audio, spent = wrong + miss, total + len(a), audio + len(sound) / 64000, spent + took
        waits.append((len(sound) / 64000, took))
        worst.append((miss / max(1, len(a)), said[name], got["text"]))
        rows.append(name)
    size = memory(voice.run.pid)
    code = voice.close()
    ten = sorted(t / s * 10 for s, t in waits)
    again = Voice(program, model, threads)
    again.close()
    print(f"{os.path.basename(model)} потоков={threads}: фраз {len(rows)}, звука {audio:.0f} с, ошибок в словах {100 * wrong / total:.2f} %, "
          f"быстрее речи в {audio / spent:.1f} раза, фраза в 10 с — {ten[len(ten) // 2]:.2f} с (медиана), {ten[int(len(ten) * .95)]:.2f} с (почти худшая), "
          f"готова через {voice.ready:.2f} с, во второй раз {again.ready:.2f} с, память {size}, выход {code}")
    for share, want, got in sorted(worst, reverse=True)[:int(os.environ.get("SHOW", 12))]:
        print(f"  {100 * share:3.0f} %  ждали: {want}\n         вышло: {got}")


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf8")
    main()
