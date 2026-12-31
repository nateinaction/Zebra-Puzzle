# Français. Chaque phrase du jeu est construite à partir de ce fichier.
# Un nom qui commence par une voyelle ou un h muet (l'ours) a le genre « e » :
# l'article s'élide, quel que soit le genre.

title = Puzzle du zèbre

tile-subject =
    { $g ->
        [e] L'{ $name }
        [f] La { $name }
       *[m] Le { $name }
    }
tile-def =
    { $g ->
        [e] l'{ $name }
        [f] la { $name }
       *[m] le { $name }
    }
tile-of =
    { $g ->
        [e] de l'{ $name }
        [f] de la { $name }
       *[m] du { $name }
    }

clue-near = { $a } est à côté { $b_of }.
clue-directional = { $a } est quelque part à gauche { $b_of }.
clue-directional-turned = { $a } est quelque part au-dessus { $b_of }.
clue-vertical = { $a } est dans la même position que { $b }.
clue-either = { $a } est dans la même position que { $b } ou { $c }.
clue-between = { $a } est juste entre { $b } et { $c }.
clue-open = { $a } est en position { $position }.

warning-unknown = Ce coup n'est pas correct.
won = Vous avez résolu le puzzle.
lost = Le puzzle est perdu.
failure-warning-only = M'avertir des coups incorrects
failure-loss-on-fail = Un coup incorrect fait perdre le puzzle
failure-quiet = Vérifier seulement quand le plateau est plein

family-animals = Animaux
family-fruit = Fruits
family-food = Nourriture
family-vehicles = Véhicules
family-objects = Objets
family-sea = Vie marine
family-clothes = Vêtements
family-plants = Plantes
family-weather = Météo
family-weapons = Armes
family-birds = Oiseaux
family-occupations = Métiers
family-flags = Drapeaux
family-bugs = Insectes
family-farm = Animaux de la ferme
family-wildlife = Faune sauvage
family-ungulates = Ongulés
family-herbivores = Herbivores
family-carnivores = Carnivores
family-mythical = Créatures mythiques
family-halloween = Halloween
family-christmas = Noël
family-winter = Hiver
family-astronomy = Astronomie
family-moon-phases = Phases de la lune
family-vegetables = Légumes
family-drinks = Boissons
family-desserts = Desserts
family-breakfast = Petit-déjeuner
family-handheld = Street food
family-sports = Sports
family-music = Instruments
family-technology = Technologie
family-health = Santé
family-faces = Visages
family-cat-faces = Têtes de chat
family-hands = Gestes de la main
family-night-out = Soirée
family-amusement-park = Parc d'attractions
family-office = Bureau
family-street-signs = Panneaux routiers
family-red = Formes rouges
family-blue = Formes bleues
family-green = Formes vertes
family-orange = Formes orange
family-purple = Formes violettes
family-yellow = Formes jaunes

board-label = Plateau
cell-answered = { $family }, position { $position } : { $tile }.
cell-given = { $family }, position { $position } : { $tile }, indice ouvert.
cell-open =
    { $family }, position { $position } : { $count ->
        [one] { $count } candidat
       *[other] { $count } candidats
    }.
cell-detail = Candidats : { $tiles }. Indices qui s'appliquent : { $clues }.
cell-detail-none = Il ne reste aucun candidat.
candidate-open = { $tile }, candidat
candidate-in-clue = { $tile }, candidat, dans l'indice surligné
candidate-before-in-clue = { $tile }, candidat, la tuile de gauche de l'indice surligné
candidate-after-in-clue = { $tile }, candidat, la tuile de droite de l'indice surligné
candidate-before-in-clue-turned = { $tile }, candidat, la tuile du haut de l'indice surligné
candidate-after-in-clue-turned = { $tile }, candidat, la tuile du bas de l'indice surligné
cell-in-clue = { $cell } Dans l'indice surligné.
cell-before-in-clue = { $cell } La tuile de gauche de l'indice surligné.
cell-after-in-clue = { $cell } La tuile de droite de l'indice surligné.
cell-before-in-clue-turned = { $cell } La tuile du haut de l'indice surligné.
cell-after-in-clue-turned = { $cell } La tuile du bas de l'indice surligné.
candidate-hidden = { $tile }, masqué
candidate-ruled-out = { $tile }, utilisé ailleurs dans cette catégorie
announce-chosen = { $tile } choisi pour { $family }, position { $position }.
announce-hidden = { $tile } masqué.
announce-restored = { $tile } rétabli.
announce-cleared = Position { $position } de { $family } vidée.
announce-refused = Rien n'a changé.
action-choose = Choisir
action-hide = Masquer
action-restore = Afficher
action-clear = Vider
action-close = Fermer
action-cancel = Annuler
new-puzzle = Nouveau puzzle
try-again = Réessayer
clues-heading = Indices
puzzle-code = Code du puzzle

