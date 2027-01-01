# Português. Cada frase do jogo é construída a partir deste arquivo.
# O mesmo texto serve ao Brasil e a Portugal; onde as palavras diferem, foi
# escolhida a que os dois lados entendem.

title = Quebra-cabeça da zebra

tile-subject =
    { $g ->
        [f] A { $name }
       *[m] O { $name }
    }
tile-def =
    { $g ->
        [f] a { $name }
       *[m] o { $name }
    }
tile-of =
    { $g ->
        [f] da { $name }
       *[m] do { $name }
    }

clue-near = { $a } está ao lado { $b_of }.
clue-directional = { $a } está em algum lugar à esquerda { $b_of }.
clue-directional-turned = { $a } está em algum lugar acima { $b_of }.
clue-vertical = { $a } está na mesma posição que { $b }.
clue-either = { $a } está na mesma posição que { $b } ou { $c }.
clue-between = { $a } está exatamente entre { $b } e { $c }.
clue-open = { $a } está na posição { $position }.

warning-unknown = Essa jogada não está certa.
won = Você resolveu.
lost = O quebra-cabeça está perdido.
failure-warning-only = Avisar-me sobre jogadas erradas
failure-loss-on-fail = Uma jogada errada perde o quebra-cabeça
failure-quiet = Verificar só quando o tabuleiro estiver cheio

family-animals = Animais
family-fruit = Frutas
family-food = Comida
family-vehicles = Veículos
family-objects = Objetos
family-sea = Vida marinha
family-clothes = Roupas
family-plants = Plantas
family-weather = Clima
family-weapons = Armas
family-birds = Aves
family-occupations = Profissões
family-flags = Bandeiras
family-bugs = Insetos
family-farm = Animais de fazenda
family-wildlife = Vida selvagem
family-ungulates = Ungulados
family-herbivores = Herbívoros
family-carnivores = Carnívoros
family-mythical = Criaturas míticas
family-halloween = Halloween
family-christmas = Natal
family-winter = Inverno
family-astronomy = Astronomia
family-moon-phases = Fases da lua
family-vegetables = Legumes
family-drinks = Bebidas
family-desserts = Sobremesas
family-breakfast = Café da manhã
family-handheld = Comida de mão
family-sports = Esportes
family-music = Instrumentos
family-technology = Tecnologia
family-health = Saúde
family-faces = Rostos
family-cat-faces = Caras de gato
family-hands = Gestos com a mão
family-night-out = Noitada
family-amusement-park = Parque de diversões
family-office = Escritório
family-street-signs = Placas de trânsito
family-red = Formas vermelhas
family-blue = Formas azuis
family-green = Formas verdes
family-orange = Formas laranja
family-purple = Formas roxas
family-yellow = Formas amarelas

board-label = Tabuleiro
cell-answered = { $family }, posição { $position }: { $tile }.
cell-given = { $family }, posição { $position }: { $tile }, pista aberta.
cell-open =
    { $family }, posição { $position }: { $count ->
        [1] { $count } candidato
       *[other] { $count } candidatos
    }.
cell-detail = Candidatos: { $tiles }. Pistas que se aplicam: { $clues }.
cell-detail-none = Não restam candidatos.
candidate-open = { $tile }, candidato
candidate-in-clue = { $tile }, candidato, na pista destacada
candidate-before-in-clue = { $tile }, candidato, a peça da esquerda da pista destacada
candidate-after-in-clue = { $tile }, candidato, a peça da direita da pista destacada
candidate-before-in-clue-turned = { $tile }, candidato, a peça de cima da pista destacada
candidate-after-in-clue-turned = { $tile }, candidato, a peça de baixo da pista destacada
cell-in-clue = { $cell } Na pista destacada.
cell-before-in-clue = { $cell } A peça da esquerda da pista destacada.
cell-after-in-clue = { $cell } A peça da direita da pista destacada.
cell-before-in-clue-turned = { $cell } A peça de cima da pista destacada.
cell-after-in-clue-turned = { $cell } A peça de baixo da pista destacada.
candidate-hidden = { $tile }, oculto
candidate-ruled-out = { $tile }, usado em outra posição desta categoria
announce-chosen = { $tile } escolhido para { $family }, posição { $position }.
announce-hidden = { $tile } oculto.
announce-restored = { $tile } restaurado.
announce-cleared = Posição { $position } de { $family } limpa.
announce-refused = Nada mudou.
action-choose = Escolher
action-hide = Ocultar
action-restore = Mostrar
action-clear = Limpar
action-close = Fechar
action-cancel = Cancelar
new-puzzle = Novo quebra-cabeça
try-again = Tentar de novo
clues-heading = Pistas
puzzle-code = Código do quebra-cabeça

