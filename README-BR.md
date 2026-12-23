# Tekila Trainer

Fork personalizado para o modo história, com português do Brasil como idioma inicial, interface redesenhada e banner próprio. A preferência de idioma já salva continua valendo. Para alterá-la, abra F8 e procure a opção Language ou Idioma no menu.

## Recursos desta versão

- **Teleporte → Desfazer último teleporte.** Retorna ao ponto de partida do último teleporte pelo menu com o mesmo personagem ou veículo. O histórico guarda um destino de retorno na sessão atual.
- **Veículos → Controles → Velocímetro.** Mostra o pico em km/h observado enquanto o velocímetro estiver visível, além das leituras instantâneas. O pico é reiniciado ao fechar o jogo.

## Compilação no Windows

Use Rust com o alvo MSVC e as ferramentas C++ do Visual Studio Build Tools.

    cargo test --release --locked
    cargo build --release --locked

O build padrão gera a DLL do carregador e a DLL do núcleo para desenvolvimento. A DLL distribuída incorpora os catálogos de veículos, nomes, pedestres, armas, locais e cenários; no primeiro uso, eles são copiados para `%LOCALAPPDATA%\Tekila Trainer` sem substituir arquivos existentes. Configurações e outros dados anteriores em `%LOCALAPPDATA%\UnBK Trainer` são migrados automaticamente.

## Créditos

Baseado em **worldsmith by worldsmithh** e colaboradores (GPL-3.0-or-later). Consulte `NOTICE.md` e `LICENSE`, que acompanham o projeto.

Desfazer teleporte e mostrar o pico de velocidade foram inspirados pelo Kerosene, de ACDevkit.

- worldsmith by worldsmithh: https://github.com/worldsmithh/WorldSmithTrainerVI
- Kerosene: https://github.com/ACDevkit/Kerosene
- Miniaturas de veículos no spawner: imagens da [LeonidaPedia](https://leonidapedia.wiki) e da [SixStarMods](https://sixstarmods.com/wiki/vehicles/). Os veículos pertencem à Rockstar Games; os direitos das imagens continuam com seus titulares. Elas ficam embutidas na DLL da release, não neste repositório.

## Recursos adicionais

- **Teleporte → Ir para coordenadas:** digite X Y Z, separados por espaços, usando ponto decimal.
- **Teleporte → Nomear posição salva:** digite o número de uma posição já salva e o nome. Exemplo: 2 garagem.
- **Teleporte → Buscar local por nome:** usa o catálogo locations.txt no formato do Kerosene, incorporado à DLL e copiado para `%LOCALAPPDATA%\Tekila Trainer`. Você também pode substituir o arquivo por uma versão própria. Busque por nome, região ou categoria. Em buscas ambíguas, digite o código listado para escolher o local.
- **Veículos → Criar veículo pelo nome do modelo:** digite o nome exato exibido no catálogo de veículos do Tekila Trainer.
- **Veículos → Controles → Unidade do velocímetro:** alterna entre km/h, mph e m/s durante a sessão.

## Armas, NPCs, animação e gravação

- **Armas → Kits prontos:** inclui kits prontos de combate (assalto, SMG tática, escopeta, sniper, pesado e criminal) com munição cheia, além de **Aplicar loadout por nome**, **Salvar kit atual (com acessórios)** e **Equipar kit personalizado** usando `weapon-kits.txt` (em `%LOCALAPPDATA%\Tekila Trainer`). Ao salvar um kit após equipar silenciadores, miras, carregadores estendidos e demais acessórios no jogo, o inventário grava cada arma com seus pares `slot:acessório` para restaurar depois; o arquivo também aceita `loadout:<nome_ou_0xHEX>`, `<arma>@<preset>` e `<arma>+<slot>:<acessório>`.
- **Armas → Dar arma pelo nome:** importa o formato externo de weapons.txt do Kerosene. Use o nome exato ou o código hexadecimal listado. O jogo valida o código antes do uso.
- **Armas → Salvar conjunto de armas / Carregar conjunto de armas:** informe um nome. A captura usa o catálogo externo para identificar armas do inventário. O carregamento recupera os modelos de arma, sem guardar munição, acessórios ou equipar automaticamente.
- **Pessoas → Listar NPCs próximos:** mostra até cinco candidatos numéricos. Em **Dar ordem a um NPC**, digite, por exemplo, 1 congelar, 1 descongelar, 1 fugir ou 1 atacar.
- **Pessoas → Reproduzir animação de cenário:** informe o hash hexadecimal ou um nome presente em scenarios.txt. Para aplicar a um NPC da lista, coloque o número dele antes do hash ou do nome. As opções **Repetir** e **Parar** controlam o último cenário iniciado.
- **Câmera e interface → Observador fantasma:** usa a câmera livre do Tekila Trainer, congela a entidade controlada e oculta o protagonista enquanto o modo está ativo. Use a mesma opção para sair ou desligue a câmera livre.
- **Câmera e interface → Modo de gravação limpa:** esconde a interface do Tekila Trainer, inclusive avisos, velocímetro e ESP. Pressione a tecla do menu (F8 por padrão) para sair. O HUD nativo pode ser ocultado pela opção de HUD do próprio Tekila Trainer.
- **Menu → Recarregar tema do menu:** lê theme.ini junto ao settings.txt do Tekila Trainer. Exemplo de conteúdo: magenta=#2858A5. As chaves aceitas são cyan, magenta, orange, bar, row, panel e dim, com cores hexadecimais de seis dígitos.

Os catálogos incorporados locations.txt, weapons.txt e scenarios.txt ficam junto ao settings.txt em `%LOCALAPPDATA%\Tekila Trainer` e podem ser personalizados. O catálogo de cenários aceita linhas Nome|0xHASH ou Nome|codigo_do_cenario. As rotinas de jogo foram compiladas, mas ainda precisam de verificação em uma sessão do modo história.

## Níveis de treino

Em **Personagem e corpo → Corpo**, use Enter para consultar Força, Cárdio ou Foco do personagem ativo. Esquerda e direita ajustam de 1/4 a 4/4, como no celular. O trainer relê o atributo para confirmar a gravação. A escala interna é de 0 a 3.

Identificação dos níveis baseada na pesquisa de Neon Tide (https://github.com/NeonTideVI/neon-tide) e na documentação da API de estatísticas do Z-ROX (https://git.gtahub.st/recklessfish/Z-ROX--mod-menu).

Os kits prontos usam a entrega de itens ao inventário documentada pelo Kerosene (ACDevkit). O menu informa quantas armas do kit o personagem passou a carregar. Quando os espaços estão lotados, o kit pode ficar incompleto.