clue-kind-near = À côté de
clue-kind-directional = À gauche de
clue-kind-directional-turned = Au-dessus de
clue-kind-vertical = Même position
clue-kind-either = L'un ou l'autre
clue-kind-between = Entre
clue-kind-open = Indice ouvert
clue-view-label = Affichage des indices
clue-view-pictures = Images
clue-view-words = Mots
clue-cross-out = Masquer
clue-uncross = Afficher
clue-lit = surligné
announce-undone = Annulé : { $what }
announce-clue-hidden = Indice masqué. { $clue }
announce-clue-shown = Indice affiché. { $clue }
dock-filters = Filtres
dock-hidden-clues = Indices masqués
dock-undo = annuler
dock-undo-label = Annuler le dernier coup
dock-previous = Indices précédents
dock-next = Indices suivants
dock-page = { $current } / { $total }
dock-page-label = Page { $current } sur { $total }
dock-show-all = Tout afficher
dock-filter-count = { $remaining } sur { $total } restants
dock-hidden-count =
    { $count ->
        [one] { $count } indice masqué
       *[other] { $count } indices masqués
    }
dock-none-match = Aucun indice ne correspond à ces filtres. Réactivez un filtre pour en voir davantage.
dock-all-hidden = Tous les indices sont masqués. Activez « Indices masqués » pour les voir.
clue-explain = De quel type d’indice s’agit-il ?
clue-used = masqué
clue-trial-used = masqué à l'essai
branch-cross-out = Barrer
branch-restore = Rétablir
branch-cross-out-label = Barrer : { $tile }
branch-restore-label = Rétablir : { $tile }
clue-with-branch-out = { $clue } Barrée : { $tile }.
clue-with-branch-tried-out = { $clue } Barrée à l'essai : { $tile }.
clue-with-branch-tried-back = { $clue } Rétablie à l'essai : { $tile }.
announce-branch-out = Tuile barrée : { $tile }. { $clue }
announce-branch-restored = Tuile rétablie : { $tile }. { $clue }
branch-try = Essayer :
branch-trying = Essai :
branch-try-label = Essayer : { $a } = { $b }
branch-trying-label = Essai : { $a } = { $b }
branch-unplaced = Aucune des deux tuiles n'est encore placée.
branch-together = Les deux tuiles sont placées ensemble.
branch-place = Placer en position { $position } : { $tile }
announce-branch-trying = Essai : { $clue }

setup-heading = Nouveau puzzle
setup-size = Taille du plateau
setup-size-preset-label = Choisir une taille du plateau
setup-size-small = Petit ({ $categories }×{ $positions })
setup-size-classic = Classique ({ $categories }×{ $positions })
setup-size-large = Grand ({ $categories }×{ $positions })
setup-categories = Catégories
setup-positions = Positions
setup-step-down = { $what } : une de moins
setup-step-up = { $what } : une de plus
setup-categories-most = Jusqu’à { $max } avec vos jeux de tuiles
setup-positions-most = Jusqu’à { $max }
setup-open = Indices ouverts
setup-open-help = Des indices qui révèlent dès le départ où va une tuile. Moins d'indices ouverts rendent le puzzle plus difficile. Au plus { $max } pour cette taille de plateau.
setup-preset-label = Remplir le nombre d'indices ouverts
setup-preset-many = Beaucoup
setup-preset-some = Quelques-uns
setup-preset-none = Aucun
setup-failure = Quand vous faites un coup incorrect
setup-failure-note = Ce choix ne change plus une fois le puzzle commencé.
failure-warning-only-help = Le coup est refusé avec un avertissement. Vous pouvez continuer à jouer.
failure-loss-on-fail-help = Le premier coup incorrect termine le puzzle par une défaite.
failure-quiet-help = Rien n'est vérifié tant que le plateau n'est pas plein. Ensuite, c'est une victoire ou une défaite.
setup-start = Commencer
setup-starting = Création de votre puzzle…
setup-error-number = Saisissez des nombres entiers pour la taille et les indices ouverts.
setup-error-too-few-categories = Un plateau a besoin d'au moins { $min } catégories.
setup-error-too-few-positions = Un plateau a besoin d'au moins { $min } positions.
setup-error-too-large = Un plateau peut avoir au plus { $categories } catégories et { $positions } positions.
setup-error-too-many-open =
    { $max ->
        [one] Au plus { $max } indice ouvert tient dans cette taille de plateau.
       *[other] Au plus { $max } indices ouverts tiennent dans cette taille de plateau.
    }