clue-kind-near = Ao lado de
clue-kind-directional = À esquerda de
clue-kind-directional-turned = Acima de
clue-kind-vertical = Mesma posição
clue-kind-either = Uma ou outra
clue-kind-between = Entre
clue-kind-open = Pista aberta
clue-view-label = Exibição das pistas
clue-view-pictures = Imagens
clue-view-words = Palavras
clue-cross-out = Ocultar
clue-uncross = Mostrar
clue-lit = destacada
announce-undone = Desfeito: { $what }
announce-clue-hidden = Pista oculta. { $clue }
announce-clue-shown = Pista visível. { $clue }
dock-filters = Filtros
dock-hidden-clues = Pistas ocultas
dock-undo = desfazer
dock-undo-label = Desfazer a última jogada
dock-previous = Pistas anteriores
dock-next = Próximas pistas
dock-page = { $current } / { $total }
dock-page-label = Página { $current } de { $total }
dock-show-all = Mostrar todas
dock-filter-count = { $remaining } de { $total } restantes
dock-hidden-count =
    { $count ->
        [one] { $count } pista oculta
       *[other] { $count } pistas ocultas
    }
dock-none-match = Nenhuma pista corresponde a estes filtros. Ative um filtro de novo para ver mais.
dock-all-hidden = Todas as pistas estão ocultas. Ative «Pistas ocultas» para vê-las.
clue-explain = Que tipo de pista é esta?
clue-used = oculta
clue-trial-used = oculta no teste
branch-cross-out = Riscar
branch-restore = Recuperar
branch-cross-out-label = Riscar: { $tile }
branch-restore-label = Recuperar: { $tile }
clue-with-branch-out = { $clue } Riscada: { $tile }.
clue-with-branch-tried-out = { $clue } Riscada no teste: { $tile }.
clue-with-branch-tried-back = { $clue } Recuperada no teste: { $tile }.
announce-branch-out = Peça riscada: { $tile }. { $clue }
announce-branch-restored = Peça recuperada: { $tile }. { $clue }
branch-try = Testar:
branch-trying = Testando:
branch-try-label = Testar: { $a } = { $b }
branch-trying-label = Testando: { $a } = { $b }
branch-unplaced = Nenhuma das duas peças foi colocada ainda.
branch-together = As duas peças estão colocadas juntas.
branch-place = Colocar na posição { $position }: { $tile }
announce-branch-trying = Testando: { $clue }

