<p align="center">
  <img src="branding/logo/icon.svg" width="128" alt="Logotipo do Loudroom: uma porta cujo arco também é uma onda sonora">
</p>

<h1 align="center">Loudroom</h1>

<p align="center">
  <a href="README.md"><img src="docs/buttons/lang-en.svg" height="36" alt="English"></a>
  &nbsp;
  <a href="README.es.md"><img src="docs/buttons/lang-es.svg" height="36" alt="Español"></a>
  &nbsp;
  <a href="README.pt-BR.md"><img src="docs/buttons/lang-pt-br.svg" height="36" alt="Português"></a>
</p>

<p align="center">Seu canal de voz do Discord, vivo na sua live.</p>

<p align="center">
  <a href="../../releases"><img src="docs/buttons/releases-pt-br.svg" height="56" alt="Ir para Releases"></a>
  &nbsp;
  <a href="https://discord.gg/Vw9HrA229u"><img src="docs/buttons/discord.svg" height="56" alt="Entre no Discord"></a>
</p>

O Loudroom é um app leve e nativo para Windows que mostra no OBS as pessoas do seu canal de voz
do Discord. Cada uma pula e se ilumina ao falar, e por padrão fica cinza quando está em
silêncio. Ele é escrito em Rust com uma interface em [Slint]: sem Electron. A
prévia usa o WebView2 do Windows e só funciona enquanto você olha para ela.

O Loudroom não é afiliado ao Discord. O app está em português, espanhol e inglês.

[Slint]: https://slint.dev

<p align="center">
  <img src="docs/screenshots/overlay.webp" width="880" alt="O overlay: quatro personagens 3D de blocos ao redor de uma fogueira falam um de cada vez">
</p>

<p align="center">
  <img src="docs/screenshots/house.webp" width="880" alt="As mesmas pessoas nos quartos de uma casa">
</p>

<p align="center">Animado: personagens 3D na fogueira, e os mesmos na casa. Qualquer visual funciona em qualquer cena.</p>

<p align="center">
  <img src="docs/screenshots/pt-BR/people.webp" width="880" alt="Pessoas: escolha alguém, teste a voz e mude a cor, o penteado e os acessórios">
</p>

<p align="center">Pessoas: escolha alguém, teste a voz e mude a cor, o penteado e os acessórios</p>

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/pt-BR/scenes.png" alt="Cenas, o lugar onde as pessoas aparecem"></td>
    <td width="50%"><img src="docs/screenshots/pt-BR/looks.png" alt="Visuais, o desenho de cada pessoa"></td>
  </tr>
  <tr>
    <td align="center">Cenas, o lugar onde as pessoas aparecem</td>
    <td align="center">Visuais, o desenho de cada pessoa</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/pt-BR/row.png" alt="Fila automática, em qualquer lado da tela"></td>
    <td width="50%"><img src="docs/screenshots/pt-BR/icons-light.png" alt="Ícones para quem está mutado ou ensurdecido, tema claro"></td>
  </tr>
  <tr>
    <td align="center">Fila automática, em qualquer lado da tela</td>
    <td align="center">Ícones para quem está mutado ou ensurdecido, tema claro</td>
  </tr>
  <tr>
    <td colspan="2" align="center"><img src="docs/screenshots/pt-BR/settings.png" width="50%" alt="Ajustes: Discord, idioma, tema, atualizações e OBS"></td>
  </tr>
  <tr>
    <td colspan="2" align="center">Ajustes: Discord, idioma, tema, atualizações e OBS</td>
  </tr>
</table>

## Instalação

1. Abra [**Releases**](../../releases).
2. Baixe o `.exe` da versão mais recente e execute-o.

**Requisitos:** Windows 10 ou 11, o app de desktop do Discord e o OBS Studio.

## Configuração

### 1. Crie seu app do Discord

O Discord só compartilha a atividade de voz com apps que você autoriza, então cada pessoa usa
o seu. É grátis e leva alguns minutos.