setup-error-no-puzzle = Aucun puzzle n'a été trouvé avec ces réglages. Essayez moins d'indices ouverts.
setup-error-internal = Un problème est survenu lors de la création du puzzle. Essayez d'autres réglages.

data-heading = Vos données
data-local-only = Vos données sont stockées uniquement sur cet appareil, dans votre navigateur. Rien n'est envoyé nulle part. Effacer les données du navigateur les supprime.
data-tilesets = Jeux de tuiles
data-tilesets-all = Tout sélectionner
data-tilesets-none = Tout désélectionner
tileset-shapes = Formes colorées
tileset-help = Chaque catégorie d'un plateau vient d'un des jeux que vous activez.
tileset-most = De quoi remplir un plateau de { $max } catégories au plus.
tileset-count = { $on } sur { $total } activés
tileset-group-creatures = Animaux et créatures
tileset-group-food = Nourriture et boissons
tileset-group-nature = Nature et saisons
tileset-group-things = Objets et lieux
tileset-group-people = Gens et visages
data-export = Exporter
data-export-download = Télécharger vos données
data-export-note = Tout ce que contient cette page, avec vos statistiques, dans un seul fichier.
data-import = Importer
data-import-label = Collez ici un fichier exporté
data-import-preview = Aperçu
data-import-apply = Remplacer mes données par ce fichier
data-import-summary =
    Ce fichier contient { $wins ->
        [one] { $wins } victoire
       *[other] { $wins } victoires
    }, { $losses ->
        [one] { $losses } défaite
       *[other] { $losses } défaites
    }, { $sets ->
        [one] { $sets } jeu de tuiles
       *[other] { $sets } jeux de tuiles
    } et { $tips ->
        [one] { $tips } conseil masqué
       *[other] { $tips } conseils masqués
    }. Puzzles chronométrés : { $timed }. L'appliquer remplace vos données actuelles.
data-import-done = Vos données ont été remplacées.
data-error-malformed = Ce n'est pas un fichier de données valide : { $detail }
data-error-format = Ce fichier n'est pas un fichier de données du Puzzle du zèbre.
data-error-version = Ce fichier contient une version plus récente ou inconnue de la section { $section }.
data-error-invalid = Ce fichier contient une valeur non autorisée : { $detail }
data-erase-heading = Effacer
data-erase = Effacer toutes mes données
data-erased = Vos données ont été effacées de cet appareil. Les fichiers que vous avez exportés et les copies détenues par d'autres personnes ne sont pas concernés.
data-notice-unavailable = Votre navigateur ne permet pas à cette page de stocker des données, vos réglages et vos totaux ne seront donc pas conservés.
data-notice-unreadable = Les données enregistrées sont illisibles, les valeurs par défaut sont donc utilisées. Importer un fichier ou terminer un puzzle les remplacera.
data-notice-save-failed = Vos données n'ont pas pu être enregistrées sur cet appareil.
setup-error-tiles = Un plateau de { $needed } catégories a besoin d'autant de familles qui puissent être jouées ensemble. Les jeux de tuiles activés n'en offrent que { $available }.
tileset-short-title = Ces jeux de tuiles ne peuvent pas remplir le plateau
tileset-clash = Les jeux qui partagent une tuile ne sont jamais sur le même plateau :
tileset-pair = { $first } et { $second }
tileset-clash-more =
    { $count ->
        [one] Et { $count } autre paire
       *[other] Et { $count } autres paires
    }
tileset-not-with = Pas sur un plateau avec : { $sets }
tileset-enable-all = Activer tous les jeux
tileset-choose = Choisir les jeux de tuiles

menu-label = Menu
menu-settings = Réglages
settings-title = Réglages
settings-appearance = Apparence
settings-play = Pendant que vous jouez
settings-stats = Statistiques
theme-label = Thème
theme-system = Comme mon appareil
theme-light = Clair
theme-dark = Sombre
language-label = Langue

