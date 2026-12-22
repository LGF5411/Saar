"""Собрать words.gz — английские слова для lexicon.rs.

    npm pack wordlist-english@1.2.1 && tar -xzf wordlist-english-1.2.1.tgz
    python3 make.py package

Слова — списки SCOWL до размера 60, как в обычной проверке орфографии (лицензия — src-tauri/third-party/scowl-LICENSE.txt), имена, названия и слова из игр — own.txt.
По слову на строке, по алфавиту; звёздочка — обычное слово (размеры 10 и 20).
"""
import gzip
import json
import re
import sys
from pathlib import Path

here = Path(__file__).parent


def words(*sizes):
    lists = (Path(sys.argv[1]) / f"{lang}-words-{size}.json" for size in sizes for lang in ("english", "american", "british"))
    return {w for path in lists for w in json.loads(path.read_text()) if re.fullmatch("[a-z]{4,}", w)}


common = words(10, 20)
every = common | words(35, 40, 50, 55, 60) | set((here / "own.txt").read_text().split())
text = "\n".join(w + "*" * (w in common) for w in sorted(every))
(here / "words.gz").write_bytes(gzip.compress(text.encode(), 9, mtime=0))
print(len(every), "слов")
