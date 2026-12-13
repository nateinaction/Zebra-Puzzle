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
clue-vertical = { $a } está en la misma posición que { $b }.
clue-between = { $a } está justo entre { $b } y { $c }.
clue-open = { $a } está en la posición { $position }.

warning-broken = Ese movimiento rompe la pista { $number }: { $clue }
warning-unknown = Ese movimiento no es correcto.
won = Lo resolviste.
lost = El rompecabezas está perdido. Se muestra la solución.
failure-warning-only = Avisarme de los movimientos incorrectos
failure-loss-on-fail = Un movimiento incorrecto pierde el rompecabezas
failure-quiet = Comprobar solo cuando el tablero esté lleno

family-animals = Animales
family-fruit = Frutas
family-food = Comida
family-vehicles = Vehículos
family-nature = Naturaleza
family-objects = Objetos
family-sea = Vida marina
family-clothes = Ropa
family-red = Formas rojas
family-blue = Formas azules
family-green = Formas verdes
family-orange = Formas naranjas
family-purple = Formas moradas
family-yellow = Formas amarillas

board-label = Tablero
cell-answered = { $family }, posición { $position }: { $tile }.
cell-given = { $family }, posición { $position }: { $tile }, dado.
cell-open = { $family }, posición { $position }: { $count } candidatos.
cell-detail = Candidatos: { $tiles }. Pistas que se aplican: { $clues }.
cell-detail-none = No quedan candidatos.
candidate-open = { $tile }, candidato
candidate-hidden = { $tile }, oculto
candidate-ruled-out = { $tile }, usado en otra posición de esta fila
announce-chosen = { $tile } elegido para { $family }, posición { $position }.
announce-hidden = { $tile } oculto.
announce-restored = { $tile } restaurado.
announce-cleared = Posición { $position } de { $family } vaciada.
announce-refused = No cambió nada.
action-choose = Elegir
action-hide = Ocultar
action-restore = Restaurar
action-clear = Vaciar
action-close = Cerrar
new-puzzle = Nuevo rompecabezas
clues-heading = Pistas
solution-heading = Solución
puzzle-code = Código del rompecabezas

clue-kind-near = Al lado de
clue-kind-directional = A la izquierda de
clue-kind-vertical = Misma posición
clue-kind-between = Entre
clue-kind-open = Posición dada
clue-view-label = Vista de pistas
clue-view-pictures = Imágenes
clue-view-words = Palabras
clue-mark-used = Marcar como usada
clue-unmark-used = Desmarcar
clue-used = usada
clue-broken = rota

setup-heading = Nuevo rompecabezas
setup-size = Tamaño del tablero
setup-categories = Filas (categorías)
setup-positions = Columnas (posiciones)
setup-open = Posiciones dadas
setup-open-help = Posiciones reveladas al empezar. Menos posiciones dadas hacen el rompecabezas más difícil. Como máximo { $max } para este tamaño.
setup-preset-label = Rellenar el número de posiciones dadas
setup-preset-many = Muchas
setup-preset-some = Algunas
setup-preset-none = Ninguna
setup-failure = Cuando haces un movimiento incorrecto
setup-failure-note = Esto no cambia una vez empezado el rompecabezas.
failure-warning-only-help = El movimiento se rechaza y un aviso indica la pista que rompe. Puedes seguir jugando.
failure-loss-on-fail-help = El primer movimiento incorrecto termina el rompecabezas como una derrota y se muestra la solución.
failure-quiet-help = No se comprueba nada hasta que el tablero esté lleno. Entonces es una victoria o una derrota.
setup-start = Empezar
setup-error-number = Introduce números enteros para el tamaño y las posiciones dadas.
setup-error-too-few-categories = Un tablero necesita al menos { $min } filas.
setup-error-too-few-positions = Un tablero necesita al menos { $min } columnas.
setup-error-too-large = Un tablero puede tener como máximo { $max } filas y { $max } columnas.
setup-error-too-many-open = Caben como máximo { $max } posiciones dadas en este tamaño.
setup-error-no-puzzle = No se encontró ningún rompecabezas con estos ajustes. Prueba con menos posiciones dadas.
setup-error-internal = Algo salió mal al crear el rompecabezas. Prueba con otros ajustes.

data-heading = Tus datos
data-local-only = Tus datos se guardan solo en este dispositivo, en tu navegador. No se envía nada a ningún sitio. Borrar los datos del navegador los elimina.
data-totals = Totales
data-totals-empty = Aún no hay rompecabezas terminados. Los abandonados no cuentan.
data-totals-row = { $kind }: { $wins } ganados, { $losses } perdidos
data-difficulty = Dificultad inicial
data-frozen = Mantener mi número inicial de posiciones dadas como está
data-tilesets = Conjuntos de fichas
tileset-emoji = Emojis
tileset-shapes = Formas de colores
data-export = Exportar
data-export-download = Descargar tus datos
data-export-note = Un archivo con todas las secciones y su versión.
data-import = Importar
data-import-label = Pega aquí un archivo exportado
data-import-preview = Vista previa
data-import-apply = Reemplazar mis datos con este archivo
data-import-summary = Este archivo contiene { $wins } victorias, { $losses } derrotas, { $sizes } tamaños de tablero recordados, { $sets } conjuntos de fichas y { $tips } consejos descartados. Aplicarlo reemplaza tus datos actuales.
data-import-done = Tus datos fueron reemplazados.
data-error-malformed = Ese no es un archivo de datos válido: { $detail }
data-error-format = Ese archivo no es un archivo de datos del Rompecabezas de la cebra.
data-error-version = Ese archivo tiene una versión más nueva o desconocida de la sección { $section }.
data-error-invalid = Ese archivo tiene un valor no permitido: { $detail }
data-erase = Borrar todos mis datos
data-erased = Tus datos fueron borrados.
data-notice-unavailable = Tu navegador no permite que esta página guarde datos, así que tus ajustes y totales no se conservarán.
data-notice-unreadable = No se pudieron leer los datos guardados, así que se usan los valores por defecto. Importar un archivo o terminar un rompecabezas los reemplazará.
data-notice-save-failed = No se pudieron guardar tus datos en este dispositivo.
setup-error-tiles = Activa más conjuntos de fichas: este tablero necesita { $needed } familias y hay { $available } activadas.

toolbar-label = Apariencia e idioma
theme-label = Tema
theme-system = Igual que mi dispositivo
theme-light = Claro
theme-dark = Oscuro
language-label = Idioma

sound-label = Sonido
volume-label = Volumen