setup-heading = Novo quebra-cabeça
setup-size = Tamanho do tabuleiro
setup-size-preset-label = Escolher um tamanho do tabuleiro
setup-size-small = Pequeno ({ $categories }×{ $positions })
setup-size-classic = Clássico ({ $categories }×{ $positions })
setup-size-large = Grande ({ $categories }×{ $positions })
setup-categories = Categorias
setup-positions = Posições
setup-step-down = { $what }: uma a menos
setup-step-up = { $what }: uma a mais
setup-categories-most = Até { $max } com seus conjuntos de peças
setup-positions-most = Até { $max }
setup-open = Pistas abertas
setup-open-help = Pistas que mostram logo no início onde vai uma peça. Menos pistas abertas deixam o quebra-cabeça mais difícil. No máximo { $max } para este tamanho de tabuleiro.
setup-preset-label = Preencher o número de pistas abertas
setup-preset-many = Muitas
setup-preset-some = Algumas
setup-preset-none = Nenhuma
setup-failure = Quando você faz uma jogada errada
setup-failure-note = Isso não muda depois que o quebra-cabeça começa.
failure-warning-only-help = A jogada é recusada com um aviso. Você pode continuar jogando.
failure-loss-on-fail-help = A primeira jogada errada encerra o quebra-cabeça como derrota.
failure-quiet-help = Nada é verificado até o tabuleiro ficar cheio. Aí é uma vitória ou uma derrota.
setup-start = Começar
setup-starting = Criando seu quebra-cabeça…
setup-error-number = Digite números inteiros para o tamanho e as pistas abertas.
setup-error-too-few-categories = Um tabuleiro precisa de pelo menos { $min } categorias.
setup-error-too-few-positions = Um tabuleiro precisa de pelo menos { $min } posições.
setup-error-too-large = Um tabuleiro pode ter no máximo { $categories } categorias e { $positions } posições.
setup-error-too-many-open =
    { $max ->
        [1] No máximo { $max } pista aberta cabe neste tamanho de tabuleiro.
       *[other] No máximo { $max } pistas abertas cabem neste tamanho de tabuleiro.
    }
setup-error-no-puzzle = Nenhum quebra-cabeça foi encontrado com estas configurações. Tente menos pistas abertas.
setup-error-internal = Algo deu errado ao criar o quebra-cabeça. Tente outras configurações.

data-heading = Seus dados
data-local-only = Seus dados ficam guardados só neste dispositivo, no seu navegador. Nada é enviado para lugar nenhum. Limpar os dados do navegador os apaga.
data-tilesets = Conjuntos de peças
data-tilesets-all = Selecionar tudo
data-tilesets-none = Limpar tudo
tileset-shapes = Formas coloridas
tileset-help = Cada categoria de um tabuleiro vem de um dos conjuntos que você liga.
tileset-most = Dá para um tabuleiro de até { $max } categorias.
tileset-count = { $on } de { $total } ligados
tileset-group-creatures = Animais e criaturas
tileset-group-food = Comida e bebida
tileset-group-nature = Natureza e estações
tileset-group-things = Coisas e lugares
tileset-group-people = Pessoas e rostos
data-export = Exportar
data-export-download = Baixar seus dados
data-export-note = Tudo desta página, com suas estatísticas, em um arquivo.
data-import = Importar
data-import-label = Cole aqui um arquivo exportado
data-import-preview = Pré-visualização
data-import-apply = Substituir meus dados por este arquivo
data-import-summary =
    Este arquivo contém { $wins ->
        [1] { $wins } vitória
       *[other] { $wins } vitórias
    }, { $losses ->
        [1] { $losses } derrota
       *[other] { $losses } derrotas
    }, { $sets ->
        [1] { $sets } conjunto de peças
       *[other] { $sets } conjuntos de peças
    } e { $tips ->
        [1] { $tips } dica dispensada
       *[other] { $tips } dicas dispensadas
    }. Quebra-cabeças cronometrados: { $timed }. Aplicá-lo substitui seus dados atuais.
