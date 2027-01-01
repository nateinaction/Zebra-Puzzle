# Español. Cada frase del juego se construye a partir de este archivo.

title = Rompecabezas de la cebra

tile-subject =
    { $g ->
        [f] La { $name }
       *[m] El { $name }
    }
tile-def =
    { $g ->
        [f] la { $name }
       *[m] el { $name }
    }
tile-of =
    { $g ->
        [f] de la { $name }
       *[m] del { $name }
    }

clue-near = { $a } está al lado { $b_of }.
clue-directional = { $a } está en algún lugar a la izquierda { $b_of }.
clue-directional-turned = { $a } está en algún lugar por encima { $b_of }.
clue-vertical = { $a } está en la misma posición que { $b }.
clue-either = { $a } está en la misma posición que { $b } o { $c }.
clue-between = { $a } está justo entre { $b } y { $c }.
clue-open = { $a } está en la posición { $position }.

warning-unknown = Ese movimiento no es correcto.
won = Lo resolviste.
lost = El rompecabezas está perdido.
failure-warning-only = Avisarme de los movimientos incorrectos
failure-loss-on-fail = Un movimiento incorrecto pierde el rompecabezas
failure-quiet = Comprobar solo cuando el tablero esté lleno

family-animals = Animales
family-fruit = Frutas
family-food = Comida
family-vehicles = Vehículos
family-objects = Objetos
family-sea = Vida marina
family-clothes = Ropa
family-plants = Plantas
family-weather = Clima
family-weapons = Armas
family-birds = Aves
family-occupations = Profesiones
family-flags = Banderas
family-bugs = Insectos
family-farm = Animales de granja
family-wildlife = Fauna salvaje
family-ungulates = Ungulados
family-herbivores = Herbívoros
family-carnivores = Carnívoros
family-mythical = Criaturas míticas
family-halloween = Halloween
family-christmas = Navidad
family-winter = Invierno
family-astronomy = Astronomía
family-moon-phases = Fases de la luna
family-vegetables = Verduras
family-drinks = Bebidas
family-desserts = Postres
family-breakfast = Desayuno
family-handheld = Comida de mano
family-sports = Deportes
family-music = Instrumentos
family-technology = Tecnología
family-health = Salud
family-faces = Caras
family-cat-faces = Caras de gato
family-hands = Gestos con la mano
family-night-out = Noche de fiesta
family-amusement-park = Parque de atracciones
family-office = Oficina
family-street-signs = Señales de tráfico
family-red = Formas rojas
family-blue = Formas azules
family-green = Formas verdes
family-orange = Formas naranjas
family-purple = Formas moradas
family-yellow = Formas amarillas

board-label = Tablero
cell-answered = { $family }, posición { $position }: { $tile }.
cell-given = { $family }, posición { $position }: { $tile }, pista abierta.
cell-open =
    { $family }, posición { $position }: { $count ->
        [one] { $count } candidato
       *[other] { $count } candidatos
    }.
cell-detail = Candidatos: { $tiles }. Pistas que se aplican: { $clues }.
cell-detail-none = No quedan candidatos.
candidate-open = { $tile }, candidato
candidate-in-clue = { $tile }, candidato, en la pista resaltada
candidate-before-in-clue = { $tile }, candidato, la ficha izquierda de la pista resaltada
candidate-after-in-clue = { $tile }, candidato, la ficha derecha de la pista resaltada
candidate-before-in-clue-turned = { $tile }, candidato, la ficha de arriba de la pista resaltada
candidate-after-in-clue-turned = { $tile }, candidato, la ficha de abajo de la pista resaltada
cell-in-clue = { $cell } En la pista resaltada.
cell-before-in-clue = { $cell } La ficha izquierda de la pista resaltada.
cell-after-in-clue = { $cell } La ficha derecha de la pista resaltada.
cell-before-in-clue-turned = { $cell } La ficha de arriba de la pista resaltada.
cell-after-in-clue-turned = { $cell } La ficha de abajo de la pista resaltada.
candidate-hidden = { $tile }, oculto
candidate-ruled-out = { $tile }, usado en otra posición de esta categoría
announce-chosen = { $tile } elegido para { $family }, posición { $position }.
announce-hidden = { $tile } oculto.
announce-restored = { $tile } restaurado.
announce-cleared = Posición { $position } de { $family } vaciada.
announce-refused = No cambió nada.
action-choose = Elegir
action-hide = Ocultar
action-restore = Mostrar
action-clear = Vaciar
action-close = Cerrar
action-cancel = Cancelar
new-puzzle = Nuevo rompecabezas
try-again = Intentar de nuevo
clues-heading = Pistas
puzzle-code = Código del rompecabezas

