# Сервер страницы-чата для smoke-ask.ps1: отдаёт claude-page.html и записывает в файл, что напечатано в её поле и нажат ли Enter.
# Запуск: python chat.py <порт> <папка страницы> <файл>.
import http.server
import sys
import urllib.parse

port, folder, log = int(sys.argv[1]), sys.argv[2], sys.argv[3]


class Chat(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args):
        super().__init__(*args, directory=folder)

    def do_GET(self):
        path = urllib.parse.unquote(self.path)
        if not path.startswith(("/said/", "/sent")):
            return super().do_GET()
        with open(log, "a", encoding="utf-8") as file:
            file.write(" ".join(path.split()) + "\n")
        self.send_response(204)
        self.end_headers()

    def log_message(self, *args):
        pass


http.server.ThreadingHTTPServer(("127.0.0.1", port), Chat).serve_forever()