sound-label = Son
volume-label = Volume
volume-percent = { $percent } %
timer-toggle = Chronométrer mes puzzles
timer-help = Affiche depuis combien de temps vous jouez et garde votre meilleur temps, votre moyenne et votre total pour chaque sorte de puzzle. Un puzzle déjà commencé n'est pas chronométré. Désactiver le chronomètre cache vos temps ; vous pouvez les effacer dans « Vos données ».
timer-value = Temps : { $time }
timer-average = Moyenne pour cette sorte de puzzle : { $time }

help-open = Comment jouer
help-label = Aide : { $topic }
help-close = Fermer
help-example = Exemple
help-for-example = Par exemple :
help-position-line = { $tile } : position { $position }
help-page-title = Comment jouer
back-to-puzzle = Retour au puzzle
teach-goal-title = Le but
teach-goal-text = Placez chaque tuile de sorte que chaque catégorie contienne chaque tuile exactement une fois, en vous servant des indices pour trouver où va chacune.
teach-goal-example = Un plateau résolu contient chaque tuile exactement une fois dans chaque catégorie, et tous les indices sont vrais.
teach-board-title = Utiliser le plateau
teach-board-text = Touchez une tuile dans une case pour la choisir pour cette case ou pour la masquer ; touchez-la de nouveau pour annuler.
teach-board-example = Ici une tuile est choisie dans une case et le reste de sa catégorie n'est pas encore décidé.
teach-near-title = À côté de
teach-near-text = Deux tuiles sont à des positions voisines, dans un ordre ou dans l'autre.
teach-directional-title = À gauche de
teach-directional-text = Une tuile est quelque part à gauche de l'autre, pas forcément juste à côté. Quand l'indice est surligné, la tuile de gauche pointe vers la gauche et celle de droite vers la droite.
teach-directional-title-turned = Au-dessus de
teach-directional-text-turned = Une tuile est quelque part au-dessus de l'autre, pas forcément juste à côté. Quand l'indice est surligné, la tuile du haut pointe vers le haut et celle du bas vers le bas.
teach-vertical-title = Même position
teach-vertical-text = Deux tuiles de catégories différentes sont à la même position, l'une au-dessus de l'autre.
teach-vertical-text-turned = Deux tuiles de catégories différentes sont à la même position, côte à côte.
teach-either-title = L'un ou l'autre
teach-either-text = Une tuile est dans la même position que l'une de deux tuiles d'une autre catégorie. Quand vous en écartez une, barrez-la : l'indice ne dit plus que ce qui reste.
teach-between-title = Entre
teach-between-text = Une tuile est exactement entre deux autres, à une position de chacune. Les deux tuiles de part et d'autre peuvent être dans un ordre ou dans l'autre.
teach-open-title = Indice ouvert
teach-open-text = Un indice qui montre dès le départ où va une tuile.
teach-order-either = Dans les deux ordres
teach-order-fixed = Dans cet ordre seulement
teach-scene-fits = Respecte l'indice
teach-scene-swapped = Convient aussi : dans l'ordre inverse
teach-scene-apart = Convient aussi : plus éloignées
teach-scene-elsewhere = Convient aussi : à une autre position
teach-scene-gap = Ne respecte pas l'indice : trop éloignées
teach-scene-reversed = Ne respecte pas l'indice : dans l'ordre inverse
teach-scene-split = Ne respecte pas l'indice : positions différentes
teach-failure-title = Coups incorrects
teach-failure-text = Vous choisissez ce qui se passe après un coup incorrect au début d'un puzzle, et cela ne change pas avant la fin du puzzle.
teach-failure-example = Un avertissement refuse le coup et vous laisse continuer à jouer ; une défaite termine le puzzle au premier coup incorrect ; en mode silencieux, on ne vérifie que lorsque le plateau est plein.
note-first-board = Astuce : touchez une tuile pour la choisir ou la masquer. Les boutons ? expliquent chaque partie.
note-first-warning = Un avertissement signifie que ce coup enfreindrait un indice. Rien n'a été modifié.
note-dismiss = Compris
data-tips = Astuces
data-tips-note = Réaffichez les astuces que vous avez fermées.
data-tips-reset = Afficher de nouveau les astuces
data-tips-reset-done = Les astuces s'afficheront de nouveau.
data-stats-note = Supprime tous les comptes et tous les temps, même ceux que vous avez désactivés. Vos réglages et vos jeux de tuiles restent.
data-stats-clear = Effacer mes statistiques
data-stats-cleared = Vos statistiques ont été effacées.
confirm-stats-title = Effacer vos statistiques ?
confirm-erase-title = Effacer toutes vos données ?
confirm-note = C'est irréversible. Si vous pensez en avoir encore besoin, téléchargez d'abord vos données.
data-erase-note = Cela supprime tout ce qui est stocké dans ce navigateur. Les fichiers que vous avez exportés et les copies conservées ailleurs ne sont pas touchés.