clue-kind-near = Al lado de
clue-kind-directional = A la izquierda de
clue-kind-directional-turned = Encima de
clue-kind-vertical = Misma posición
clue-kind-either = Una de dos
clue-kind-between = Entre
clue-kind-open = Pista abierta
clue-view-label = Vista de pistas
clue-view-pictures = Imágenes
clue-view-words = Palabras
clue-cross-out = Ocultar
clue-uncross = Mostrar
clue-lit = resaltada
announce-undone = Deshecho: { $what }
announce-clue-hidden = Pista oculta. { $clue }
announce-clue-shown = Pista visible. { $clue }
dock-filters = Filtros
dock-hidden-clues = Pistas ocultas
dock-undo = deshacer
dock-undo-label = Deshacer la última jugada
dock-previous = Pistas anteriores
dock-next = Pistas siguientes
dock-page = { $current } / { $total }
dock-page-label = Página { $current } de { $total }
dock-show-all = Mostrar todas
dock-filter-count = { $remaining } de { $total } pendientes
dock-hidden-count =
    { $count ->
        [one] { $count } pista oculta
       *[other] { $count } pistas ocultas
    }
dock-none-match = Ninguna pista coincide con estos filtros. Vuelve a activar un filtro para ver más.
dock-all-hidden = Todas las pistas están ocultas. Activa «Pistas ocultas» para verlas.
clue-explain = ¿Qué tipo de pista es?
clue-used = oculta
clue-trial-used = oculta de prueba
branch-cross-out = Tachar
branch-restore = Recuperar
branch-cross-out-label = Tachar: { $tile }
branch-restore-label = Recuperar: { $tile }
clue-with-branch-out = { $clue } Tachada: { $tile }.
clue-with-branch-tried-out = { $clue } Tachada de prueba: { $tile }.
clue-with-branch-tried-back = { $clue } Recuperada de prueba: { $tile }.
announce-branch-out = Ficha tachada: { $tile }. { $clue }
announce-branch-restored = Ficha recuperada: { $tile }. { $clue }
branch-try = Probar:
branch-trying = Probando:
branch-try-label = Probar: { $a } = { $b }
branch-trying-label = Probando: { $a } = { $b }
branch-unplaced = Ninguna de las dos fichas está colocada todavía.
branch-together = Las dos fichas están colocadas juntas.
branch-place = Colocar en la posición { $position }: { $tile }
announce-branch-trying = Probando: { $clue }

