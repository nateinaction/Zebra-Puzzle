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
