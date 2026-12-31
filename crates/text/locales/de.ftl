# Deutsch. Jeder Satz des Spiels wird aus dieser Datei gebaut.
# Der Artikel richtet sich nach Genus und Fall des Namens: $nom ist die Form nach
# dem bestimmten Artikel, $dat die Form im Dativ (neben dem Bären).

title = Zebrarätsel

tile-subject =
    { $g ->
        [f] Die { $nom }
        [n] Das { $nom }
       *[m] Der { $nom }
    }
tile-def =
    { $g ->
        [f] die { $nom }
        [n] das { $nom }
       *[m] der { $nom }
    }
tile-of =
    { $g ->
        [f] der { $dat }
       *[m] dem { $dat }
    }
tile-dat =
    { $g ->
        [f] der { $dat }
       *[m] dem { $dat }
    }

clue-near = { $a } ist neben { $b_dat }.
clue-directional = { $a } ist irgendwo links von { $b_dat }.
clue-directional-turned = { $a } ist irgendwo oberhalb von { $b_dat }.
clue-vertical = { $a } ist in derselben Position wie { $b }.
clue-either = { $a } ist in derselben Position wie { $b } oder { $c }.
clue-between = { $a } ist direkt zwischen { $b_dat } und { $c_dat }.
clue-open = { $a } ist in Position { $position }.

warning-unknown = Dieser Zug ist nicht richtig.
won = Du hast es gelöst.
lost = Das Rätsel ist verloren.
failure-warning-only = Vor falschen Zügen warnen
failure-loss-on-fail = Ein falscher Zug verliert das Rätsel
failure-quiet = Nur prüfen, wenn das Brett voll ist

family-animals = Tiere
family-fruit = Obst
family-food = Essen
family-vehicles = Fahrzeuge
family-objects = Gegenstände
family-sea = Meeresleben
family-clothes = Kleidung
family-plants = Pflanzen
family-weather = Wetter
family-weapons = Waffen
family-birds = Vögel
family-occupations = Berufe
family-flags = Flaggen
family-bugs = Insekten
family-farm = Bauernhoftiere
family-wildlife = Wildtiere
family-ungulates = Huftiere
family-herbivores = Pflanzenfresser
family-carnivores = Fleischfresser
family-mythical = Fabelwesen
family-halloween = Halloween
family-christmas = Weihnachten
family-winter = Winter
family-astronomy = Astronomie
family-moon-phases = Mondphasen
family-vegetables = Gemüse
family-drinks = Getränke
family-desserts = Nachspeisen
family-breakfast = Frühstück
family-handheld = Essen für die Hand
family-sports = Sport
family-music = Instrumente
family-technology = Technik
family-health = Gesundheit
family-faces = Gesichter
family-cat-faces = Katzengesichter
family-hands = Handzeichen
family-night-out = Partynacht
family-amusement-park = Freizeitpark
family-office = Büro
family-street-signs = Verkehrszeichen
family-red = Rote Formen
family-blue = Blaue Formen
family-green = Grüne Formen
family-orange = Orange Formen
family-purple = Violette Formen
family-yellow = Gelbe Formen

board-label = Brett
cell-answered = { $family }, Position { $position }: { $tile }.
cell-given = { $family }, Position { $position }: { $tile }, offener Hinweis.
cell-open =
    { $family }, Position { $position }: { $count ->
        [one] { $count } Kandidat
       *[other] { $count } Kandidaten
    }.