setup-heading = Nuevo rompecabezas
setup-size = Tamaño del tablero
setup-size-preset-label = Elegir un tamaño del tablero
setup-size-small = Pequeño ({ $categories }×{ $positions })
setup-size-classic = Clásico ({ $categories }×{ $positions })
setup-size-large = Grande ({ $categories }×{ $positions })
setup-categories = Categorías
setup-positions = Posiciones
setup-step-down = { $what }: una menos
setup-step-up = { $what }: una más
setup-categories-most = Hasta { $max } con tus conjuntos de fichas
setup-positions-most = Hasta { $max }
setup-open = Pistas abiertas
setup-open-help = Pistas que revelan dónde va una ficha al empezar. Menos pistas abiertas hacen el rompecabezas más difícil. Como máximo { $max } para este tamaño.
setup-preset-label = Rellenar el número de pistas abiertas
setup-preset-many = Muchas
setup-preset-some = Algunas
setup-preset-none = Ninguna
setup-failure = Cuando haces un movimiento incorrecto
setup-failure-note = Esto no cambia una vez empezado el rompecabezas.
failure-warning-only-help = El movimiento se rechaza con un aviso. Puedes seguir jugando.
failure-loss-on-fail-help = El primer movimiento incorrecto termina el rompecabezas como una derrota.
failure-quiet-help = No se comprueba nada hasta que el tablero esté lleno. Entonces es una victoria o una derrota.
setup-start = Empezar
setup-starting = Creando tu rompecabezas…
setup-error-number = Introduce números enteros para el tamaño y las pistas abiertas.
setup-error-too-few-categories = Un tablero necesita al menos { $min } categorías.
setup-error-too-few-positions = Un tablero necesita al menos { $min } posiciones.
setup-error-too-large = Un tablero puede tener como máximo { $categories } categorías y { $positions } posiciones.
setup-error-too-many-open =
    { $max ->
        [one] Cabe como máximo { $max } pista abierta en este tamaño.
       *[other] Caben como máximo { $max } pistas abiertas en este tamaño.
    }
setup-error-no-puzzle = No se encontró ningún rompecabezas con estos ajustes. Prueba con menos pistas abiertas.
setup-error-internal = Algo salió mal al crear el rompecabezas. Prueba con otros ajustes.

data-heading = Tus datos
data-local-only = Tus datos se guardan solo en este dispositivo, en tu navegador. No se envía nada a ningún sitio. Borrar los datos del navegador los elimina.
data-tilesets = Conjuntos de fichas
data-tilesets-all = Seleccionar todo
data-tilesets-none = Quitar todo
tileset-shapes = Formas de colores
tileset-help = Cada categoría de un tablero sale de uno de los conjuntos que actives.
tileset-most = Bastan para un tablero de hasta { $max } categorías.
tileset-count = { $on } de { $total } activos
tileset-group-creatures = Animales y criaturas
tileset-group-food = Comida y bebida
tileset-group-nature = Naturaleza y estaciones
tileset-group-things = Cosas y lugares
tileset-group-people = Personas y caras
data-export = Exportar
data-export-download = Descargar tus datos
data-export-note = Todo lo de esta página, con tus estadísticas, en un archivo.
data-import = Importar
data-import-label = Pega aquí un archivo exportado
data-import-preview = Vista previa
data-import-apply = Reemplazar mis datos con este archivo
data-import-summary =
    Este archivo contiene { $wins ->
        [one] { $wins } victoria
       *[other] { $wins } victorias
    }, { $losses ->
        [one] { $losses } derrota
       *[other] { $losses } derrotas
    }, { $sets ->
        [one] { $sets } conjunto de fichas
       *[other] { $sets } conjuntos de fichas
    } y { $tips ->
        [one] { $tips } consejo descartado
       *[other] { $tips } consejos descartados
    }. Rompecabezas cronometrados: { $timed }. Aplicarlo reemplaza tus datos actuales.