data-import-done = Seus dados foram substituídos.
data-error-malformed = Este não é um arquivo de dados válido: { $detail }
data-error-format = Este arquivo não é um arquivo de dados do Quebra-cabeça da zebra.
data-error-version = Este arquivo tem uma versão mais nova ou desconhecida da seção { $section }.
data-error-invalid = Este arquivo tem um valor não permitido: { $detail }
data-erase-heading = Apagar
data-erase = Apagar todos os meus dados
data-erased = Seus dados foram apagados deste dispositivo. Os arquivos que você exportou e as cópias de outras pessoas não são afetados.
data-notice-unavailable = Seu navegador não deixa esta página guardar dados, então suas configurações e totais não serão mantidos.
data-notice-unreadable = Não foi possível ler os dados guardados, então os valores padrão estão sendo usados. Importar um arquivo ou concluir um quebra-cabeça os substituirá.
data-notice-save-failed = Não foi possível guardar seus dados neste dispositivo.
setup-error-tiles = Um tabuleiro com { $needed } categorias precisa da mesma quantidade de famílias que possam ser jogadas juntas. Os conjuntos de peças ligados oferecem só { $available }.
tileset-short-title = Estes conjuntos de peças não conseguem preencher o tabuleiro
tileset-clash = Conjuntos que têm uma peça em comum nunca ficam no mesmo tabuleiro:
tileset-pair = { $first } e { $second }
tileset-clash-more =
    { $count ->
        [one] E mais { $count } par
       *[other] E mais { $count } pares
    }
tileset-not-with = Não em um tabuleiro com: { $sets }
tileset-enable-all = Ligar todos os conjuntos
tileset-choose = Escolher conjuntos de peças

menu-label = Menu
menu-settings = Configurações
settings-title = Configurações
settings-appearance = Aparência
settings-play = Enquanto você joga
settings-stats = Estatísticas
theme-label = Tema
theme-system = Igual ao meu dispositivo
theme-light = Claro
theme-dark = Escuro
language-label = Idioma

sound-label = Som
volume-label = Volume
volume-percent = { $percent }%
timer-toggle = Cronometrar meus quebra-cabeças
timer-help = Mostra há quanto tempo você está jogando e guarda seu melhor tempo, sua média e seu total para cada espécie de quebra-cabeça. Um quebra-cabeça já começado não é cronometrado. Desligar o cronômetro esconde seus tempos; você pode apagá-los em “Seus dados”.
timer-value = Tempo: { $time }
timer-average = Média para esta espécie de quebra-cabeça: { $time }

