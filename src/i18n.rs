//! Product strings are kept together so omissions are visible in code review.
pub const LANGUAGES: [(&str, &str); 4] = [
    ("en", "English"),
    ("ru", "Русский"),
    ("uk", "Українська"),
    ("pt-PT", "Português (Portugal)"),
];

const ROWS: &[(&str, [&str; 4])] = &[
    ("profiles", ["Profiles", "Профили", "Профілі", "Perfis"]),
    (
        "new",
        [
            "New profile",
            "Новый профиль",
            "Новий профіль",
            "Novo perfil",
        ],
    ),
    (
        "create",
        [
            "Create profile",
            "Создать профиль",
            "Створити профіль",
            "Criar perfil",
        ],
    ),
    (
        "create_open",
        [
            "Create and open",
            "Создать и открыть",
            "Створити й відкрити",
            "Criar e abrir",
        ],
    ),
    (
        "name",
        [
            "Profile name",
            "Имя профиля",
            "Назва профілю",
            "Nome do perfil",
        ],
    ),
    (
        "rename",
        ["Rename", "Переименовать", "Перейменувати", "Mudar o nome"],
    ),
    (
        "delete",
        [
            "Delete profile",
            "Удалить профиль",
            "Видалити профіль",
            "Eliminar perfil",
        ],
    ),
    (
        "delete_note",
        [
            "This removes all apps, accounts and local data from this profile. You can’t undo it.",
            "Все приложения, аккаунты и данные этого профиля будут удалены с ПК. Отменить это нельзя.",
            "Усі застосунки, облікові записи й дані цього профілю буде видалено з ПК. Скасувати це неможливо.",
            "Esta ação elimina todas as aplicações, contas e dados locais deste perfil. Não pode ser anulada.",
        ],
    ),
    ("save", ["Save", "Сохранить", "Зберегти", "Guardar"]),
    ("cancel", ["Cancel", "Отмена", "Скасувати", "Cancelar"]),
    ("close", ["Close", "Закрыть", "Закрити", "Fechar"]),
    (
        "continue",
        ["Continue", "Продолжить", "Продовжити", "Continuar"],
    ),
    (
        "settings",
        ["Settings", "Настройки", "Налаштування", "Definições"],
    ),
    ("language", ["Language", "Язык", "Мова", "Idioma"]),
    (
        "language_prompt",
        [
            "Choose your language",
            "Выбери язык",
            "Вибери мову",
            "Escolhe o idioma",
        ],
    ),
    (
        "ask_language",
        [
            "Show language picker on startup",
            "Выбирать язык при запуске",
            "Вибирати мову під час запуску",
            "Escolher o idioma ao iniciar",
        ],
    ),
    ("graphics", ["Graphics", "Графика", "Графіка", "Gráficos"]),
    (
        "graphics_note",
        [
            "Changes apply when you restart Android.",
            "Изменения вступят в силу после перезапуска Android.",
            "Зміни набудуть чинності після перезапуску Android.",
            "As alterações aplicam-se ao reiniciar o Android.",
        ],
    ),
    (
        "smooth",
        [
            "Smooth · 540p",
            "Плавный · 540p",
            "Плавний · 540p",
            "Fluido · 540p",
        ],
    ),
    ("auto", ["Automatic", "Авто", "Авто", "Automático"]),
    (
        "host",
        ["Hardware GPU", "Видеокарта", "Відеокарта", "GPU física"],
    ),
    (
        "eco",
        ["Low resource use", "Экономный", "Економний", "Poupança"],
    ),
    (
        "software",
        [
            "Compatibility",
            "Совместимость",
            "Сумісність",
            "Compatibilidade",
        ],
    ),
    (
        "mode",
        [
            "Performance",
            "Производительность",
            "Продуктивність",
            "Desempenho",
        ],
    ),
    (
        "online",
        [
            "Android running",
            "Android запущен",
            "Android працює",
            "Android em execução",
        ],
    ),
    (
        "offline",
        [
            "Android stopped",
            "Android выключен",
            "Android вимкнено",
            "Android desligado",
        ],
    ),
    ("ready", ["Ready", "Готово", "Готово", "Pronto"]),
    (
        "workspace",
        [
            "Your launcher",
            "Твой лаунчер",
            "Твій лаунчер",
            "O teu lançador",
        ],
    ),
    (
        "empty",
        [
            "No profiles yet",
            "Пока нет профилей",
            "Ще немає профілів",
            "Ainda não há perfis",
        ],
    ),
    (
        "separate",
        [
            "Each profile has its own apps, accounts and saved data.",
            "У каждого профиля свои приложения, аккаунты и данные.",
            "Кожен профіль має власні застосунки, облікові записи й дані.",
            "Cada perfil tem as suas aplicações, contas e dados.",
        ],
    ),
    (
        "select",
        [
            "Select a profile to get started.",
            "Выбери профиль, чтобы начать.",
            "Вибери профіль, щоб почати.",
            "Escolhe um perfil para começar.",
        ],
    ),
    (
        "first",
        [
            "Your first profile",
            "Первый профиль",
            "Перший профіль",
            "O teu primeiro perfil",
        ],
    ),
    (
        "setup",
        [
            "Set up Android",
            "Настройка Android",
            "Налаштування Android",
            "Configurar o Android",
        ],
    ),
    (
        "setup_note",
        [
            "Download Android 13 and the emulator from Google. No Android Studio needed.",
            "Загрузи Android 13 и эмулятор с серверов Google. Android Studio не нужна.",
            "Завантаж Android 13 та емулятор із серверів Google. Android Studio не потрібна.",
            "Transfere o Android 13 e o emulador da Google. Não precisas do Android Studio.",
        ],
    ),
    (
        "setup_size",
        [
            "About 2 GB to download. Allow 15 GB of free space for the first profile.",
            "Загрузка около 2 ГБ. Для первого профиля нужно 15 ГБ свободного места.",
            "Завантаження приблизно 2 ГБ. Для першого профілю потрібно 15 ГБ вільного місця.",
            "Transferência de cerca de 2 GB. Reserva 15 GB livres para o primeiro perfil.",
        ],
    ),
    (
        "install",
        [
            "Install Android",
            "Установить Android",
            "Встановити Android",
            "Instalar Android",
        ],
    ),
    (
        "licenses",
        [
            "Google component licences",
            "Лицензии компонентов Google",
            "Ліцензії компонентів Google",
            "Licenças dos componentes da Google",
        ],
    ),
    (
        "accept",
        [
            "I have read and accept the licences above.",
            "Я прочитал(а) и принимаю лицензии выше.",
            "Я прочитав(-ла) і приймаю наведені ліцензії.",
            "Li e aceito as licenças acima.",
        ],
    ),
    (
        "open",
        [
            "Open Riot Mobile",
            "Открыть Riot Mobile",
            "Відкрити Riot Mobile",
            "Abrir Riot Mobile",
        ],
    ),
    (
        "android",
        [
            "Android only",
            "Только Android",
            "Лише Android",
            "Só Android",
        ],
    ),
    (
        "open_note",
        [
            "Open the app in this profile. Your other sessions stay separate.",
            "Открой приложение в выбранном профиле. Данные других профилей останутся отдельно.",
            "Відкрий застосунок у вибраному профілі. Дані інших профілів зберігаються окремо.",
            "Abre a aplicação neste perfil. Os dados dos outros perfis ficam separados.",
        ],
    ),
    (
        "setup_mobile",
        [
            "Choose a local file, import from your phone or use Google Play.",
            "Выбери файл, перенеси приложение с телефона или открой Google Play.",
            "Вибери файл, перенеси застосунок з телефона або відкрий Google Play.",
            "Escolhe um ficheiro, importa do telemóvel ou usa o Google Play.",
        ],
    ),
    (
        "tools",
        [
            "Profile tools",
            "Управление профилем",
            "Керування профілем",
            "Ferramentas do perfil",
        ],
    ),
    (
        "shortcut_action",
        [
            "Desktop shortcut",
            "Ярлык на рабочем столе",
            "Ярлик на робочому столі",
            "Atalho no ambiente de trabalho",
        ],
    ),
    (
        "cold",
        [
            "Cold boot",
            "Холодный запуск",
            "Холодний запуск",
            "Arranque a frio",
        ],
    ),
    (
        "stop",
        [
            "Close Android",
            "Закрыть Android",
            "Закрити Android",
            "Fechar Android",
        ],
    ),
    (
        "stop_note",
        [
            "Wait for Android to save its state before opening the profile again.",
            "Прежде чем открыть профиль снова, дождись сохранения состояния Android.",
            "Перш ніж знову відкрити профіль, дочекайся збереження стану Android.",
            "Aguarda até o Android guardar o estado antes de voltares a abrir este perfil.",
        ],
    ),
    (
        "phone",
        [
            "Import from phone",
            "Импорт с телефона",
            "Імпорт із телефона",
            "Importar do telemóvel",
        ],
    ),
    (
        "phone_short",
        [
            "Import via USB",
            "Импорт по USB",
            "Імпорт через USB",
            "Importar por USB",
        ],
    ),
    (
        "phone_note",
        [
            "Use your own Play installation without signing in to Google in the emulator.",
            "Используй свою копию из Google Play без входа в Google в эмуляторе.",
            "Використай власну копію з Google Play без входу в Google в емуляторі.",
            "Usa a tua cópia do Google Play sem iniciar sessão na Google no emulador.",
        ],
    ),
    (
        "phone_copy",
        [
            "A Play copy is saved separately for new profiles.",
            "Копия из Google Play сохранена отдельно для новых профилей.",
            "Копію з Google Play збережено окремо для нових профілів.",
            "Há uma cópia do Google Play guardada para novos perfis.",
        ],
    ),
    (
        "phone_consent",
        [
            "Connect only your own Android 12+ phone with Riot Mobile installed from Google Play. Enable USB debugging and approve this PC on the phone.\n\nThis copies app files and verification data only. The launcher checks the signature against the copy on your phone, not against a certificate supplied by Riot. You still sign in to Riot yourself.\n\nTurn off USB debugging afterwards.",
            "Подключи только свой телефон с Android 12 или новее и Riot Mobile из Google Play. Включи отладку по USB и подтверди доступ для этого ПК на телефоне.\n\nЛаунчер скопирует только файлы приложения и данные проверки. Подпись сверяется с копией на телефоне, а не с сертификатом от Riot. Войти в Riot нужно самостоятельно.\n\nПосле переноса отключи отладку по USB.",
            "Під’єднай лише свій телефон з Android 12 або новішою версією та Riot Mobile з Google Play. Увімкни налагодження через USB і підтвердь на телефоні доступ для цього ПК.\n\nЛаунчер скопіює лише файли застосунку й дані перевірки. Підпис звіряється з копією на телефоні, а не із сертифікатом від Riot. У Riot потрібно ввійти самостійно.\n\nПісля перенесення вимкни налагодження через USB.",
            "Liga apenas o teu telemóvel com Android 12 ou posterior e o Riot Mobile instalado a partir do Google Play. Ativa a depuração USB e autoriza este PC no telemóvel.\n\nSó são copiados os ficheiros da aplicação e os dados de verificação. A assinatura é comparada com a da cópia no telemóvel, não com um certificado fornecido pela Riot. Tens de iniciar sessão na Riot.\n\nDesativa a depuração USB no fim.",
        ],
    ),
    (
        "needs_play",
        [
            "How do you want to install Riot Mobile?",
            "Как установить Riot Mobile?",
            "Як встановити Riot Mobile?",
            "Como queres instalar o Riot Mobile?",
        ],
    ),
    (
        "reinstall_note",
        [
            "Choose a file for this profile or reinstall from Google Play. Google Play may require sign-in.",
            "Выбери файл для этого профиля или установи приложение заново через Google Play. В Google Play может потребоваться вход.",
            "Вибери файл для цього профілю або перевстанови застосунок через Google Play. Можливо, доведеться ввійти в обліковий запис Google.",
            "Escolhe um ficheiro para este perfil ou reinstala a aplicação no Google Play. O Google Play pode pedir que inicies sessão.",
        ],
    ),
    (
        "play_note",
        [
            "Choose your own local file for this profile, import from your phone or use Google Play. Only Google Play may need a Google sign-in to install the app.",
            "Выбери свой файл для этого профиля, перенеси приложение с телефона или открой Google Play. Для установки через Google Play может понадобиться вход в Google.",
            "Вибери власний файл для цього профілю, перенеси застосунок з телефона або відкрий Google Play. Для встановлення через Google Play, можливо, доведеться ввійти в Google.",
            "Escolhe um ficheiro teu para este perfil, importa do telemóvel ou usa o Google Play. O Google Play pode pedir que inicies sessão para instalar a aplicação.",
        ],
    ),
    (
        "play",
        [
            "Open Google Play",
            "Открыть Google Play",
            "Відкрити Google Play",
            "Abrir o Google Play",
        ],
    ),
    (
        "cancel_wait",
        ["Stop waiting", "Не ждать", "Не чекати", "Parar de aguardar"],
    ),
    (
        "notice",
        [
            "Unofficial launcher",
            "Неофициальный лаунчер",
            "Неофіційний лаунчер",
            "Lançador não oficial",
        ],
    ),
    (
        "details",
        ["Details", "Подробности", "Подробиці", "Detalhes"],
    ),
    (
        "working",
        ["Working…", "Выполняю…", "Виконую…", "A processar…"],
    ),
    (
        "created",
        [
            "Profile created.",
            "Профиль создан.",
            "Профіль створено.",
            "Perfil criado.",
        ],
    ),
    (
        "renamed",
        [
            "Profile renamed.",
            "Профиль переименован.",
            "Профіль перейменовано.",
            "Nome do perfil alterado.",
        ],
    ),
    (
        "deleted",
        [
            "Profile deleted.",
            "Профиль удалён.",
            "Профіль видалено.",
            "Perfil eliminado.",
        ],
    ),
    (
        "launched",
        [
            "Riot Mobile is open.",
            "Riot Mobile открыт.",
            "Riot Mobile відкрито.",
            "O Riot Mobile está aberto.",
        ],
    ),
    (
        "android_ready",
        [
            "Android is ready.",
            "Android готов.",
            "Android готовий.",
            "O Android está pronto.",
        ],
    ),
    (
        "stopped",
        [
            "Android is closing. Wait for the saved state.",
            "Android закрывается. Дождись сохранения состояния.",
            "Android закривається. Дочекайся збереження стану.",
            "O Android está a fechar. Aguarda até o estado ficar guardado.",
        ],
    ),
    (
        "shortcut",
        [
            "Shortcut created on the desktop.",
            "Ярлык создан на рабочем столе.",
            "Ярлик створено на робочому столі.",
            "Atalho criado no ambiente de trabalho.",
        ],
    ),
    (
        "imported",
        [
            "Copy saved. Turn off USB debugging, then open a new profile.",
            "Копия сохранена. Отключи отладку по USB и открой новый профиль.",
            "Копію збережено. Вимкни налагодження через USB й відкрий новий профіль.",
            "Cópia guardada. Desativa a depuração USB e abre um novo perfil.",
        ],
    ),
    (
        "saved",
        [
            "Settings saved.",
            "Настройки сохранены.",
            "Налаштування збережено.",
            "Definições guardadas.",
        ],
    ),
    (
        "sdk_ready",
        [
            "Android installed. Create or open a profile.",
            "Android установлен. Создай или открой профиль.",
            "Android встановлено. Створи або відкрий профіль.",
            "Android instalado. Cria ou abre um perfil.",
        ],
    ),
    (
        "starting",
        [
            "Starting Android…",
            "Запускаю Android…",
            "Запускаю Android…",
            "A iniciar o Android…",
        ],
    ),
    (
        "restoring",
        [
            "Restoring the saved session…",
            "Восстанавливаю сеанс…",
            "Відновлюю сеанс…",
            "A retomar a sessão…",
        ],
    ),
    (
        "waiting_android",
        [
            "Waiting for Android. The first boot may take a few minutes.",
            "Жду запуска Android. Первый запуск может занять несколько минут.",
            "Очікую запуску Android. Перший запуск може тривати кілька хвилин.",
            "A aguardar o Android. O primeiro arranque pode demorar alguns minutos.",
        ],
    ),
    (
        "closing",
        [
            "Closing Android…",
            "Закрываю Android…",
            "Закриваю Android…",
            "A fechar o Android…",
        ],
    ),
    (
        "invalid_profile",
        [
            "Invalid profile. Select another one.",
            "Профиль недоступен. Выбери другой.",
            "Профіль недоступний. Вибери інший.",
            "Perfil inválido. Escolhe outro.",
        ],
    ),
    (
        "invalid_name",
        [
            "Enter a name of 1–64 characters on one line.",
            "Введи имя длиной от 1 до 64 символов без переносов строк.",
            "Введи назву завдовжки від 1 до 64 символів в одному рядку.",
            "Introduz um nome de 1 a 64 carateres numa só linha.",
        ],
    ),
    (
        "duplicate_name",
        [
            "Choose a different name. This one is taken.",
            "Это имя уже занято. Выбери другое.",
            "Ця назва вже використовується. Вибери іншу.",
            "Este nome já está a ser utilizado. Escolhe outro.",
        ],
    ),
    (
        "invalid_data",
        [
            "Profile data could not be read. No changes were made.",
            "Не удалось прочитать данные профилей. Ничего не изменено.",
            "Не вдалося прочитати дані профілів. Нічого не змінено.",
            "Não foi possível ler os perfis. Nada foi alterado.",
        ],
    ),
    (
        "io",
        [
            "Could not access a local file. Check permissions and disk space.",
            "Файл недоступен. Проверь права доступа и место на диске.",
            "Файл недоступний. Перевір права доступу й місце на диску.",
            "Não foi possível aceder ao ficheiro. Verifica as permissões e o espaço em disco.",
        ],
    ),
    (
        "busy",
        [
            "Another operation is in progress. Try again shortly.",
            "Другая операция ещё выполняется. Повтори попытку позже.",
            "Інша операція ще триває. Спробуй пізніше.",
            "Há outra operação em curso. Tenta novamente mais tarde.",
        ],
    ),
    (
        "not_found",
        [
            "Profile not found. Select another one.",
            "Профиль не найден. Выбери другой.",
            "Профіль не знайдено. Вибери інший.",
            "Perfil não encontrado. Escolhe outro.",
        ],
    ),
    (
        "already_running",
        [
            "Close Android for this profile before continuing.",
            "Сначала закрой Android этого профиля.",
            "Спершу закрий Android цього профілю.",
            "Fecha primeiro o Android deste perfil.",
        ],
    ),
    (
        "needs_sdk",
        [
            "Install Android first.",
            "Сначала установи Android.",
            "Спочатку встанови Android.",
            "Instala primeiro o Android.",
        ],
    ),
    (
        "no_ports",
        [
            "No free emulator port. Close an unused profile.",
            "Нет свободных портов. Закрой один из открытых профилей.",
            "Немає вільних портів. Закрий один із відкритих профілів.",
            "Não há portas livres. Fecha um perfil que não estejas a usar.",
        ],
    ),
    (
        "emulator_failed",
        [
            "Android could not start. Check virtualisation or try compatibility mode.",
            "Android не запустился. Проверь виртуализацию или выбери режим совместимости.",
            "Android не запустився. Перевір віртуалізацію або вибери режим сумісності.",
            "Não foi possível iniciar o Android. Verifica a virtualização ou tenta o modo de compatibilidade.",
        ],
    ),
    (
        "android_timeout",
        [
            "Android is not responding. Close it and try a cold boot.",
            "Android не отвечает. Закрой его и попробуй холодный запуск.",
            "Android не відповідає. Закрий його й спробуй холодний запуск.",
            "O Android não responde. Fecha-o e tenta um arranque a frio.",
        ],
    ),
    (
        "wrong_device",
        [
            "A different device is using the port. No command was sent.",
            "Порт занят другим устройством. Команда не отправлена.",
            "Порт зайнято іншим пристроєм. Команду не надіслано.",
            "A porta está a ser utilizada por outro dispositivo. O comando não foi enviado.",
        ],
    ),
    (
        "adb_failed",
        [
            "Android connection failed. Try opening the profile again.",
            "Нет связи с Android. Попробуй снова открыть профиль.",
            "Немає зв’язку з Android. Спробуй знову відкрити профіль.",
            "Falha na ligação ao Android. Volta a abrir o perfil.",
        ],
    ),
    (
        "canceled",
        [
            "Cancelled.",
            "Операция отменена.",
            "Операцію скасовано.",
            "Operação cancelada.",
        ],
    ),
    (
        "shortcut_failed",
        [
            "Could not create the desktop shortcut.",
            "Не удалось создать ярлык на рабочем столе.",
            "Не вдалося створити ярлик на робочому столі.",
            "Não foi possível criar o atalho no ambiente de trabalho.",
        ],
    ),
    (
        "save_failed",
        [
            "Could not save your changes. Try again.",
            "Не удалось сохранить изменения. Повтори попытку.",
            "Не вдалося зберегти зміни. Спробуй ще раз.",
            "Não foi possível guardar as alterações. Tenta novamente.",
        ],
    ),
    (
        "checking_sdk",
        [
            "Checking Google components and licences…",
            "Проверяю компоненты и лицензии Google…",
            "Перевіряю компоненти й ліцензії Google…",
            "A verificar componentes e licenças da Google…",
        ],
    ),
    (
        "extracting",
        [
            "Unpacking Android components…",
            "Распаковываю компоненты Android…",
            "Розпаковую компоненти Android…",
            "A extrair os componentes do Android…",
        ],
    ),
    (
        "downloading",
        [
            "Downloading Android…",
            "Загружаю Android…",
            "Завантажую Android…",
            "A transferir o Android…",
        ],
    ),
    (
        "license_required",
        [
            "Read and accept the Google licences to continue.",
            "Прочитай и прими лицензии Google, чтобы продолжить.",
            "Щоб продовжити, прочитай і прийми ліцензії Google.",
            "Lê e aceita as licenças da Google para continuar.",
        ],
    ),
    (
        "download_failed",
        [
            "Download failed. Check your connection and try again.",
            "Не удалось загрузить компоненты. Проверь подключение и повтори установку.",
            "Не вдалося завантажити компоненти. Перевір з’єднання та повтори встановлення.",
            "A transferência falhou. Verifica a ligação e tenta novamente.",
        ],
    ),
    (
        "archive_invalid",
        [
            "The download failed verification. Run setup again.",
            "Загруженные файлы не прошли проверку. Повтори установку.",
            "Завантажені файли не пройшли перевірку. Повтори встановлення.",
            "Os ficheiros não passaram a verificação. Repete a instalação.",
        ],
    ),
    (
        "storage_low",
        [
            "Free at least 15 GB of disk space for Android.",
            "Освободи не менее 15 ГБ на диске для Android.",
            "Звільни щонайменше 15 ГБ на диску для Android.",
            "Liberta pelo menos 15 GB de espaço em disco para o Android.",
        ],
    ),
    (
        "sdk_failed",
        [
            "Android setup did not finish. Retry installation.",
            "Установка Android не завершена. Повтори установку.",
            "Встановлення Android не завершено. Повтори встановлення.",
            "A instalação do Android não terminou. Tenta novamente.",
        ],
    ),
    (
        "failed",
        [
            "Something went wrong. Try again.",
            "Не удалось завершить операцию. Повтори попытку.",
            "Не вдалося завершити операцію. Спробуй ще раз.",
            "Não foi possível concluir a operação. Tenta novamente.",
        ],
    ),
    (
        "waiting_play",
        [
            "Install Riot Mobile by Riot Games in Google Play. I’ll wait up to five minutes.",
            "Установи Riot Mobile от Riot Games в Google Play. Жду установки до пяти минут.",
            "Установи Riot Mobile від Riot Games у Google Play. Чекаю на встановлення до п’яти хвилин.",
            "Instala o Riot Mobile da Riot Games no Google Play. Aguardo até cinco minutos.",
        ],
    ),
    (
        "open_failed",
        [
            "Could not confirm Riot Mobile opened. Retry, or open it in Android.",
            "Не удалось подтвердить запуск Riot Mobile. Повтори попытку или открой приложение в Android.",
            "Не вдалося підтвердити запуск Riot Mobile. Спробуй знову або відкрий застосунок в Android.",
            "Não foi possível confirmar a abertura do Riot Mobile. Tenta novamente ou abre a aplicação no Android.",
        ],
    ),
    (
        "installing_app",
        [
            "Installing Riot Mobile from the local copy…",
            "Устанавливаю Riot Mobile из локальной копии…",
            "Встановлюю Riot Mobile з локальної копії…",
            "A instalar o Riot Mobile a partir da cópia local…",
        ],
    ),
    (
        "usb_required",
        [
            "Connect one authorised Android 12+ phone using USB. Approve USB debugging on the phone.",
            "Подключи по USB один свой телефон с Android 12 или новее и разреши отладку на телефоне.",
            "Під’єднай через USB один свій телефон з Android 12 або новішою версією та дозволь налагодження на телефоні.",
            "Liga apenas o teu telemóvel com Android 12 ou posterior por USB e autoriza a depuração USB no telemóvel.",
        ],
    ),
    (
        "untrusted",
        [
            "Could not verify the phone or its Play installation. No app was imported. Turn off USB debugging.",
            "Не удалось проверить телефон или установку из Google Play. Копия не создана. Отключи отладку по USB.",
            "Не вдалося перевірити телефон або встановлення з Google Play. Копію не створено. Вимкни налагодження через USB.",
            "Não foi possível verificar o telemóvel ou a instalação do Google Play. Nada foi importado. Desativa a depuração USB.",
        ],
    ),
    (
        "incompatible",
        [
            "This copy is not compatible with Android here. Try Google Play instead.",
            "Эта копия не подходит для эмулятора. Попробуй установку через Google Play.",
            "Ця копія не підходить для емулятора. Спробуй встановлення через Google Play.",
            "Esta cópia não é compatível com o emulador. Tenta instalar a partir do Google Play.",
        ],
    ),
    (
        "mismatch",
        [
            "The app version or signature didn’t match. Riot Mobile was not launched.",
            "Версия или подпись приложения не совпадает. Riot Mobile не запущен.",
            "Версія або підпис застосунку не збігається. Riot Mobile не запущено.",
            "A versão ou assinatura da aplicação não corresponde. O Riot Mobile não foi iniciado.",
        ],
    ),
    (
        "importing",
        [
            "Verifying Riot Mobile on your phone…",
            "Проверяю Riot Mobile на телефоне…",
            "Перевіряю Riot Mobile на телефоні…",
            "A verificar o Riot Mobile no telemóvel…",
        ],
    ),
    (
        "play_timeout",
        [
            "After Google Play finishes installing, select Open Riot Mobile.",
            "Когда установка в Google Play завершится, нажми «Открыть Riot Mobile».",
            "Коли встановлення в Google Play завершиться, натисни «Відкрити Riot Mobile».",
            "Quando a instalação no Google Play terminar, seleciona «Abrir Riot Mobile».",
        ],
    ),
    (
        "saving_cache",
        [
            "Saving the app files for new profiles…",
            "Сохраняю файлы приложения для новых профилей…",
            "Зберігаю файли застосунку для нових профілів…",
            "A guardar os ficheiros da aplicação para novos perfis…",
        ],
    ),
    (
        "opening",
        [
            "Opening Riot Mobile…",
            "Открываю Riot Mobile…",
            "Відкриваю Riot Mobile…",
            "A abrir o Riot Mobile…",
        ],
    ),
    (
        "verifying",
        [
            "Checking the app signature and version…",
            "Проверяю подпись и версию приложения…",
            "Перевіряю підпис і версію застосунку…",
            "A verificar a assinatura e a versão da aplicação…",
        ],
    ),
    (
        "setup_cached",
        [
            "Create a profile to try your saved Play copy. Compatibility is checked at launch.",
            "Создай профиль, чтобы использовать сохранённую копию из Google Play. Совместимость проверится при запуске.",
            "Створи профіль, щоб скористатися збереженою копією з Google Play. Сумісність буде перевірено під час запуску.",
            "Cria um perfil para usar a cópia guardada do Google Play. A compatibilidade é verificada ao iniciar.",
        ],
    ),
    (
        "local_file",
        ["Local file", "Из файла", "З файлу", "Ficheiro local"],
    ),
    (
        "local_title",
        [
            "Install Riot Mobile from a file",
            "Установить Riot Mobile из файла",
            "Встановити Riot Mobile з файлу",
            "Instalar o Riot Mobile a partir de um ficheiro",
        ],
    ),
    (
        "local_profile",
        [
            "Set up Android and select a profile first.",
            "Сначала настрой Android и выбери профиль.",
            "Спершу налаштуй Android і вибери профіль.",
            "Configura o Android e escolhe um perfil primeiro.",
        ],
    ),
    (
        "drop_now",
        [
            "Release to review",
            "Отпусти для проверки",
            "Відпусти для перегляду",
            "Larga para rever",
        ],
    ),
    (
        "drop_here",
        [
            "Drop an APK or APKM here",
            "Перетащи сюда APK или APKM",
            "Перетягни сюди APK або APKM",
            "Larga aqui um APK ou APKM",
        ],
    ),
    (
        "drop_consent",
        [
            "Only the selected profile, after you confirm.",
            "Только в выбранный профиль и только после подтверждения.",
            "Лише у вибраний профіль і тільки після підтвердження.",
            "Só no perfil escolhido e após a tua confirmação.",
        ],
    ),
    (
        "local_target",
        [
            "Selected profile",
            "Выбранный профиль",
            "Вибраний профіль",
            "Perfil escolhido",
        ],
    ),
    (
        "local_choose",
        [
            "Choose file…",
            "Выбрать файл…",
            "Вибрати файл…",
            "Escolher ficheiro…",
        ],
    ),
    (
        "local_confirm",
        [
            "Verify and install",
            "Проверить и установить",
            "Перевірити й установити",
            "Verificar e instalar",
        ],
    ),
    (
        "local_note",
        [
            "Use your own Riot Mobile APK or APKM for Android 13 (x86_64). The launcher checks the package, version, architecture and signature. The expected certificate fingerprint comes from independent catalogues, not from Riot.",
            "Используй свой APK или APKM Riot Mobile для Android 13 (x86_64). Лаунчер проверит пакет, версию, архитектуру и подпись. Эталонный отпечаток сертификата взят из независимых каталогов, а не у Riot.",
            "Використай власний APK або APKM Riot Mobile для Android 13 (x86_64). Лаунчер перевірить пакет, версію, архітектуру та підпис. Еталонний відбиток сертифіката взято з незалежних каталогів, а не в Riot.",
            "Usa o teu APK ou APKM do Riot Mobile para Android 13 (x86_64). O lançador verifica o pacote, a versão, a arquitetura e a assinatura. A impressão digital do certificado de referência provém de catálogos independentes, não da Riot.",
        ],
    ),
    (
        "local_requirements",
        [
            "No Google sign-in is needed to install from a compatible file. You still sign in to Riot yourself.",
            "Для установки из подходящего файла вход в Google не нужен. В Riot нужно войти самостоятельно.",
            "Щоб установити застосунок із сумісного файлу, вхід у Google не потрібен. У Riot потрібно ввійти самостійно.",
            "Não precisas de iniciar sessão na Google para instalar a partir de um ficheiro compatível. Tens de iniciar sessão na Riot.",
        ],
    ),
    (
        "local_scope",
        [
            "After confirmation, the launcher will check the file, start Android if needed and open the app in this profile only. It won’t replace a different version.",
            "После подтверждения лаунчер проверит файл, при необходимости запустит Android и откроет приложение только в этом профиле. Другая версия не будет заменена.",
            "Після підтвердження лаунчер перевірить файл, за потреби запустить Android і відкриє застосунок лише в цьому профілі. Іншу версію не буде замінено.",
            "Após a confirmação, o lançador verifica o ficheiro, inicia o Android se necessário e abre a aplicação apenas neste perfil. Não substitui outra versão.",
        ],
    ),
    (
        "local_disabled",
        [
            "No trusted reference is configured. Use Google Play instead.",
            "В этой сборке нет эталона подписи. Используй Google Play.",
            "У цій збірці немає еталона підпису. Скористайся Google Play.",
            "Esta versão não tem uma assinatura de referência. Usa o Google Play.",
        ],
    ),
    (
        "java_required",
        [
            "Set JAVA_HOME to a trusted JDK 17 or newer and restart the launcher. Java is not included.",
            "Укажи путь к проверенному JDK 17 или новее в JAVA_HOME и перезапусти лаунчер. Java не входит в комплект.",
            "Укажи шлях до перевіреного JDK 17 або новішої версії в JAVA_HOME і перезапусти лаунчер. Java не входить до комплекту.",
            "Define JAVA_HOME para um JDK 17 ou posterior de confiança e reinicia o lançador. O Java não está incluído.",
        ],
    ),
    (
        "tools_required",
        [
            "Android SDK Build Tools are required to verify the file. Review Google’s licences before downloading them.",
            "Для проверки файла нужны Android SDK Build Tools. Перед загрузкой ознакомься с лицензиями Google.",
            "Щоб перевірити файл, потрібні Android SDK Build Tools. Перед завантаженням ознайомся з ліцензіями Google.",
            "A verificação requer o Android SDK Build Tools. Consulta as licenças da Google antes da transferência.",
        ],
    ),
    (
        "review_tools",
        [
            "Review licences",
            "Посмотреть лицензии",
            "Переглянути ліцензії",
            "Consultar licenças",
        ],
    ),
    (
        "tools_notice",
        [
            "Install Google’s Android SDK Build Tools 35.0.0 for local verification. This does not install Riot Mobile.",
            "Установить Android SDK Build Tools 35.0.0 от Google для локальной проверки файлов. Riot Mobile на этом этапе не устанавливается.",
            "Установити Android SDK Build Tools 35.0.0 від Google для локальної перевірки файлів. На цьому етапі Riot Mobile не встановлюється.",
            "Instalar o Android SDK Build Tools 35.0.0 da Google para a verificação local. Este passo não instala o Riot Mobile.",
        ],
    ),
    (
        "install_tools",
        [
            "Install Build Tools",
            "Установить Build Tools",
            "Установити Build Tools",
            "Instalar Build Tools",
        ],
    ),
    (
        "tools_ready",
        [
            "Verification tools are ready.",
            "Инструменты проверки готовы.",
            "Інструменти перевірки готові.",
            "As ferramentas de verificação estão prontas.",
        ],
    ),
    (
        "checking_tools",
        [
            "Checking Google Build Tools licences…",
            "Проверяю лицензии Google Build Tools…",
            "Перевіряю ліцензії Google Build Tools…",
            "A verificar as licenças do Google Build Tools…",
        ],
    ),
    (
        "downloading_tools",
        [
            "Downloading Build Tools…",
            "Загружаю Build Tools…",
            "Завантажую Build Tools…",
            "A transferir o Build Tools…",
        ],
    ),
    (
        "extracting_tools",
        [
            "Unpacking Build Tools…",
            "Распаковываю Build Tools…",
            "Розпаковую Build Tools…",
            "A extrair o Build Tools…",
        ],
    ),
    (
        "validating_local",
        [
            "Checking the local file before installation…",
            "Проверяю локальный файл перед установкой…",
            "Перевіряю локальний файл перед установленням…",
            "A verificar o ficheiro local antes da instalação…",
        ],
    ),
    (
        "local_tools",
        [
            "Check JAVA_HOME (JDK 17+) and Android SDK Build Tools. Both aapt2 and apksigner are required.",
            "Проверь JAVA_HOME (JDK 17+) и Android SDK Build Tools. Нужны aapt2 и apksigner.",
            "Перевір JAVA_HOME (JDK 17+) і Android SDK Build Tools. Потрібні aapt2 та apksigner.",
            "Verifica JAVA_HOME (JDK 17+) e o Android SDK Build Tools. São necessários aapt2 e apksigner.",
        ],
    ),
    (
        "local_format",
        [
            "Choose one local APK or APKM file. Multiple files and network paths are not supported.",
            "Выбери один локальный файл APK или APKM. Набор отдельных файлов и сетевые пути не поддерживаются.",
            "Вибери один локальний файл APK або APKM. Набір окремих файлів і мережеві шляхи не підтримуються.",
            "Escolhe um único ficheiro APK ou APKM local. Não são aceites vários ficheiros nem caminhos de rede.",
        ],
    ),
    (
        "local_rejected",
        [
            "Could not verify or install this file. Check its signature, version and Android 13 x86_64 compatibility. If a different version is already installed, try a separate profile.",
            "Не удалось проверить или установить файл. Проверь подпись, версию и совместимость с Android 13 x86_64. Если уже установлена другая версия, попробуй отдельный профиль.",
            "Не вдалося перевірити або встановити файл. Перевір підпис, версію та сумісність з Android 13 x86_64. Якщо вже встановлено іншу версію, спробуй окремий профіль.",
            "Não foi possível verificar ou instalar o ficheiro. Verifica a assinatura, a versão e a compatibilidade com Android 13 x86_64. Se já estiver instalada outra versão, experimenta outro perfil.",
        ],
    ),
    (
        "local_imported",
        [
            "Riot Mobile opened in this profile.",
            "Riot Mobile открыт в этом профиле.",
            "Riot Mobile відкрито в цьому профілі.",
            "O Riot Mobile abriu neste perfil.",
        ],
    ),
    (
        "copy_checking",
        [
            "Verifying file…",
            "Проверка файла…",
            "Перевірка файлу…",
            "A verificar o ficheiro…",
        ],
    ),
    (
        "copy_checks",
        [
            "Package, signature and x86_64 support",
            "Пакет, подпись и поддержка x86_64",
            "Пакет, підпис і підтримка x86_64",
            "Pacote, assinatura e suporte para x86_64",
        ],
    ),
    (
        "copy_rejected",
        [
            "File rejected",
            "Файл отклонён",
            "Файл відхилено",
            "Ficheiro rejeitado",
        ],
    ),
    (
        "copy_retry",
        [
            "Check the details or choose a different file.",
            "Посмотри подробности или выбери другой файл.",
            "Переглянь подробиці або вибери інший файл.",
            "Consulta os detalhes ou escolhe outro ficheiro.",
        ],
    ),
    (
        "copy_verified",
        [
            "Verified for x86_64",
            "Проверено для x86_64",
            "Перевірено для x86_64",
            "Verificado para x86_64",
        ],
    ),
];

