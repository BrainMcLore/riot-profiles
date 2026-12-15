# Riot Profiles 🚀

Um Android separado para cada conta do Riot Mobile. Volta ao perfil certo com um atalho no ambiente de trabalho.

[English](README.md) · [Русский](README.ru.md) · [Українська](README.uk.md)

**[Transferir para Windows x64 · 1.0.0](https://github.com/BrainMcLore/riot-profiles/releases/download/v1.0.0/RiotProfiles-1.0.0-Windows-x64.zip)** · [Somas de verificação](https://github.com/BrainMcLore/riot-profiles/releases/download/v1.0.0/SHA256SUMS) · [Código-fonte](https://github.com/BrainMcLore/riot-profiles/releases/download/v1.0.0/RiotProfiles-Source.zip)

![Seleção de perfil no Windows](docs/images/launcher.png)

Aplicação nativa para Windows, escrita em Rust. Cada perfil tem o seu próprio dispositivo Android virtual, com aplicações e sessões separadas. Não requer navegador, WebView nem Python. É um projeto independente, sem ligação à Riot Games ou à Google.

## Primeira utilização

1. Usa o Windows 10 ou 11 x64 num PC Intel/AMD com virtualização de hardware, hipervisor compatível e controlador gráfico. Reserva pelo menos 15 GB para o primeiro perfil.
2. Esta versão não tem assinatura digital. Compara o SHA-256 do ZIP com o valor fornecido por uma fonte de confiança. O ficheiro `SHA256SUMS` incluído não autentica o autor.
3. Fecha a versão anterior e todas as janelas do Android. Faz uma cópia de segurança dos perfis existentes. Extrai o ZIP completo para uma nova pasta permanente e abre **RiotProfiles.exe**. Não é preciso instalador. Os perfis locais e um SDK Android completo são reutilizados. Volta a criar os atalhos para que abram a nova versão.
4. Se faltar o Android, escolhe **Instalar Android**. Lê as licenças da Google e confirma a instalação. A transferência ronda os 2 GB, consoante a versão.
5. Escolhe **Novo perfil**, dá-lhe um nome e escolhe o método de instalação. Se já tiveres o Riot Mobile, abre a aplicação. O primeiro arranque do Android pode demorar alguns minutos. Inicia sessão na Riot no próprio Android.

## Instalar a partir de um ficheiro local

Primeiro, seleciona o perfil. Escolhe **Ficheiro local** ou arrasta um único ficheiro para o painel. Confirma o nome do perfil e escolhe **Verificar e instalar**. O programa verifica os ficheiros antes de iniciar o Android, instala a aplicação apenas nesse perfil e abre o Riot Mobile. A sessão da conta não é transferida e a cache partilhada do telemóvel não é alterada.

Usa um APK obtido legalmente ou um conjunto APKM compatível, com os APK na raiz do arquivo e código x86_64 para Android 13. Uma versão apenas para ARM não serve. A verificação requer um JDK 17+ de confiança com `JAVA_HOME` definido e Android Build Tools. Podes instalar estas ferramentas em separado depois de ler a licença da Google.

![Arrasta o ficheiro, confirma o perfil e autoriza a instalação](docs/images/local-install.gif)

[Captura de ecrã](docs/images/local-install.png) · [Guia de compatibilidade e configuração](docs/LOCAL_PREPARATION.md)

## Outras opções de instalação

O ZIP não inclui o SDK Android, ficheiros APK ou contas. Abre o Google Play no Android e instala a aplicação se estiver disponível. A loja pode pedir que inicies sessão na Google.

Em alternativa, escolhe **Importar por USB** para um novo perfil. Liga apenas o teu telemóvel com Android 12 ou posterior e o Riot Mobile instalado através do Google Play. Ativa temporariamente a depuração USB, autoriza este PC de confiança no telemóvel e confirma a importação. Desativa a depuração a seguir. São copiados os ficheiros da aplicação, não os dados da conta. A assinatura é comparada com a da cópia no telemóvel, não com um certificado independente da Riot.

A importação do telemóvel ou uma instalação pelo Google Play num perfil pode guardar a aplicação na mesma cache local `data\owner-mobile.zip`. Os novos perfis podem reutilizar uma cópia compatível. Os ZIP antigos sem prova válida de integridade não são aceites. Esta verificação está associada ao utilizador do Windows e não substitui a assinatura do autor.

Uma cópia compatível pode dispensar o início de sessão na Google para instalar a aplicação no emulador. Uma versão apenas para ARM pode não funcionar na imagem x86_64. Os requisitos da Google e da Riot continuam a aplicar-se.

## Utilizações seguintes

Um perfil já aberto não precisa de reiniciar. Escolhe **Fechar Android** e espera que o estado seja guardado. Se o restauro falhar, tenta um arranque a frio.

Eliminar um perfil é irreversível. Apagar o EXE não remove os dados em `%LOCALAPPDATA%\RiotProfiles`. Só faças cópias de segurança com todos os emuladores parados. Consulta as [instruções para usar um SDK existente](README.md#offline-sdk-and-command-line). É preciso internet para iniciar sessão nos serviços.