help-open = Como jogar
help-label = Ajuda: { $topic }
help-close = Fechar
help-example = Exemplo
help-for-example = Por exemplo:
help-position-line = { $tile }: posição { $position }
help-page-title = Como jogar
back-to-puzzle = Voltar ao quebra-cabeça
teach-goal-title = O objetivo
teach-goal-text = Coloque cada peça de modo que cada categoria tenha cada peça exatamente uma vez, usando as pistas para descobrir onde vai cada uma.
teach-goal-example = Um tabuleiro resolvido tem cada peça exatamente uma vez em cada categoria, e todas as pistas são verdadeiras.
teach-board-title = Usando o tabuleiro
teach-board-text = Toque numa peça dentro de uma célula para escolhê-la para essa célula ou ocultá-la; toque nela de novo para desfazer.
teach-board-example = Aqui uma peça está escolhida numa célula e o resto da sua categoria ainda está indefinido.
teach-near-title = Ao lado de
teach-near-text = Duas peças estão em posições vizinhas, em qualquer ordem.
teach-directional-title = À esquerda de
teach-directional-text = Uma peça está em algum lugar à esquerda da outra, não necessariamente bem ao lado. Com a pista destacada, a peça da esquerda aponta para a esquerda e a da direita, para a direita.
teach-directional-title-turned = Acima de
teach-directional-text-turned = Uma peça está em algum lugar acima da outra, não necessariamente bem ao lado. Com a pista destacada, a peça de cima aponta para cima e a de baixo, para baixo.
teach-vertical-title = Mesma posição
teach-vertical-text = Duas peças de categorias diferentes estão na mesma posição, uma acima da outra.
teach-vertical-text-turned = Duas peças de categorias diferentes estão na mesma posição, lado a lado.
teach-either-title = Uma ou outra
teach-either-text = Uma peça está na mesma posição que uma de duas peças de outra categoria. Quando descartar uma, risque-a: a pista passa a dizer só o que resta.
teach-between-title = Entre
teach-between-text = Uma peça está exatamente entre duas outras, a uma posição de cada uma. As duas das pontas podem estar em qualquer ordem.
teach-open-title = Pista aberta
teach-open-text = Uma pista que mostra, desde o início, onde vai uma peça.
teach-order-either = Qualquer ordem
teach-order-fixed = Só nesta ordem
teach-scene-fits = Cumpre a pista
teach-scene-swapped = Também cumpre: na ordem inversa
teach-scene-apart = Também cumpre: mais afastadas
teach-scene-elsewhere = Também cumpre: em outra posição
teach-scene-gap = Não cumpre a pista: afastadas demais
teach-scene-reversed = Não cumpre a pista: na ordem inversa
teach-scene-split = Não cumpre a pista: posições diferentes
teach-failure-title = Jogadas erradas
teach-failure-text = Você escolhe o que acontece depois de uma jogada errada ao começar um quebra-cabeça, e isso não muda até ele terminar.
teach-failure-example = Um aviso recusa a jogada e deixa você continuar jogando; uma derrota encerra o quebra-cabeça na primeira jogada errada; no modo silencioso, só se verifica quando o tabuleiro está cheio.
note-first-board = Dica: toque numa peça para escolhê-la ou ocultá-la. Os botões ? explicam cada parte.
note-first-warning = Um aviso significa que essa jogada violaria uma pista. Nada foi alterado.
note-dismiss = Entendi
data-tips = Dicas
data-tips-note = Mostre de novo as dicas que você fechou.
data-tips-reset = Mostrar as dicas de novo
data-tips-reset-done = As dicas serão mostradas de novo.
data-stats-note = Remove todas as contagens e todos os tempos, também os que você desligou. Suas configurações e seus conjuntos de peças continuam.
data-stats-clear = Apagar minhas estatísticas
data-stats-cleared = Suas estatísticas foram apagadas.
confirm-stats-title = Apagar suas estatísticas?
confirm-erase-title = Apagar todos os seus dados?
confirm-note = Isto não pode ser desfeito. Se você talvez queira tudo de volta, baixe seus dados antes.
data-erase-note = Isto remove tudo o que está guardado neste navegador. Não alcança os arquivos que você exportou nem as cópias guardadas em outro lugar.

feedback-open = Feedback
feedback-title = Notas de feedback
feedback-help = Anote o que você notar. As notas são guardadas neste navegador enquanto você digita e não são enviadas para lugar nenhum.
feedback-placeholder = Escreva suas notas aqui
feedback-diag-toggle = Resumo de diagnóstico
feedback-diag-help = Nada é enviado automaticamente. Revise o texto exato abaixo antes de copiá-lo ou baixá-lo para anexar a um relato.
feedback-diag-include-seed = Incluir semente do quebra-cabeça (desativado por padrão)
feedback-diag-preview-label = Prévia do resumo de diagnóstico
feedback-diag-copy = Copiar resumo de diagnóstico
feedback-diag-download = Baixar resumo
feedback-diag-copied = Resumo de diagnóstico copiado.
feedback-diag-copy-failed = Não foi possível copiar automaticamente. Selecione o texto acima e copie manualmente.

