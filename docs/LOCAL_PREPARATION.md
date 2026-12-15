# 📦 Local installation · Riot Mobile

[English](#english) · [Русский](#русский) · [Українська](#українська) · [Português](#português) · [Technical reference](#technical-reference)

![Practice selected in the native Windows launcher. The file name and the Verify and install button appear before any app installation.](images/local-install.png)

## English

**One file, one profile.** The screenshot shows a sample selection, not a successful live install. The launcher does not ship or download Riot Mobile. Google Play is the separate official store option. A compatible file can avoid signing in to Google for installation; you still sign in to Riot yourself.

1. Set up Android, create or select a profile and check its name. For local verification, set `JAVA_HOME` to a trusted JDK 17+ and restart the launcher. If needed, review the Google licences and approve **Install Build Tools** separately. This installs the verifier only.
2. Drop **one** local `.apk` or `.apkm` you have the right to use into the window, or click **Local file → Choose file…**. You can also drop it on the first-launch installation prompt.
3. Check the filename and selected profile. **Cancel** or **Esc** discards your choice. **Verify and install** checks the package before starting Android if needed. The launcher checks the installed version and signer before opening the app.
4. If the file is rejected, check for Android 13 x86_64 support and a complete set of splits. A different installed version is not overwritten. Use another profile or Google Play. A legitimate signing-key rotation may also trigger rejection.

The file is not put into the shared phone/Play cache. Any subsequent profile needs its own explicit selection. See [what is verified](#technical-reference).

## Русский

**Один файл, один профиль.** На снимке показан выбор файла, а не результат реальной установки. В лаунчере нет Riot Mobile, и он не скачивает приложение. Официальный магазин Google Play доступен отдельно. Для установки из совместимого файла вход в Google не нужен. В Riot нужно войти самостоятельно.

1. Настрой Android и выбери или создай профиль. Укажи в `JAVA_HOME` путь к проверенному JDK 17+ и перезапусти лаунчер. Если инструментов проверки ещё нет, прочитай лицензии Google и отдельно нажми **Установить Build Tools**. На этом этапе само приложение не устанавливается.
2. Перетащи в окно **один** свой файл `.apk` или `.apkm`, который вправе использовать, либо нажми **Из файла → Выбрать файл…**. Перетащить файл можно и прямо в окно выбора способа установки при первом запуске.
3. Сверь имя файла и название профиля. **Отмена** или **Esc** сбросят выбор. Нажми **Проверить и установить**. Лаунчер проверит пакет, при необходимости запустит Android и сверит версию и подпись установленного приложения перед открытием.
4. При отказе проверь поддержку Android 13 x86_64 и наличие всех частей пакета. Уже установленная другая версия не заменяется. Используй другой профиль или Google Play. Даже подлинный пакет может быть отклонён, если издатель сменит ключ подписи.

В общий кэш телефона и Google Play файл не попадает. Для другого профиля выбери его отдельно. [Что именно проверяется](#technical-reference).

## Українська

**Один файл, один профіль.** На знімку показано вибір файлу, а не результат справжнього встановлення. Лаунчер не містить і не завантажує Riot Mobile. Офіційний магазин Google Play доступний окремо. Для встановлення із сумісного файлу вхід у Google не потрібен. У Riot потрібно ввійти самостійно.

1. Налаштуй Android і створи або вибери профіль. Укажи шлях до перевіреного JDK 17+ у `JAVA_HOME` та перезапусти лаунчер. Якщо бракує інструментів перевірки, прочитай ліцензії Google й окремо натисни **Установити Build Tools**. Це не встановлює сам застосунок.
2. Перетягни у вікно **один** власний файл `.apk` або `.apkm`, який ти маєш право використовувати, або натисни **З файлу → Вибрати файл…**. Файл можна перетягнути й у вікно вибору способу встановлення під час першого запуску.
3. Звір назву файлу та профілю. **Скасувати** або **Esc** скидають вибір. Натисни **Перевірити й установити**. Лаунчер перевірить пакет, за потреби запустить Android і звірить версію та підпис установленого застосунку перед відкриттям.
4. Якщо файл відхилено, перевір сумісність з Android 13 x86_64 та наявність усіх частин пакета. Інша встановлена версія не замінюється. Скористайся іншим профілем або Google Play. Після зміни ключа підпису навіть справжній файл може бути відхилено.

Файл не потрапляє до спільного кешу телефона й Google Play. Для іншого профілю вибери його окремо. [Технічні відомості](#technical-reference).

## Português

**Um ficheiro, um perfil.** A imagem mostra uma seleção de exemplo, não uma instalação real concluída. O lançador não inclui nem transfere o Riot Mobile. O Google Play é a opção oficial de loja, disponível em separado. Não precisas de iniciar sessão na Google para instalar a partir de um ficheiro compatível. Tens de iniciar sessão na Riot.

1. Configura o Android e cria ou escolhe um perfil. Define `JAVA_HOME` para um JDK 17+ de confiança e reinicia o lançador. Se faltarem as ferramentas de verificação, lê as licenças da Google e confirma **Instalar Build Tools** em separado. Este passo não instala a aplicação.
2. Arrasta para a janela **um único** ficheiro local `.apk` ou `.apkm` que tenhas o direito de usar, ou seleciona **Ficheiro local → Escolher ficheiro…**. Podes também largá-lo na janela de escolha do método de instalação na primeira utilização.
3. Confere o nome do ficheiro e o perfil escolhido. **Cancelar** ou **Esc** anula a seleção. Seleciona **Verificar e instalar**. O lançador verifica o pacote, inicia o Android se necessário e confirma a versão e a assinatura da aplicação instalada antes de a abrir.
4. Se o ficheiro for rejeitado, verifica a compatibilidade com Android 13 x86_64 e se o pacote contém todas as partes. Uma versão diferente já instalada não é substituída. Usa outro perfil ou o Google Play. Uma mudança legítima da chave de assinatura também pode causar uma rejeição.

O ficheiro não é adicionado à cache partilhada do telemóvel e do Google Play. Seleciona-o em separado para outro perfil. [Detalhes técnicos](#technical-reference).

## Technical reference

| Check | Requirement |
| --- | --- |
| Package | `com.riotgames.mobile.leagueconnect` |
| Android | API 33, native x86_64 libraries. ARM-only builds are rejected. |
| File set | One standalone APK, or a flat APKM with one base and matching configuration APKs. Up to 48 APKs and 512 MiB of APK data. If density splits are present, include xhdpi (320 dpi). |
| Verification | Android SDK Build Tools: `apksigner` checks each APK (v2 or newer, one signer); `aapt2` checks manifest identity, version and supported SDK. No user-provided hash can override the signer check. |
| Scope | The target is the selected profile ID. Staged files are temporary. A profile-specific Windows-protected receipt records the expected identity, not login credentials. |

**Signing certificate SHA-256** (not an APK or ZIP hash):

```text
3188f4e648b14a3108cca38e0f57bd3d1a5d656d59f0bb3b1e4df53b8a93bed0
```

The pin was cross-checked against third-party Riot Mobile listings in APKMirror and APKCube. It is **not a Riot-published attestation**. A valid future key change can cause rejection; do not disable verification. Compatibility, online services and account checks remain under Google’s and Riot’s control.

For an existing, trusted toolchain, `RIOT_PROFILES_BUILD_TOOLS` can point at an absolute Build Tools directory containing `aapt2.exe` and `lib\apksigner.jar`. The built-in installer offers Google Build Tools 35.0.0 separately. Java is not included.
