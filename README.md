# Saar

Островок для Windows: чёрная капсула у верхнего края экрана поверх всех окон. Показывает то, что происходит сейчас, и делает частые вещи в одно нажатие. На русском и английском. [In English](#in-english)

**[Скачать Saar-setup.exe](https://github.com/LGF5411/Saar/releases/latest/download/Saar-setup.exe)** — всегда последняя версия, около 5 МБ, Windows 10 и 11.

Платной цифровой подписи у Saar нет, поэтому Windows покажет синее окно «Система Windows защитила ваш компьютер»: нажми «Подробнее», потом «Выполнить в любом случае». Контрольная сумма SHA-256 каждого файла — на странице [Releases](https://github.com/LGF5411/Saar/releases/latest). Новые версии ставит кнопка «Обновить» в «Настройках».

## Что умеет

- **Сейчас.** Музыка из любого плеера с текстом песни, таймеры, загрузки, запись экрана, напоминания, заряд мыши. Вторая задача — кружок рядом с капсулой.
- **Режимы.** «Работа», «Игра» и «Отдых»: на «Главной» только то, что нужно сейчас. Saar сам замечает, чем занят ПК, и спрашивает лишь в первый раз.
- **После копирования и снимка** рядом появляются кнопки по ситуации: перевести, отправить в Claude, в заметку, на полку, показать QR-код.
- **Alt+Пробел** — одна строка для файлов, программ и поиска, расчётов и валют, таймеров, перевода и вопросов ИИ.
- **Диктовка голосом** (Ctrl+Alt+D): держи клавиши и говори, текст встанет там, где курсор, в любой программе. Слушает сам ПК, без интернета, на 25 языках.
- **Ответ по-английски** (Ctrl+Alt+Shift+D): говоришь по-русски или по-украински, а в чат Discord, Steam или браузера печатается по-английски, языком чатов. Переводит сам ПК, отправляешь ты.
- **Субтитры на слух.** Видео, стрим, кино или созвон на английском, а внизу экрана идёт русский текст, и растёт он вместе с речью. Слушает и переводит тоже сам ПК.
- **Конспект видео.** Включил лекцию, курс или подкаст, нажал «Конспект», и Saar пишет текст с временем, даже когда видео на весь экран. Кончилось видео — одна кнопка, и вопрос для Claude готов: главное, подробный конспект или вопросы для проверки. Слушает сам ПК, 25 языков.
- **Рабочие места.** Расставь окна, назови это место «учёба» — и потом одно это слово в строке откроет те же программы и поставит их окна так же.
- **Перевод с экрана** (Ctrl+Alt+T): выдели текст, и перевод появится рядом. **Живой перевод** (Ctrl+Alt+Shift+T) следит за субтитрами и репликами в играх и сам переводит каждую новую.
- **В игре** вместо капсулы — строка с FPS, задержкой и температурой; сам островок в это время отдаёт лишнюю память. Игра закрылась — «Разбор» говорит, во что она упиралась. Бесплатные раздачи Epic и Steam — в карточке.
- **Матчи CS2.** Игра свёрнута между раундами: в капсуле счёт, а к началу раунда Saar зовёт обратно. Сыгранные матчи остаются с раундами, убийствами и лучшей картой. Рассказывает это сама игра, в неё ничего не внедряется.
- **«Проверка ПК»** находит, что мешает играм (частота монитора, скорость памяти, запись в фоне), и исправляет в одно нажатие. Любую перемену можно вернуть.
- **Экран.** Снимки с пометками и размытием, текст и QR с картинки, запись в MP4 со звуком.
- **Claude всегда рядом.** Значок слева от капсулы или Ctrl+Alt+Пробел открывает мини-окно с claude.ai (твоя подписка). Зажми значок и говори: вопрос сам встанет в чат, останется отправить. Ответил или ждёт тебя — значок помашет, рядом первые слова и «Открыть» (включается в «Настройках»).
- **Телефон и ПК** обмениваются файлами и текстом по домашнему Wi-Fi, без приложения и облака.

Колесо вверх или Ctrl+Shift+Пробел — спрятать островок, колесо вниз — показать.

## Что уходит в интернет

Голос, продиктованное и услышанное для субтитров, конспекты видео, буфер обмена, имена файлов, рабочие места, сообщения мессенджеров, слова ответов Claude, «День в цифрах» и снимки остаются на компьютере. Наружу уходит только запрос по делу: вопрос, заданный голосом, — в чат Claude (словами, без звука), конспект — туда же, когда отправишь его сам, город — в Open-Meteo, исполнитель и название песни — в LRCLIB, курсы валют — из open.er-api.com, раздачи — из Epic и Steam, новые версии — из GitHub. Английский текст переводится на самом компьютере, если скачан переводчик (31 МБ, по кнопке); всё остальное переводит MyMemory, ему уходит переводимый текст.

## Из чего сделано

Tauri 2 и Rust, интерфейс в `src/`, системная часть в `src-tauri/sys/`. После каждой сборки GitHub сам запускает программу на Windows и кладёт снимки экрана в ветку `smoke`. Страницы можно проверить и без Windows, меньше чем за минуту: `node tests/run.js`.

Английские страницы (`src/en/`) делает `node lang/build.js` из словаря `lang/en.json`; руками их не правят. Страницу для скачивания собирает `node site/build.js`: островок на ней — те же файлы из `src/`.

Чужие открытые части: [bergamot-translator](https://github.com/browsermt/bergamot-translator) и модели перевода Firefox (Mozilla, MPL-2.0), движок [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp) (MIT) и модель речи [Parakeet Ultra](https://huggingface.co/handy-computer/parakeet-ultra-gguf) (NVIDIA и Moondream, CC-BY-4.0), список слов [SCOWL](http://wordlist.aspell.net), [Intel PresentMon](https://github.com/GameTechDev/PresentMon) (MIT). Лицензии — в `src-tauri/third-party/`.

## In English

Saar is an island for Windows: a black capsule at the top edge of the screen, above every other window. It shows what is happening now and does everyday things in one click. The whole program speaks English and Russian: it follows the language of Windows, and you can change it in Settings.

**[Download Saar-setup.exe](https://github.com/LGF5411/Saar/releases/latest/download/Saar-setup.exe)** — always the latest version, about 5 MB, Windows 10 and 11.

Saar has no paid digital signature, so Windows shows a blue window, “Windows protected your PC”: click “More info”, then “Run anyway”. The SHA-256 checksum of every file is on the [Releases](https://github.com/LGF5411/Saar/releases/latest) page. New versions are installed by the “Update” button in Settings.

- **Now.** Music from any player with lyrics in time, timers, downloads, screen recording, reminders, mouse battery.
- **Modes.** Work, Game and Relax: Home shows only what you need now. Saar notices what the PC is busy with and asks only the first time.
- **Copy something or take a screenshot**, and the buttons you may want appear next to the capsule: translate, send to Claude, save to a note, show a QR code.
- **Alt+Space** opens one bar for files, apps and search, math and currencies, timers, translation and AI.
- **Dictation** (Ctrl+Alt+D): hold the keys and talk, and the text appears where your cursor is, in any app. The PC itself listens, with no internet, in 25 languages.
- **Reply in English** (Ctrl+Alt+Shift+D): speak Russian or Ukrainian, and English is typed into your Discord, Steam or browser chat, the way people talk in chats. The PC itself translates, and you press send.
- **Captions by ear.** A video, a stream, a film or a call: Saar writes the English speech at the bottom of the screen while it is being said. With Saar in Russian, it comes translated.
- **Video notes.** Play a lecture, a course or a podcast, press Notes, and Saar writes down what is said, with times, even while the video is full screen. When it ends, one button gets a question for Claude ready: the main points, detailed notes or a quiz. The PC itself listens, in 25 languages.
- **Workspaces.** Arrange your windows and name the place “study”. Later that one word opens the same apps and puts their windows back.
- **Screen translation** (Ctrl+Alt+T): outline foreign text anywhere on the screen, and the translation appears right there. Live translation of subtitles (Ctrl+Alt+Shift+T) works from English to Russian.
- **In a game** the capsule turns into a line with FPS, latency and temperature. “PC check” finds what slows games down, and everything it changes can be undone.
- **CS2 matches.** Minimize the game between rounds: the capsule shows the score, and Saar calls you back when the next round starts. Your matches stay with rounds, kills and your best map. The game itself reports all this, nothing is injected into it.
- **Claude nearby.** The little bug to the left of the capsule, or Ctrl+Alt+Space, opens claude.ai in a small window with your own account. Hold the bug and talk: your question lands in the chat, and you send it. When Claude replies or needs you, the bug waves and shows the first words (turn it on in Settings).
- **Phone and PC** exchange files and text over home Wi-Fi, with no app and no cloud.

Scroll up over the capsule or press Ctrl+Shift+Space to hide the island, scroll down to bring it back.

Your voice, what you dictate and what is heard for captions, your video notes, what you copy, your messages, Claude’s replies, file names, workspaces, screenshots and “Your day in numbers” stay on the computer. Only requests that need the internet leave it: a question you ask out loud goes to your Claude chat (the words, not the sound), and video notes go there too when you send them yourself, the city’s coordinates go to Open-Meteo, a song’s title and artist to LRCLIB, the text you ask to translate to MyMemory; exchange rates come from open.er-api.com, free games from Epic and Steam, new versions from GitHub.