stats-title = Estatísticas
stats-overall = Todos os quebra-cabeças
stats-by-kind = Por espécie de quebra-cabeça
stats-size = Tabuleiro { $categories }×{ $positions }
stats-time = Tempo jogado
stats-played = Quebra-cabeças jogados
stats-wins = Vitórias
stats-losses = Derrotas
stats-win-rate = Taxa de vitórias
stats-percent = { $percent }%
stats-wrong = Jogadas erradas
stats-flawless = Vitórias sem erros
stats-best = Melhor tempo
stats-average = Tempo médio
stats-total = Tempo total
stats-none = Nenhum ainda
stats-unchecked = Não verificado
stats-empty = Ainda não há quebra-cabeças terminados. Resolva um e ele aparecerá aqui.
stats-note = Só contam os quebra-cabeças terminados. Um que você deixa pela metade não soma nada.
stats-times-note = O melhor tempo e a média são dos quebra-cabeças resolvidos. O tempo jogado conta também os perdidos.
stats-quiet-note = Os quebra-cabeças verificados só quando o tabuleiro fica cheio não contam em vitórias sem erros nem em jogadas erradas.
stats-toggle = Guardar estatísticas
stats-toggle-help = Conta seus quebra-cabeças terminados neste aparelho e põe a página de estatísticas no menu. Quando isto está desligado, nada é contado e a página fica escondida. O que você já tem continua até você apagar em “Seus dados”.
stats-results-toggle = Contar vitórias e derrotas
stats-results-help = Também mostra sua taxa de vitórias, e as jogadas erradas e vitórias sem erros quando uma jogada errada perde o quebra-cabeça.
stats-wrong-toggle = Contar jogadas erradas
stats-wrong-help = Também conta suas vitórias sem erros, sem nenhuma jogada errada.
stats-choose = Você escolhe o que é contado nas Configurações. Os tempos só são guardados enquanto o cronômetro está ligado.

trial-start = Testar um caminho
trial-short = Testar
trial-finish = Encerrar caminho
trial-finish-short = Fim
trial-resume = Voltar ao caminho
trial-active = Testando um caminho
trial-moves =
    { $count ->
        [one] { $count } alteração
       *[other] { $count } alterações
    }
trial-keep = Manter
trial-discard = Descartar
trial-explain = Explicar como testar um caminho
announce-trial-started = Testando um caminho. As jogadas não são verificadas até você mantê-las.
announce-trial-discarded = Caminho testado descartado.
announce-trial-kept = Caminho testado mantido.
cell-trial-answered = { $family }, posição { $position }: { $tile }, teste.
cell-trial-locked = { $family }, posição { $position }: { $tile }, bloqueado no teste.
candidate-trial-hidden = { $tile }, oculto no teste
candidate-trial-locked = { $tile }, oculto antes do teste
candidate-trial-ruled-out = { $tile }, descartado no teste
teach-trial-title = Testar um caminho
teach-trial-text = Teste uma ideia no tabuleiro sem conferir com a solução. Descartar volta ao ponto inicial; manter aplica suas alterações como jogadas reais.
teach-trial-example = Útil quando uma pista «Uma ou outra» deixa dois ramos: teste um ramo, siga as pistas e descarte se chegar a um beco sem saída.