cell-detail = Kandidaten: { $tiles }. Zutreffende Hinweise: { $clues }.
cell-detail-none = Keine Kandidaten mehr.
candidate-open = { $tile }, Kandidat
candidate-in-clue = { $tile }, Kandidat, im hervorgehobenen Hinweis
candidate-before-in-clue = { $tile }, Kandidat, die linke Kachel des hervorgehobenen Hinweises
candidate-after-in-clue = { $tile }, Kandidat, die rechte Kachel des hervorgehobenen Hinweises
candidate-before-in-clue-turned = { $tile }, Kandidat, die obere Kachel des hervorgehobenen Hinweises
candidate-after-in-clue-turned = { $tile }, Kandidat, die untere Kachel des hervorgehobenen Hinweises
cell-in-clue = { $cell } Im hervorgehobenen Hinweis.
cell-before-in-clue = { $cell } Die linke Kachel des hervorgehobenen Hinweises.
cell-after-in-clue = { $cell } Die rechte Kachel des hervorgehobenen Hinweises.
cell-before-in-clue-turned = { $cell } Die obere Kachel des hervorgehobenen Hinweises.
cell-after-in-clue-turned = { $cell } Die untere Kachel des hervorgehobenen Hinweises.
candidate-hidden = { $tile }, ausgeblendet
candidate-ruled-out = { $tile }, anderswo in dieser Kategorie verwendet
announce-chosen = { $tile } gewählt für { $family }, Position { $position }.
announce-hidden = { $tile } ausgeblendet.
announce-restored = { $tile } wiederhergestellt.
announce-cleared = Position { $position } von { $family } geleert.
announce-refused = Nichts hat sich geändert.
action-choose = Wählen
action-hide = Ausblenden
action-restore = Einblenden
action-clear = Leeren
action-close = Schließen
action-cancel = Abbrechen
new-puzzle = Neues Rätsel
try-again = Nochmal versuchen
clues-heading = Hinweise
puzzle-code = Rätselcode

clue-kind-near = Neben
clue-kind-directional = Links von
clue-kind-directional-turned = Oberhalb von
clue-kind-vertical = Gleiche Position
clue-kind-either = Entweder oder
clue-kind-between = Zwischen
clue-kind-open = Offener Hinweis
clue-view-label = Anzeige der Hinweise
clue-view-pictures = Bilder
clue-view-words = Wörter
clue-cross-out = Ausblenden
clue-uncross = Einblenden
clue-lit = hervorgehoben
announce-undone = Rückgängig gemacht: { $what }
announce-clue-hidden = Hinweis ausgeblendet. { $clue }
announce-clue-shown = Hinweis eingeblendet. { $clue }
dock-filters = Filter
dock-hidden-clues = Ausgeblendete
dock-undo = zurück
dock-undo-label = Letzten Zug rückgängig machen
dock-previous = Vorherige Hinweise
dock-next = Nächste Hinweise
dock-page = { $current } / { $total }
dock-page-label = Seite { $current } von { $total }
dock-show-all = Alle einblenden
dock-filter-count = { $remaining } von { $total } offen
dock-hidden-count =
    { $count ->
        [one] { $count } ausgeblendeter Hinweis
       *[other] { $count } ausgeblendete Hinweise
    }
dock-none-match = Kein Hinweis passt zu diesen Filtern. Schalte einen Filter wieder ein, um mehr zu sehen.
dock-all-hidden = Alle Hinweise sind ausgeblendet. Schalte „Ausgeblendete“ ein, um sie zu sehen.
clue-explain = Was für ein Hinweis ist das?
clue-used = ausgeblendet
clue-trial-used = beim Testen ausgeblendet
branch-cross-out = Durchstreichen
branch-restore = Zurückholen
branch-cross-out-label = Durchstreichen: { $tile }
branch-restore-label = Zurückholen: { $tile }
clue-with-branch-out = { $clue } Durchgestrichen: { $tile }.
clue-with-branch-tried-out = { $clue } Beim Testen durchgestrichen: { $tile }.
clue-with-branch-tried-back = { $clue } Beim Testen zurückgeholt: { $tile }.
announce-branch-out = Durchgestrichen: { $tile }. { $clue }
announce-branch-restored = Zurückgeholt: { $tile }. { $clue }
branch-try = Testen:
branch-trying = Im Test:
branch-try-label = Testen: { $a } = { $b }
branch-trying-label = Im Test: { $a } = { $b }
branch-unplaced = Noch ist keine der beiden Kacheln platziert.
branch-together = Beide Kacheln liegen auf derselben Position.
branch-place = Auf Position { $position } setzen: { $tile }
announce-branch-trying = Im Test: { $clue }