data-import-done = Tus datos fueron reemplazados.
data-error-malformed = Ese no es un archivo de datos válido: { $detail }
data-error-format = Ese archivo no es un archivo de datos del Rompecabezas de la cebra.
data-error-version = Ese archivo tiene una versión más nueva o desconocida de la sección { $section }.
data-error-invalid = Ese archivo tiene un valor no permitido: { $detail }
data-erase-heading = Borrar
data-erase = Borrar todos mis datos
data-erased = Tus datos se borraron de este dispositivo. Los archivos que exportaste y las copias que tenga otra persona no se ven afectados.
data-notice-unavailable = Tu navegador no permite que esta página guarde datos, así que tus ajustes y totales no se conservarán.
data-notice-unreadable = No se pudieron leer los datos guardados, así que se usan los valores por defecto. Importar un archivo o terminar un rompecabezas los reemplazará.
data-notice-save-failed = No se pudieron guardar tus datos en este dispositivo.
setup-error-tiles = Un tablero con { $needed } categorías necesita otras tantas familias que se puedan jugar juntas. Los conjuntos de fichas activados solo ofrecen { $available }.
tileset-short-title = Estos conjuntos de fichas no pueden llenar el tablero
tileset-clash = Los conjuntos que comparten una ficha nunca están en el mismo tablero:
tileset-pair = { $first } y { $second }
tileset-clash-more =
    { $count ->
        [one] Y { $count } par más
       *[other] Y { $count } pares más
    }
tileset-not-with = No en un tablero con: { $sets }
tileset-enable-all = Activar todos los conjuntos
tileset-choose = Elegir conjuntos de fichas

menu-label = Menú
menu-settings = Ajustes
settings-title = Ajustes
settings-appearance = Apariencia
settings-play = Mientras juegas
settings-stats = Estadísticas
theme-label = Tema
theme-system = Igual que mi dispositivo
theme-light = Claro
theme-dark = Oscuro
language-label = Idioma

sound-label = Sonido
volume-label = Volumen
volume-percent = { $percent } %
timer-toggle = Medir el tiempo de mis rompecabezas
timer-help = Muestra cuánto tiempo llevas jugando y guarda tu mejor tiempo, tu promedio y tu total para cada clase de rompecabezas. No se mide un rompecabezas ya empezado. Al apagar el cronómetro se esconden tus tiempos; puedes borrarlos en «Tus datos».
timer-value = Tiempo: { $time }
timer-average = Promedio para esta clase de rompecabezas: { $time }

help-open = Cómo se juega
help-label = Ayuda: { $topic }
help-close = Cerrar
help-example = Ejemplo
help-for-example = Por ejemplo:
help-position-line = { $tile }: posición { $position }
help-page-title = Cómo se juega
back-to-puzzle = Volver al rompecabezas
teach-goal-title = El objetivo
teach-goal-text = Coloca cada ficha de modo que cada categoría tenga cada ficha exactamente una vez, usando las pistas para deducir dónde va cada una.
teach-goal-example = Un tablero resuelto tiene cada ficha exactamente una vez en cada categoría, y todas las pistas se cumplen.
teach-board-title = Usar el tablero
teach-board-text = Toca una ficha dentro de una celda para elegirla para esa celda o para ocultarla; tócala otra vez para deshacerlo.
teach-board-example = Aquí una ficha está elegida en una celda y el resto de su categoría sigue sin decidir.
teach-near-title = Al lado de
teach-near-text = Dos fichas están en posiciones vecinas, en cualquier orden.
teach-directional-title = A la izquierda de
teach-directional-text = Una ficha está en algún lugar a la izquierda de la otra, no necesariamente justo al lado. Mientras la pista está resaltada, la ficha izquierda apunta a la izquierda y la derecha, a la derecha.
teach-directional-title-turned = Encima de
teach-directional-text-turned = Una ficha está en algún lugar por encima de la otra, no necesariamente justo al lado. Mientras la pista está resaltada, la ficha de arriba apunta hacia arriba y la de abajo, hacia abajo.
teach-vertical-title = Misma posición
teach-vertical-text = Dos fichas de categorías distintas están en la misma posición, una encima de la otra.
teach-vertical-text-turned = Dos fichas de categorías distintas están en la misma posición, una al lado de la otra.
teach-either-title = Una de dos
teach-either-text = Una ficha está en la misma posición que una de dos fichas de otra categoría. Cuando descartes una, táchala: la pista dirá solo lo que queda.
teach-between-title = Entre
teach-between-text = Una ficha está exactamente entre otras dos, a una posición de cada una. Las dos de los lados pueden ir en cualquier orden.
teach-open-title = Pista abierta
teach-open-text = Una pista que muestra dónde va una ficha desde el principio.
teach-order-either = Cualquier orden
teach-order-fixed = Solo en este orden
teach-scene-fits = Cumple la pista
teach-scene-swapped = También cumple: en el orden contrario
teach-scene-apart = También cumple: más separadas
teach-scene-elsewhere = También cumple: en otra posición
teach-scene-gap = No cumple la pista: demasiado separadas
teach-scene-reversed = No cumple la pista: en el orden contrario
teach-scene-split = No cumple la pista: posiciones distintas
teach-failure-title = Movimientos incorrectos
teach-failure-text = Tú eliges qué pasa después de un movimiento incorrecto al empezar un rompecabezas, y no cambia hasta que termina.
teach-failure-example = Un aviso rechaza el movimiento y te deja seguir jugando; una derrota termina el rompecabezas al primer movimiento incorrecto; en silencio solo se comprueba cuando el tablero está lleno.
note-first-board = Consejo: toca una ficha para elegirla u ocultarla. Los botones ? explican cada parte.
note-first-warning = Un aviso significa que ese movimiento rompería una pista. No se cambió nada.
note-dismiss = Entendido
data-tips = Consejos
data-tips-note = Vuelve a mostrar los consejos que cerraste.
data-tips-reset = Mostrar los consejos otra vez
data-tips-reset-done = Los consejos se mostrarán otra vez.
data-stats-note = Elimina todas las cuentas y todos los tiempos, también los que tienes apagados. Tus ajustes y conjuntos de fichas se conservan.
data-stats-clear = Borrar mis estadísticas
data-stats-cleared = Tus estadísticas se borraron.
confirm-stats-title = ¿Borrar tus estadísticas?
confirm-erase-title = ¿Borrar todos tus datos?
confirm-note = Esto no se puede deshacer. Si quizá los quieras recuperar, descarga antes tus datos.
data-erase-note = Esto elimina todo lo guardado en este navegador. No alcanza los archivos que exportaste ni las copias guardadas en otro sitio.

