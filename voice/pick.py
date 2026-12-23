"""Записи для проверки Saar: python voice/pick.py <программа> <модель> <папка с wav> <список tsv> <куда> [сколько]

Берёт из набора FLEURS живые фразы на 4–9 секунд, которые модель слышит слово в слово: в проверке Saar ошибка будет значить,
что сломан Saar, а не что фраза трудная. Рядом — phrases.json: что сказано и что услышано.
"""
import json, os, struct, sys
from measure import Voice, plain, wav


def main():
    program, model, folder, listing, out = sys.argv[1:6]
    count = int(sys.argv[6]) if len(sys.argv) > 6 else 6
    os.makedirs(out, exist_ok=True)
    said = {}
    for line in open(listing, encoding="utf8"):
        cells = line.rstrip("\n").split("\t")
        said.setdefault(cells[1], cells[3])
    voice, found = Voice(program, model, 4), []
    for name in sorted(said):
        path = os.path.join(folder, name)
        if not os.path.exists(path):
            continue
        sound = wav(path)
        seconds, words = len(sound) / 4 / 16000, plain(said[name])
        if not 4 <= seconds <= 9 or len(words) < 6:
            continue
        # Одно предложение читают разные люди: одного голоса на предложение хватит.
        if any(said[name] == f["said"] for f in found):
            continue
        heard = voice.hear(sound)["text"]
        if plain(heard) != words:
            continue
        file = f"{len(found) + 1}.wav"
        pcm = struct.pack(f"<{len(sound) // 4}h", *(max(-32768, min(32767, round(x * 32767))) for x in struct.unpack(f"<{len(sound) // 4}f", sound)))
        with open(os.path.join(out, file), "wb") as f:
            f.write(b"RIFF" + struct.pack("<I", 36 + len(pcm)) + b"WAVEfmt " + struct.pack("<IHHIIHH", 16, 1, 1, 16000, 32000, 2, 16) + b"data" + struct.pack("<I", len(pcm)) + pcm)
        found.append({"file": file, "from": name, "seconds": round(seconds, 1), "said": said[name], "heard": heard})
        print(json.dumps(found[-1], ensure_ascii=False))
        if len(found) == count:
            break
    voice.close()
    assert len(found) == count, "столько фраз не нашлось"
    with open(os.path.join(out, "phrases.json"), "w", encoding="utf8") as f:
        json.dump(found, f, ensure_ascii=False, indent=1)


if __name__ == "__main__":
    main()