setup-heading = Neues Rätsel
setup-size = Brettgröße
setup-size-preset-label = Brettgröße auswählen
setup-size-small = Klein ({ $categories }×{ $positions })
setup-size-classic = Klassisch ({ $categories }×{ $positions })
setup-size-large = Groß ({ $categories }×{ $positions })
setup-categories = Kategorien
setup-positions = Positionen
setup-step-down = { $what }: eine weniger
setup-step-up = { $what }: eine mehr
setup-categories-most = Bis zu { $max } mit deinen Kachelsätzen
setup-positions-most = Bis zu { $max }
setup-open = Offene Hinweise
setup-open-help = Hinweise, die gleich am Anfang zeigen, wohin eine Kachel gehört. Weniger offene Hinweise machen das Rätsel schwerer. Höchstens { $max } bei dieser Brettgröße.
setup-preset-label = Anzahl der offenen Hinweise eintragen
setup-preset-many = Viele
setup-preset-some = Einige
setup-preset-none = Keine
setup-failure = Wenn du einen falschen Zug machst
setup-failure-note = Das ändert sich nicht mehr, sobald das Rätsel begonnen hat.
failure-warning-only-help = Der Zug wird mit einer Warnung abgelehnt. Du kannst weiterspielen.
failure-loss-on-fail-help = Der erste falsche Zug beendet das Rätsel als Niederlage.
failure-quiet-help = Es wird nichts geprüft, bis das Brett voll ist. Dann ist es ein Sieg oder eine Niederlage.
setup-start = Starten
setup-starting = Dein Rätsel wird erstellt…
setup-error-number = Bitte gib ganze Zahlen für die Größe und die offenen Hinweise ein.
setup-error-too-few-categories = Ein Brett braucht mindestens { $min } Kategorien.
setup-error-too-few-positions = Ein Brett braucht mindestens { $min } Positionen.
setup-error-too-large = Ein Brett kann höchstens { $categories } Kategorien und { $positions } Positionen haben.
setup-error-too-many-open =
    { $max ->
        [one] Bei dieser Brettgröße passt höchstens { $max } offener Hinweis.
       *[other] Bei dieser Brettgröße passen höchstens { $max } offene Hinweise.
    }
setup-error-no-puzzle = Mit diesen Einstellungen wurde kein Rätsel gefunden. Versuche weniger offene Hinweise.
setup-error-internal = Beim Erstellen des Rätsels ist etwas schiefgelaufen. Bitte versuche andere Einstellungen.

data-heading = Deine Daten
data-local-only = Deine Daten werden nur auf diesem Gerät in deinem Browser gespeichert. Es wird nichts irgendwohin gesendet. Wenn du die Browserdaten löschst, werden sie gelöscht.
data-tilesets = Kachelsätze
data-tilesets-all = Alle auswählen
data-tilesets-none = Alle abwählen
tileset-shapes = Farbige Formen
tileset-help = Jede Kategorie auf einem Brett stammt aus einem der Sätze, die du einschaltest.
tileset-most = Reicht für ein Brett mit bis zu { $max } Kategorien.
tileset-count = { $on } von { $total } an
tileset-group-creatures = Tiere und Wesen
tileset-group-food = Essen und Trinken
tileset-group-nature = Natur und Jahreszeiten
tileset-group-things = Dinge und Orte
tileset-group-people = Menschen und Gesichter
data-export = Exportieren
data-export-download = Deine Daten herunterladen
data-export-note = Alles von dieser Seite und deine Statistik in einer Datei.
data-import = Importieren
data-import-label = Füge hier eine exportierte Datei ein
data-import-preview = Vorschau
data-import-apply = Meine Daten durch diese Datei ersetzen
data-import-summary =
    Diese Datei enthält { $wins ->
        [one] { $wins } Sieg
       *[other] { $wins } Siege
    }, { $losses ->
        [one] { $losses } Niederlage
       *[other] { $losses } Niederlagen
    }, { $sets ->
        [one] { $sets } Kachelsatz
       *[other] { $sets } Kachelsätze
    } und { $tips ->
        [one] { $tips } ausgeblendeten Tipp
       *[other] { $tips } ausgeblendete Tipps
    }. Rätsel mit gemessener Zeit: { $timed }. Wenn du sie anwendest, werden deine aktuellen Daten ersetzt.