feedback-open = Comentarios
feedback-title = Notas de comentarios
feedback-help = Anota lo que notes. Las notas se guardan en este navegador mientras escribes y no se envían a ningún sitio.
feedback-placeholder = Escribe tus notas aquí
feedback-diag-toggle = Resumen de diagnóstico
feedback-diag-help = No se envía nada automáticamente. Revisa el texto exacto de abajo antes de copiarlo o descargarlo para adjuntarlo a un informe.
feedback-diag-include-seed = Incluir semilla del rompecabezas (desactivado por defecto)
feedback-diag-preview-label = Vista previa del resumen de diagnóstico
feedback-diag-copy = Copiar resumen de diagnóstico
feedback-diag-download = Descargar resumen
feedback-diag-copied = Resumen de diagnóstico copiado.
feedback-diag-copy-failed = No se pudo copiar automáticamente. Selecciona el texto de arriba y cópialo manualmente.

stats-title = Estadísticas
stats-overall = Todos los rompecabezas
stats-by-kind = Por clase de rompecabezas
stats-size = Tablero de { $categories }×{ $positions }
stats-time = Tiempo jugado
stats-played = Rompecabezas jugados
stats-wins = Victorias
stats-losses = Derrotas
stats-win-rate = Porcentaje de victorias
stats-percent = { $percent } %
stats-wrong = Movimientos incorrectos
stats-flawless = Victorias sin fallos
stats-best = Mejor tiempo
stats-average = Tiempo promedio
stats-total = Tiempo total
stats-none = Aún ninguno
stats-unchecked = Sin revisar
stats-empty = Aún no hay rompecabezas terminados. Resuelve uno y aparecerá aquí.
stats-note = Solo cuentan los rompecabezas terminados. Uno que dejas a medias no suma nada.
stats-times-note = El mejor tiempo y el promedio son de los rompecabezas resueltos. El tiempo jugado cuenta también los perdidos.
stats-quiet-note = Los rompecabezas que solo se comprueban al llenar el tablero no cuentan en victorias sin fallos ni en movimientos incorrectos.
stats-toggle = Guardar estadísticas
stats-toggle-help = Cuenta tus rompecabezas terminados en este dispositivo y añade la página de estadísticas al menú. Si está apagado, no se cuenta nada y la página se esconde. Lo que ya tienes se conserva hasta que lo borres en «Tus datos».
stats-results-toggle = Contar victorias y derrotas
stats-results-help = También da tu porcentaje de victorias, y los movimientos incorrectos y victorias sin fallos cuando un movimiento incorrecto pierde el rompecabezas.
stats-wrong-toggle = Contar movimientos incorrectos
stats-wrong-help = También cuenta tus victorias sin fallos, sin ningún movimiento incorrecto.
stats-choose = Tú eliges qué se cuenta en Ajustes. Los tiempos solo se guardan mientras el cronómetro está encendido.