candidate-marked = { $label }, marcado para ocultar
tutorial-list-or = { $first } ou { $last }
tutorial-list-and = { $first } e { $second }
tutorial-at-position = { $a } na posição { $position }
tutorial-reason-directional-after = Se { $a } ficasse na posição { $positions }, { $b } não teria onde ficar à sua direita.
tutorial-reason-directional-after-turned = Se { $a } ficasse na posição { $positions }, { $b } não teria onde ficar abaixo.
tutorial-reason-directional-before = Se { $a } ficasse na posição { $positions }, { $b } não teria onde ficar à sua esquerda.
tutorial-reason-directional-before-turned = Se { $a } ficasse na posição { $positions }, { $b } não teria onde ficar acima.
tutorial-reason-vertical = { $b } não pode ficar na posição { $positions }, e os dois vão juntos, então { $a } também não pode ficar aí.
tutorial-reason-either-subject = Nem { $b } nem { $c } podem ficar na posição { $positions }, então { $a } não pode ficar aí.
tutorial-reason-either-branch = { $b } não pode ficar com { $c }, então precisa ficar com { $a }. Isso não pode acontecer na posição { $positions }.
tutorial-reason-either-other = A posição { $positions } precisa ter { $b } ou { $c }, então não há espaço para { $a }.
tutorial-reason-near = Se { $a } ficasse na posição { $positions }, { $b } não teria lugar bem ao lado.
tutorial-reason-between-middle = Se { $a } ficasse na posição { $positions }, { $b } e { $c } não poderiam ficar nos dois lados.
tutorial-reason-between-outer = Se { $a } ficasse na posição { $positions }, não haveria espaço para { $b } ao lado e { $c } logo adiante.
tutorial-dead-vertical = Não resta nenhuma posição onde { $a } e { $b } possam ficar juntos.
tutorial-dead-clue = Isto não pode mais ser verdade: { $clue }
tutorial-dead-no-place = { $a } não tem mais onde ficar.
tutorial-still-fits = Não descartado: { $a } ainda cabe na posição { $position }, por exemplo com { $others }.
tutorial-not-ruled-out-by-clue = Esta pista não descarta { $a } aí, então ela precisa ficar por enquanto.
tutorial-no-clue-rules-out = Nenhuma pista descarta { $a } aí. Oculte uma peça só quando uma pista mostrar que ela não cabe.
tutorial-suppose-why = { $a } fica com { $b } ou com { $c }, e ainda não dá para saber com qual. Escolha qualquer ramo e veja aonde leva. Nada num teste é definitivo.
tutorial-dead-branch = { $reason } Então { $a } não pode ficar com { $b }.
tutorial-cross-why = { $a } não pode ficar com { $b }, então o outro ramo da pista precisa ser verdadeiro.
tutorial-cross-do = Toque na pista destacada e depois em Riscar { $tile }.
tutorial-unproved-why = { $a } ainda é possível. Risque um ramo só quando ele não puder ser verdadeiro.
tutorial-unproved-do = Toque na pista destacada e depois em Trazer de volta { $tile }.
tutorial-forced-filled = Só restava uma escolha para { $a }, então ela foi preenchida automaticamente.
tutorial-compare-ask = { $a } poderia ficar com qualquer um dos ramos? Confira cada ramo com as outras pistas.
tutorial-compare-solved = { $clues } Então { $a } não pode ficar com { $b }.
tutorial-compare-cant-tell-wrong = Desta vez dá para saber. Combine { $a } com cada ramo por vez e releia as outras pistas.
tutorial-compare-wrong-branch = { $a } ainda é possível. Risque um ramo só quando outra pista o contradisser.