data-import-done = Deine Daten wurden ersetzt.
data-error-malformed = Das ist keine gültige Datendatei: { $detail }
data-error-format = Diese Datei ist keine Datendatei des Zebrarätsels.
data-error-version = Diese Datei hat eine neuere oder unbekannte Version des Abschnitts { $section }.
data-error-invalid = Diese Datei enthält einen nicht erlaubten Wert: { $detail }
data-erase-heading = Löschen
data-erase = Alle meine Daten löschen
data-erased = Deine Daten wurden von diesem Gerät gelöscht. Dateien, die du exportiert hast, und Kopien anderer bleiben unberührt.
data-notice-unavailable = Dein Browser erlaubt dieser Seite nicht, Daten zu speichern, deshalb werden deine Einstellungen und Summen nicht behalten.
data-notice-unreadable = Gespeicherte Daten konnten nicht gelesen werden, deshalb werden die Standardwerte verwendet. Eine Datei zu importieren oder ein Rätsel zu beenden ersetzt sie.
data-notice-save-failed = Deine Daten konnten auf diesem Gerät nicht gespeichert werden.
setup-error-tiles = Ein Brett mit { $needed } Kategorien braucht ebenso viele Familien, die zusammen gespielt werden können. Die eingeschalteten Kachelsätze bieten nur { $available }.
tileset-short-title = Diese Kachelsätze können das Brett nicht füllen
tileset-clash = Sätze mit einer gemeinsamen Kachel kommen nie auf dasselbe Brett:
tileset-pair = { $first } und { $second }
tileset-clash-more =
    { $count ->
        [one] Und { $count } weiteres Paar
       *[other] Und { $count } weitere Paare
    }
tileset-not-with = Nicht auf einem Brett mit: { $sets }
tileset-enable-all = Alle Sätze einschalten
tileset-choose = Kachelsätze auswählen

menu-label = Menü
menu-settings = Einstellungen
settings-title = Einstellungen
settings-appearance = Darstellung
settings-play = Beim Spielen
settings-stats = Statistik
theme-label = Design
theme-system = Wie mein Gerät
theme-light = Hell
theme-dark = Dunkel
language-label = Sprache

sound-label = Ton
volume-label = Lautstärke
volume-percent = { $percent } %
timer-toggle = Meine Rätselzeit messen
timer-help = Zeigt, wie lange du schon spielst, und merkt sich deine Bestzeit, deinen Durchschnitt und deine Gesamtzeit für jede Art von Rätsel. Ein schon begonnenes Rätsel wird nicht gemessen. Wenn du die Stoppuhr ausschaltest, werden deine Zeiten verborgen; du kannst sie unter „Deine Daten“ löschen.
timer-value = Zeit: { $time }
timer-average = Durchschnitt für diese Art von Rätsel: { $time }