trial-start = Probar un camino
trial-short = Probar
trial-finish = Terminar camino
trial-finish-short = Fin
trial-resume = Volver al camino
trial-active = Probando un camino
trial-moves =
    { $count ->
        [one] { $count } cambio
       *[other] { $count } cambios
    }
trial-keep = Mantener
trial-discard = Descartar
trial-explain = Explicar cómo probar un camino
announce-trial-started = Probando un camino. Los movimientos no se comprueban hasta que los mantengas.
announce-trial-discarded = Se descartó el camino probado.
announce-trial-kept = Se mantuvo el camino probado.
cell-trial-answered = { $family }, posición { $position }: { $tile }, de prueba.
cell-trial-locked = { $family }, posición { $position }: { $tile }, bloqueado de prueba.
candidate-trial-hidden = { $tile }, oculto de prueba
candidate-trial-locked = { $tile }, oculto antes de probar
candidate-trial-ruled-out = { $tile }, descartado de prueba
teach-trial-title = Probar un camino
teach-trial-text = Pon a prueba una idea en el tablero sin comprobarla contra la solución. Descartar vuelve al punto de partida; mantener aplica tus cambios como movimientos reales.
teach-trial-example = Muy útil cuando una pista «Una de dos» deja dos ramas: prueba una rama, sigue las pistas y descártala si llega a un callejón sin salida.