pub fn tr(lang: &str, key: &str) -> String {
    let idx = LANGUAGES
        .iter()
        .position(|(id, _)| *id == lang)
        .unwrap_or_default();
    ROWS.iter()
        .find(|row| row.0 == key)
        .map(|row| row.1[idx])
        .unwrap_or(key)
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_catalogues() {
        let mut keys = std::collections::BTreeSet::new();
        for (key, row) in ROWS {
            assert!(keys.insert(key), "duplicate {key}");
            for (index, label) in row.iter().enumerate() {
                assert!(
                    !label.trim().is_empty() && !label.contains(char::REPLACEMENT_CHARACTER),
                    "bad {key}"
                );
                assert_eq!(tr(LANGUAGES[index].0, key), *label);
                if index == 0 || index == 3 {
                    assert!(
                        !label.chars().any(|c| (0x400..=0x4ff).contains(&(c as u32))),
                        "{label}"
                    );
                }
            }
        }
        for key in [
            "local_title",
            "local_target",
            "local_choose",
            "local_confirm",
            "local_note",
            "local_profile",
            "local_scope",
            "java_required",
            "tools_required",
            "tools_ready",
            "validating_local",
            "local_tools",
            "local_imported",
            "local_rejected",
            "local_format",
            "copy_verified",
            "copy_rejected",
            "drop_here",
            "drop_now",
            "review_tools",
        ] {
            for (lang, _) in LANGUAGES {
                assert_ne!(tr(lang, key), key);
            }
        }
        assert_eq!(tr("fallback", "new"), tr("en", "new"));
    }
}