help-open = Spielanleitung
help-label = Hilfe: { $topic }
help-close = Schließen
help-example = Beispiel
help-for-example = Zum Beispiel:
help-position-line = { $tile }: Position { $position }
help-page-title = Spielanleitung
back-to-puzzle = Zurück zum Rätsel
teach-goal-title = Das Ziel
teach-goal-text = Platziere jede Kachel so, dass jede Kategorie jede Kachel genau einmal enthält, und finde mit Hilfe der Hinweise heraus, wohin jede gehört.
teach-goal-example = Ein gelöstes Brett enthält jede Kachel genau einmal in jeder Kategorie, und alle Hinweise stimmen.
teach-board-title = Das Brett benutzen
teach-board-text = Tippe auf eine Kachel in einem Feld, um sie für dieses Feld zu wählen oder auszublenden; tippe erneut, um das rückgängig zu machen.
teach-board-example = Hier ist eine Kachel in einem Feld gewählt, und der Rest ihrer Kategorie ist noch offen.
teach-near-title = Neben
teach-near-text = Zwei Kacheln stehen auf benachbarten Positionen, in beliebiger Reihenfolge.
teach-directional-title = Links von
teach-directional-text = Eine Kachel ist irgendwo links von der anderen, nicht unbedingt direkt daneben. Ist der Hinweis hervorgehoben, zeigt die linke Kachel nach links und die rechte nach rechts.
teach-directional-title-turned = Oberhalb von
teach-directional-text-turned = Eine Kachel ist irgendwo oberhalb der anderen, nicht unbedingt direkt daneben. Ist der Hinweis hervorgehoben, zeigt die obere Kachel nach oben und die untere nach unten.
teach-vertical-title = Gleiche Position
teach-vertical-text = Zwei Kacheln aus verschiedenen Kategorien stehen auf derselben Position, eine über der anderen.
teach-vertical-text-turned = Zwei Kacheln aus verschiedenen Kategorien stehen auf derselben Position, nebeneinander.
teach-either-title = Entweder oder
teach-either-text = Eine Kachel steht auf derselben Position wie eine von zwei Kacheln aus einer anderen Kategorie. Wenn du eine ausschließt, streiche sie durch: Der Hinweis sagt dann nur noch, was übrig bleibt.
teach-between-title = Zwischen
teach-between-text = Eine Kachel ist genau zwischen zwei anderen, je eine Position von jeder entfernt. Die beiden äußeren können in beliebiger Reihenfolge stehen.
teach-open-title = Offener Hinweis
teach-open-text = Ein Hinweis, der von Anfang an zeigt, wohin eine Kachel gehört.
teach-order-either = Beliebige Reihenfolge
teach-order-fixed = Nur in dieser Reihenfolge
teach-scene-fits = Erfüllt den Hinweis
teach-scene-swapped = Passt auch: andersherum
teach-scene-apart = Passt auch: weiter auseinander
teach-scene-elsewhere = Passt auch: an einer anderen Position
teach-scene-gap = Verletzt den Hinweis: zu weit auseinander
teach-scene-reversed = Verletzt den Hinweis: falsch herum
teach-scene-split = Verletzt den Hinweis: verschiedene Positionen
teach-failure-title = Falsche Züge
teach-failure-text = Du wählst beim Start eines Rätsels, was nach einem falschen Zug passiert, und das bleibt so, bis das Rätsel endet.
teach-failure-example = Eine Warnung lehnt den Zug ab und lässt dich weiterspielen; eine Niederlage beendet das Rätsel beim ersten falschen Zug; im stillen Modus wird nur geprüft, wenn das Brett voll ist.
note-first-board = Tipp: Tippe auf eine Kachel, um sie zu wählen oder auszublenden. Die ?-Schaltflächen erklären jeden Teil.
note-first-warning = Eine Warnung bedeutet, dass dieser Zug einen Hinweis verletzen würde. Es wurde nichts geändert.
note-dismiss = Verstanden
data-tips = Tipps
data-tips-note = Zeigt die Tipps wieder an, die du geschlossen hast.
data-tips-reset = Tipps wieder anzeigen
data-tips-reset-done = Die Tipps werden wieder angezeigt.
data-stats-note = Entfernt alles Gezählte und alle Zeiten, auch was du ausgeschaltet hast. Deine Einstellungen und Kachelsätze bleiben.
data-stats-clear = Meine Statistik löschen
data-stats-cleared = Deine Statistik wurde gelöscht.
confirm-stats-title = Deine Statistik löschen?
confirm-erase-title = Alle deine Daten löschen?
confirm-note = Das lässt sich nicht rückgängig machen. Wenn du sie vielleicht noch brauchst, lade deine Daten vorher herunter.
data-erase-note = Das entfernt alles, was in diesem Browser gespeichert ist. Exportierte Dateien und anderswo gespeicherte Kopien sind davon nicht betroffen.