candidate-marked = { $label }, marcado para ocultar
tutorial-list-or = { $first } o { $last }
tutorial-list-and = { $first } y { $second }
tutorial-at-position = { $a } en la posición { $position }
tutorial-reason-directional-after = Si { $a } estuviera en la posición { $positions }, { $b } no tendría sitio a su derecha.
tutorial-reason-directional-after-turned = Si { $a } estuviera en la posición { $positions }, { $b } no tendría sitio por debajo.
tutorial-reason-directional-before = Si { $a } estuviera en la posición { $positions }, { $b } no tendría sitio a su izquierda.
tutorial-reason-directional-before-turned = Si { $a } estuviera en la posición { $positions }, { $b } no tendría sitio por encima.
tutorial-reason-vertical = { $b } no puede estar en la posición { $positions }, y van juntas, así que { $a } tampoco puede estar ahí.
tutorial-reason-either-subject = Ni { $b } ni { $c } pueden estar en la posición { $positions }, así que { $a } no puede estar ahí.
tutorial-reason-either-branch = { $b } no puede ir con { $c }, así que debe ir con { $a }. Eso no puede ocurrir en la posición { $positions }.
tutorial-reason-either-other = La posición { $positions } debe llevar { $b } o { $c }, así que no hay sitio para { $a }.
tutorial-reason-near = Si { $a } estuviera en la posición { $positions }, { $b } no tendría ningún sitio justo al lado.
tutorial-reason-between-middle = Si { $a } estuviera en la posición { $positions }, { $b } y { $c } no podrían quedar a ambos lados.
tutorial-reason-between-outer = Si { $a } estuviera en la posición { $positions }, no habría sitio para { $b } a su lado y { $c } justo después.
tutorial-dead-vertical = No queda ninguna posición donde { $a } y { $b } puedan ir juntas.
tutorial-dead-clue = Esto ya no puede cumplirse: { $clue }
tutorial-dead-no-place = { $a } no tiene dónde ir.
tutorial-still-fits = No queda descartado: { $a } aún encaja en la posición { $position }, por ejemplo con { $others }.
tutorial-not-ruled-out-by-clue = Esta pista no descarta { $a } ahí, así que por ahora debe quedarse.
tutorial-no-clue-rules-out = Ninguna pista descarta { $a } ahí. Oculta una ficha solo cuando una pista demuestre que no encaja.
tutorial-suppose-why = { $a } va con { $b } o con { $c }, y aún no se sabe con cuál. Elige cualquiera de las dos ramas y mira a dónde lleva. En un camino de prueba nada es definitivo.
tutorial-dead-branch = { $reason } Así que { $a } no puede ir con { $b }.
tutorial-cross-why = { $a } no puede ir con { $b }, así que la otra rama de la pista debe ser cierta.
tutorial-cross-do = Toca la pista resaltada y luego Tachar { $tile }.
tutorial-unproved-why = { $a } aún es posible. Tacha una rama solo cuando no pueda ser cierta.
tutorial-unproved-do = Toca la pista resaltada y luego Recuperar { $tile }.
tutorial-forced-filled = Solo quedaba una opción para { $a }, así que se colocó automáticamente.
tutorial-compare-ask = ¿Podría { $a } ir con cualquiera de las dos ramas? Comprueba cada rama con las demás pistas.
tutorial-compare-solved = { $clues } Así que { $a } no puede ir con { $b }.
tutorial-compare-cant-tell-wrong = Esta vez sí se puede saber. Empareja { $a } con cada rama por turno y vuelve a leer las demás pistas.
tutorial-compare-wrong-branch = { $a } aún es posible. Tacha una rama solo cuando otra pista la contradiga.