feedback-open = Retour
feedback-title = Notes de retour
feedback-help = Notez ce que vous remarquez. Les notes sont enregistrées dans ce navigateur pendant que vous écrivez et ne sont envoyées nulle part.
feedback-placeholder = Écrivez vos notes ici
feedback-diag-toggle = Résumé de diagnostic
feedback-diag-help = Rien n'est envoyé automatiquement. Vérifiez le texte exact ci-dessous avant de le copier ou de le télécharger pour le joindre à un signalement.
feedback-diag-include-seed = Inclure la graine du puzzle (désactivé par défaut)
feedback-diag-preview-label = Aperçu du résumé de diagnostic
feedback-diag-copy = Copier le résumé de diagnostic
feedback-diag-download = Télécharger le résumé
feedback-diag-copied = Résumé de diagnostic copié.
feedback-diag-copy-failed = Impossible de copier automatiquement. Sélectionnez le texte ci-dessus et copiez-le manuellement.

stats-title = Statistiques
stats-overall = Tous les puzzles
stats-by-kind = Par sorte de puzzle
stats-size = Plateau { $categories }×{ $positions }
stats-time = Temps joué
stats-played = Puzzles joués
stats-wins = Victoires
stats-losses = Défaites
stats-win-rate = Taux de victoire
stats-percent = { $percent } %
stats-wrong = Coups incorrects
stats-flawless = Victoires sans faute
stats-best = Meilleur temps
stats-average = Temps moyen
stats-total = Temps total
stats-none = Aucun encore
stats-unchecked = Non vérifié
stats-empty = Aucun puzzle terminé pour l'instant. Résolvez-en un et il apparaîtra ici.
stats-note = Seuls les puzzles terminés comptent. Un puzzle abandonné en route n'ajoute rien.
stats-times-note = Le meilleur temps et la moyenne concernent les puzzles résolus. Le temps joué compte aussi les puzzles perdus.
stats-quiet-note = Les puzzles vérifiés seulement quand le plateau est plein ne comptent pas dans les victoires sans faute ni dans les coups incorrects.
stats-toggle = Garder des statistiques
stats-toggle-help = Compte vos puzzles terminés sur cet appareil et ajoute la page Statistiques au menu. Si c'est désactivé, rien n'est compté et la page est cachée. Ce que vous avez déjà reste jusqu'à ce que vous l'effaciez dans « Vos données ».
stats-results-toggle = Compter les victoires et les défaites
stats-results-help = Donne aussi votre taux de victoire, ainsi que les coups incorrects et victoires sans faute quand un coup incorrect fait perdre le puzzle.
stats-wrong-toggle = Compter les coups incorrects
stats-wrong-help = Compte aussi vos victoires sans faute, sans aucun coup incorrect.
stats-choose = Vous choisissez ce qui est compté dans les Réglages. Les temps ne sont gardés que si le chronomètre est activé.

trial-start = Essayer une piste
trial-short = Essai
trial-finish = Terminer l'essai
trial-finish-short = Fin
trial-resume = Revenir à l'essai
trial-active = Essai en cours
trial-moves =
    { $count ->
        [one] { $count } changement
       *[other] { $count } changements
    }
trial-keep = Garder
trial-discard = Annuler l'essai
trial-explain = Expliquer comment essayer une piste
announce-trial-started = Essai en cours. Les coups ne sont pas vérifiés tant que vous ne les gardez pas.
announce-trial-discarded = Essai annulé.
announce-trial-kept = Essai gardé.
cell-trial-answered = { $family }, position { $position } : { $tile }, essai.
cell-trial-locked = { $family }, position { $position } : { $tile }, verrouillé à l'essai.
candidate-trial-hidden = { $tile }, masqué à l'essai
candidate-trial-locked = { $tile }, masqué avant l'essai
candidate-trial-ruled-out = { $tile }, exclu à l'essai
teach-trial-title = Essayer une piste
teach-trial-text = Testez une hypothèse sur le plateau sans la vérifier par rapport à la solution. Annuler revient au point de départ ; garder applique vos changements comme de vrais coups.
teach-trial-example = Pratique quand un indice « l'un ou l'autre » laisse deux branches : essayez une branche, suivez les indices et annulez si elle mène à une impasse.