feedback-open = Feedback
feedback-title = Feedback-Notizen
feedback-help = Schreibe auf, was dir auffällt. Die Notizen werden beim Tippen in diesem Browser gespeichert und nirgendwohin gesendet.
feedback-placeholder = Schreibe hier deine Notizen
feedback-diag-toggle = Diagnosezusammenfassung
feedback-diag-help = Nichts wird automatisch gesendet. Prüfe den genauen Text unten, bevor du ihn kopierst oder herunterlädst, um ihn einer Meldung beizufügen.
feedback-diag-include-seed = Rätsel-Seed einbeziehen (standardmäßig aus)
feedback-diag-preview-label = Vorschau der Diagnosezusammenfassung
feedback-diag-copy = Diagnosezusammenfassung kopieren
feedback-diag-download = Zusammenfassung herunterladen
feedback-diag-copied = Diagnosezusammenfassung kopiert.
feedback-diag-copy-failed = Automatisches Kopieren nicht möglich. Markiere den Text oben und kopiere ihn manuell.

stats-title = Statistik
stats-overall = Alle Rätsel
stats-by-kind = Nach Art von Rätsel
stats-size = Brett { $categories }×{ $positions }
stats-time = Spielzeit
stats-played = Gespielte Rätsel
stats-wins = Siege
stats-losses = Niederlagen
stats-win-rate = Siegquote
stats-percent = { $percent } %
stats-wrong = Falsche Züge
stats-flawless = Fehlerfreie Siege
stats-best = Bestzeit
stats-average = Durchschnitt
stats-total = Gesamtzeit
stats-none = Noch keine
stats-unchecked = Nicht geprüft
stats-empty = Noch keine beendeten Rätsel. Löse eins, dann erscheint es hier.
stats-note = Nur beendete Rätsel zählen. Ein abgebrochenes Rätsel ändert nichts.
stats-times-note = Bestzeit und Durchschnitt gelten für gelöste Rätsel. Die Spielzeit zählt auch die verlorenen mit.
stats-quiet-note = Rätsel, die erst bei vollem Brett geprüft werden, zählen nicht bei fehlerfreien Siegen oder falschen Zügen.
stats-toggle = Statistik führen
stats-toggle-help = Zählt deine beendeten Rätsel auf diesem Gerät und zeigt die Seite Statistik im Menü. Wenn das aus ist, wird nichts gezählt und die Seite ist verborgen. Was du schon hast, bleibt, bis du es unter „Deine Daten“ löschst.
stats-results-toggle = Siege und Niederlagen zählen
stats-results-help = Ergibt auch deine Siegquote sowie falsche Züge und fehlerfreie Siege, wenn ein falscher Zug das Rätsel verliert.
stats-wrong-toggle = Falsche Züge zählen
stats-wrong-help = Zählt auch deine fehlerfreien Siege, also die ohne falschen Zug.
stats-choose = In den Einstellungen wählst du, was gezählt wird. Zeiten werden nur gespeichert, solange die Stoppuhr an ist.

trial-start = Pfad testen
trial-short = Testen
trial-finish = Pfad beenden
trial-finish-short = Fertig
trial-resume = Zurück zum Pfad
trial-active = Pfad wird getestet
trial-moves =
    { $count ->
        [one] { $count } Änderung
       *[other] { $count } Änderungen
    }
trial-keep = Übernehmen
trial-discard = Verwerfen
trial-explain = Pfad testen erklären
announce-trial-started = Pfad wird getestet. Züge werden erst geprüft, wenn du sie übernimmst.
announce-trial-discarded = Getesteter Pfad verworfen.
announce-trial-kept = Getesteter Pfad übernommen.
cell-trial-answered = { $family }, Position { $position }: { $tile }, getestet.
cell-trial-locked = { $family }, Position { $position }: { $tile }, beim Testen gesperrt.
candidate-trial-hidden = { $tile }, beim Testen ausgeblendet
candidate-trial-locked = { $tile }, vor dem Testen ausgeblendet
candidate-trial-ruled-out = { $tile }, beim Testen ausgeschlossen
teach-trial-title = Pfad testen
teach-trial-text = Probiere eine Idee auf dem Spielfeld aus, ohne sie gegen die Lösung zu prüfen. Verwerfen springt zum Ausgangspunkt zurück; Übernehmen führt deine Änderungen als echte Züge aus.
teach-trial-example = Praktisch, wenn ein Entweder-Hinweis zwei Zweige offenlässt: Teste einen Zweig, folge den Hinweisen und verwirf ihn, wenn er in eine Sackgasse führt.