tutorial-welcome-title = Novo por aqui?
tutorial-welcome-text = Aprenda as pistas resolvendo um quebra-cabeça pequeno, com um guia ao seu lado.
tutorial-welcome-start = Começar com um quebra-cabeça guiado
tutorial-welcome-dismiss = Fechar oferta
tutorial-help-title = Aprender jogando
tutorial-help-text = Resolva um quebra-cabeça pequeno com um guia ao seu lado, ou pratique cada tipo de pista separadamente.
tutorial-help-guided = Jogar o quebra-cabeça guiado
tutorial-help-drills = Praticar todas as pistas
tutorial-practice-clue = Praticar esta pista
tutorial-try-in-guided = Testar no quebra-cabeça guiado
tutorial-back-help = Voltar para Como jogar
tutorial-back-setup = Voltar para Novo quebra-cabeça
tutorial-guided-title = Quebra-cabeça guiado
tutorial-drills-title = Prática de pistas
tutorial-coach-label = Guia
tutorial-lesson-label = Lição
tutorial-chapters-label = Tipos de pista
tutorial-round-label = Rodada { $number }
tutorial-how-to-hide = Oculte cada peça marcada com ✕: toque nela e depois em Ocultar.
tutorial-habit-near = Pergunte: com esta peça aqui, existe um lugar livre bem ao lado?
tutorial-habit-directional = Olhe primeiro as duas pontas. A primeira peça nunca fica por último, e a segunda nunca fica primeiro.
tutorial-habit-vertical = Compare as duas peças. Onde uma sai, a outra sai também.
tutorial-habit-either = Procure uma posição onde nenhuma das duas possa ficar. Quando uma sai de vez, a pista vira “mesma posição”.
tutorial-habit-between = A peça do meio nunca fica numa ponta, e as duas de fora ficam sempre a exatamente duas posições uma da outra.
tutorial-verdict-choose = Sim. Isso decorre de: { $clue }
tutorial-verdict-unproved = Está certo, mas nenhuma pista sozinha prova isso ainda. Se foi palpite, desfaça e procure a pista que prova.
tutorial-verdict-wrong-choose = As pistas não colocam essa peça aí. Oculte primeiro o que não cabe, e a resposta é o que sobrar.
tutorial-stage-suppose = Nenhuma pista ajuda sozinha. Hora de testar um caminho
tutorial-stage-dead = Beco sem saída
tutorial-stage-fits = Tudo se encaixa
tutorial-stage-loose = Este caminho não prova nada
tutorial-stage-cross = Agora você sabe algo novo
tutorial-stage-unproved = Nada descarta esse ramo ainda
tutorial-stage-on-path = No caminho: o que se segue?
tutorial-stage-one-branch = Só resta um ramo, então agora é “mesma posição”
tutorial-stage-new-kind = Novo tipo de pista: { $kind }
tutorial-stage-how = Veja como funciona: { $kind }
tutorial-stage-again = { $kind } de novo. O que ela descarta?
tutorial-stage-alone = Sua vez. Qual pista descarta algo agora?
tutorial-alone-tip = Toque numa pista para destacar as peças dela no tabuleiro.
tutorial-suppose-do = Toque na pista destacada e escolha Testar no ramo que preferir.
tutorial-dead-do = Pressione { $finish } e depois { $discard }. Você volta para onde começou.
tutorial-fits-why = Todas as casas estão cheias e todas as pistas valem, então esta é a resposta.
tutorial-fits-do = Pressione { $finish } e depois { $keep }.
tutorial-loose-why = Nada quebrou, mas isso não prova que a ideia é verdadeira. Só um beco sem saída prova algo.
tutorial-loose-do = Pressione { $finish } e depois { $discard }. Depois teste o outro ramo.
tutorial-more-which = Qual pista?
tutorial-more-show = Mostre-me
tutorial-guided-done-text = Cada passo veio de uma pista. Quando nenhuma ajudou sozinha, você testou um caminho.
tutorial-guided-done-drills = Praticar cada tipo de pista
tutorial-drill-title-watch = Veja como funciona
tutorial-drill-title-turn = Sua vez
tutorial-drill-title-alone = Agora sem ajuda
tutorial-drill-task = Oculte todas as peças que esta pista descarta.
tutorial-drill-done = Isso é tudo que esta pista descarta.
tutorial-drill-wrong-choose = Ainda não: esta pista ainda deixa outros lugares para essa peça. Oculte primeiro o que não cabe.
tutorial-drill-next = Próxima
tutorial-drill-again = De novo
tutorial-drill-done-one-title = É assim que funciona { $kind }.
tutorial-drill-done-one-text = Volte e procure uma parecida, ou passe por estas rodadas outra vez.
tutorial-drill-done-all-title = Você conhece cada tipo de pista.
tutorial-drill-done-all-text = Num quebra-cabeça real elas trabalham juntas: o que uma descarta dá trabalho para a próxima. Quando nenhuma ajuda, você pode testar um caminho. O quebra-cabeça guiado mostra como.
tutorial-drill-done-all-guided = Usar num quebra-cabeça pequeno
tutorial-compare-title = Comparar as pistas
tutorial-compare-cant-tell = Ainda não dá para saber
tutorial-compare-one-left = Só resta um ramo, então a pista agora diz “mesma posição”. Não precisa testar um caminho.
tutorial-compare-both-fit-1 = Certo: os dois ramos ainda cabem. Deixe a pista por enquanto e volte quando souber mais.
tutorial-compare-both-fit-2 = Se nenhuma outra pista ajudar também, aí é hora de testar um caminho.
tutorial-broken = Não foi possível carregar esta lição.