1. Abra o [portal de desenvolvedores do Discord](https://discord.com/developers/applications)
   e clique em **New Application**.
2. Em **OAuth2**, adicione o redirecionamento `http://localhost` e salve.
3. Copie o **Client ID** e o **Client Secret**. Nunca compartilhe o secret.

### 2. Conecte o Loudroom

1. Abra o Discord e depois o Loudroom.
2. Em **Ajustes**, cole os dois dados e clique em **Salvar e conectar**.
3. Aceite a janela de permissão que aparece no Discord.

Entre em um canal de voz e as pessoas vão aparecer em **Pessoas**. Quem sai fica em **Salvos**,
com sua cor e suas imagens, para você configurar quando quiser ou excluir.

### 3. Adicione ao OBS

1. No OBS, adicione uma fonte **Navegador**.
2. Cole o endereço que aparece em **Ajustes > OBS**. Por padrão é
   `http://127.0.0.1:8573/overlay`.
3. Use o tamanho da sua tela no OBS, por exemplo 1920 x 1080. Em **Ajustes**, use o mesmo.

Deixe o Loudroom aberto durante a transmissão. Se você fechar a janela, ele continua na
bandeja.
Para recuperá-la, abra o Loudroom outra vez.

## Recursos

- **Foto do Discord por padrão**, ou seu próprio PNG, GIF ou WebP para cada pessoa, com outras
  imagens para quando ela fala, está mutada ou ensurdecida.
- **Conjuntos:** uma cena e um visual em um só arquivo, que você cria ou importa. Você ainda
  pode dar outro visual a alguém.
- **Cenas e visuais**: um lugar para todos e um desenho para cada
  pessoa. Qualquer visual funciona em qualquer cena.
- **Personagens 3D** feitos com Three.js. Cada pessoa tem os seus: pele, cabelo, roupa e
  acessórios, à mão ou de forma aleatória.
- **Seus próprios modelos do Blender:** importe um `.glb` para todos ou para uma só pessoa, e
  mude suas cores, peças e animações.
- **Uma cor exata para cada pessoa**, com um seletor ou o código hexadecimal, salva para ser
  sempre a mesma.
- **Fila automática:** nove posições, horizontal ou vertical, ordem invertida, espaçamento e
  margem. Ou arraste cada pessoa para onde quiser, também além da borda, para mostrar só meio corpo.
- **Ícones para quem está mutado ou ensurdecido:** os incluídos, um símbolo ou sua imagem.
- **Apague o que não usa mais:** as cenas, os visuais e os conjuntos que você criou ou importou têm
  um botão de lixeira.
- **Prévia real:** o que você vê no painel é o próprio overlay. Arraste as pessoas para movê-las
  ou mudar o tamanho. Ela se desliga com um botão, e sozinha quando você minimiza a janela.
- **Leve para o seu PC:** as animações rodam a 24, 30 ou 60 quadros por segundo, como preferir.
- **Três temas:** preto, claro e avermelhado.
- **Três idiomas:** português, espanhol e inglês. Ele começa no do Windows, e você pode mudar
  em **Ajustes**.
- **Atualiza pelo próprio app:** quando há uma versão nova, aparece o botão **Atualizar**. Ele
  substitui o programa onde está, sem instalador e sem deixar cópias antigas.
- **Modo simulado**, para testar tudo sem estar em uma chamada.

## Crie seus próprios designs

Os conjuntos, as cenas e os visuais são arquivos HTML. Clique em **Criar** em qualquer
galeria para escrever um, ou em **Importar** para trazer um arquivo. **Copiar guia para IA**
copia um guia que você pode colar em um agente de IA para pedir um design. O mesmo guia está em
[`overlay/designs/AGENTS.md`](overlay/designs/AGENTS.md) (em inglês). Ele descreve cada janela do app,
quais arquivos cada uma aceita e seus limites, e como adaptar um personagem 3D que você já tenha.

Para um personagem 3D, clique em **Criar em 3D** em **Visuais**, ou importe um modelo `.glb` exportado
do Blender sem compressão, de até 10 MB. O guia explica como nomear suas peças, cores e
animações para que possam ser alteradas em **Pessoas**.

Para mostrar seus designs no painel, o app tira uma captura deles com Edge, Chrome ou Brave, sem
abrir uma janela. Se você não tiver nenhum, verá um ícone.

Os designs rodam isolados: não têm acesso à internet nem aos seus dados.

Fez um de que gostou? Compartilhe no [Discord](https://discord.gg/Vw9HrA229u).

## Privacidade

- O overlay só é servido no seu próprio PC (`127.0.0.1`).
- O client secret e os tokens ficam no Gerenciador de Credenciais do Windows, nunca em um
  arquivo.
- O app só se conecta ao Discord, para entrar na conta e baixar as fotos, e ao GitHub, para
  procurar versões novas.

| O quê | Onde |
| --- | --- |
| Configurações (`config.json`) | `%APPDATA%\loudroom` |
| Suas imagens | `%APPDATA%\loudroom\images` |
| Fotos baixadas | `%APPDATA%\loudroom\avatars` |
| Seus designs | `%APPDATA%\loudroom\masks` |

## Construído com

| Tecnologia | Para quê |
| --- | --- |
| [Rust](https://www.rust-lang.org) | O app inteiro |
| [Slint] | O painel e o ícone da bandeja |
| [Tokio](https://tokio.rs) | Tudo o que acontece ao mesmo tempo |
| [axum](https://github.com/tokio-rs/axum) | O servidor local e as atualizações ao vivo do overlay |
| [wry](https://github.com/tauri-apps/wry) e WebView2 | A prévia |
| HTML, CSS, JavaScript | O overlay, sem frameworks |
| [keyring](https://crates.io/crates/keyring) | Os segredos no Gerenciador de Credenciais do Windows |

## Compilar a partir do código-fonte

Você precisa do [Rust](https://rustup.rs) 1.96 ou mais recente e das
[Build Tools do C++](https://visualstudio.microsoft.com/visual-cpp-build-tools/).

```powershell
git clone https://github.com/chaska-dev/loudroom.git
```

```powershell
cd loudroom
```

```powershell
cargo run --release
```

Para testar com pessoas simuladas, sem o Discord:

```powershell
cargo run --release -- --simulate
```

Rode os testes com `cargo test`.

### Publicar uma versão

Mude `version` em `Cargo.toml`, compile uma vez para o `Cargo.lock` acompanhar, faça commit e
envie uma tag com o mesmo número. O GitHub Actions compila o `loudroom.exe` e publica a versão, e
o app a oferece como atualização.

```powershell
git tag v0.2.0
```

```powershell
git push origin main v0.2.0
```

### Estrutura do projeto

| Pasta | Conteúdo |
| --- | --- |
| `src` | O app: conexão com o Discord, cena, servidor e configurações. |
| `ui` | O painel, em Slint. As cores e os tamanhos estão em `ui/theme.slint`, e os idiomas em `ui/translations`. |
| `overlay` | A página que o OBS carrega, seus efeitos e os designs incluídos. |
| `branding` | Arquivos do logotipo e [guia de marca](branding/BRAND.md) (em espanhol). |
| `docs` | As imagens deste README. |

Os agentes que trabalham no código começam pelo [`AGENTS.md`](AGENTS.md) (em inglês).

## Créditos

Feito com ❤️ por [chaska](https://github.com/chaska-dev).

A interface é construída com [Slint] sob sua licença livre de royalties. Os títulos usam a
[Bricolage Grotesque](https://github.com/ateliertriay/bricolage), sob a
[SIL Open Font License](ui/fonts/OFL.txt). Os personagens 3D usam [Three.js](https://threejs.org), sob a
licença MIT.

## Licença

[MIT](LICENSE): você pode usar, copiar, modificar e distribuir o código livremente, desde que
o aviso de copyright seja mantido.