tutorial-welcome-title = ¿Primera vez aquí?
tutorial-welcome-text = Aprende las pistas resolviendo un rompecabezas pequeño, con un guía a tu lado.
tutorial-welcome-start = Empezar con un rompecabezas guiado
tutorial-welcome-dismiss = Cerrar oferta
tutorial-help-title = Aprende jugando
tutorial-help-text = Resuelve un rompecabezas pequeño con un guía a tu lado, o practica cada tipo de pista por separado.
tutorial-help-guided = Jugar el rompecabezas guiado
tutorial-help-drills = Practicar todas las pistas
tutorial-practice-clue = Practicar esta pista
tutorial-try-in-guided = Probar uno en el rompecabezas guiado
tutorial-back-help = Volver a Cómo jugar
tutorial-back-setup = Volver a Nuevo rompecabezas
tutorial-guided-title = Rompecabezas guiado
tutorial-drills-title = Práctica de pistas
tutorial-coach-label = Guía
tutorial-lesson-label = Lección
tutorial-chapters-label = Tipos de pista
tutorial-round-label = Ronda { $number }
tutorial-how-to-hide = Oculta cada ficha marcada con ✕: tócala y pulsa Ocultar.
tutorial-habit-near = Pregunta: si esta ficha está aquí, ¿hay un lugar libre justo al lado?
tutorial-habit-directional = Revisa primero los extremos. La primera ficha nunca puede ir al final, y la segunda nunca puede ir al principio.
tutorial-habit-vertical = Compara las dos fichas. Donde una queda fuera, la otra también.
tutorial-habit-either = Busca una posición donde ninguna de las dos pueda ir. Cuando una queda descartada, la pista pasa a ser «misma posición».
tutorial-habit-between = La ficha del centro nunca puede ir en un extremo, y las dos de fuera están siempre a dos posiciones de distancia.
tutorial-verdict-choose = Sí. Eso se deduce de: { $clue }
tutorial-verdict-unproved = Es correcto, pero ninguna pista por sí sola lo demuestra todavía. Si fue una corazonada, deshazlo y busca la pista que lo pruebe.
tutorial-verdict-wrong-choose = Las pistas no colocan esa ficha ahí. Oculta primero lo que no encaja y la respuesta será lo que quede.
tutorial-stage-suppose = Ninguna pista ayuda por sí sola. Hora de probar un camino
tutorial-stage-dead = Callejón sin salida
tutorial-stage-fits = Todo encaja
tutorial-stage-loose = Este camino no demuestra nada
tutorial-stage-cross = Ahora sabes algo nuevo
tutorial-stage-unproved = Todavía nada descarta esa rama
tutorial-stage-on-path = En el camino: ¿qué se deduce?
tutorial-stage-one-branch = Solo queda una rama, así que ahora es «misma posición»
tutorial-stage-new-kind = Nuevo tipo de pista: { $kind }
tutorial-stage-how = Así funciona: { $kind }
tutorial-stage-again = { $kind } otra vez. ¿Qué descarta?
tutorial-stage-alone = Tu turno. ¿Qué pista descarta algo ahora?
tutorial-alone-tip = Toca una pista para resaltar sus fichas en el tablero.
tutorial-suppose-do = Toca la pista resaltada y pulsa Probar en la rama que elijas.
tutorial-dead-do = Pulsa { $finish } y luego { $discard }. Volverás a donde empezaste.
tutorial-fits-why = Todas las casillas están llenas y todas las pistas se cumplen, así que esta es la solución.
tutorial-fits-do = Pulsa { $finish } y luego { $keep }.
tutorial-loose-why = Nada se rompió, pero eso no demuestra que la idea sea cierta. Solo un callejón sin salida demuestra algo.
tutorial-loose-do = Pulsa { $finish } y luego { $discard }. Después prueba la otra rama.
tutorial-more-which = ¿Qué pista?
tutorial-more-show = Muéstrame
tutorial-guided-done-text = Cada paso salió de una pista. Cuando ninguna ayudó por sí sola, probaste un camino.
tutorial-guided-done-drills = Practicar cada tipo de pista
tutorial-drill-title-watch = Mira cómo funciona
tutorial-drill-title-turn = Tu turno
tutorial-drill-title-alone = Ahora sin ayuda
tutorial-drill-task = Oculta todas las fichas que esta pista descarta.
tutorial-drill-done = Eso es todo lo que esta pista descarta.
tutorial-drill-wrong-choose = Aún no: esta pista todavía deja otros sitios para esa ficha. Oculta primero lo que no encaja.
tutorial-drill-next = Siguiente
tutorial-drill-again = Otra vez
tutorial-drill-done-one-title = Así funciona { $kind }.
tutorial-drill-done-one-text = Vuelve atrás y busca una parecida, o repasa estas rondas de nuevo.
tutorial-drill-done-all-title = Ya conoces todos los tipos de pista.
tutorial-drill-done-all-text = En un rompecabezas real trabajan juntas: lo que descarta una le da trabajo a la siguiente. Cuando ninguna ayuda, puedes probar un camino. El rompecabezas guiado muestra cómo.
tutorial-drill-done-all-guided = Úsalas en un rompecabezas pequeño
tutorial-compare-title = Compara las pistas
tutorial-compare-cant-tell = Aún no se puede saber
tutorial-compare-one-left = Solo queda una rama, así que la pista ahora dice «misma posición». No hace falta probar un camino.
tutorial-compare-both-fit-1 = Bien: ambas ramas siguen encajando. Deja esta pista por ahora y vuelve cuando sepas más.
tutorial-compare-both-fit-2 = Si ninguna otra pista ayuda tampoco, es el momento de probar un camino.
tutorial-broken = No se pudo cargar esta lección.
