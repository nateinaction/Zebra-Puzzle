# Русский. Каждая фраза игры строится из этого файла.
# Артиклей нет, зато у названий есть падежи: $nom — именительный, $gen —
# родительный (слева от кошки), $ins — творительный (рядом с кошкой).
# Первая буква предложения становится заглавной в коде.
# Сообщения о ходах не склоняются по роду: они безличные («Выбрано …»).

title = Загадка зебры

tile-subject = { $nom }
tile-def = { $nom }
tile-of = { $gen }
tile-ins = { $ins }

clue-near =
    { $a } рядом { $b_so ->
        [yes] со
       *[no] с
    } { $b_ins }.
clue-directional = { $a } где-то слева от { $b_of }.
clue-directional-turned = { $a } где-то выше { $b_of }.
clue-vertical = { $a } в той же позиции, что и { $b }.
clue-either = { $a } в той же позиции, что и { $b } или { $c }.
clue-between = { $a } точно между { $b_ins } и { $c_ins }.
clue-open = { $a } в позиции { $position }.

warning-unknown = Этот ход неверен.
won = Вы решили головоломку.
lost = Головоломка проиграна.
failure-warning-only = Предупреждать о неверных ходах
failure-loss-on-fail = Неверный ход проигрывает головоломку
failure-quiet = Проверять, только когда поле заполнено

family-animals = Животные
family-fruit = Фрукты
family-food = Еда
family-vehicles = Транспорт
family-objects = Предметы
family-sea = Морские обитатели
family-clothes = Одежда
family-plants = Растения
family-weather = Погода
family-weapons = Оружие
family-birds = Птицы
family-occupations = Профессии
family-flags = Флаги
family-bugs = Насекомые
family-farm = Животные на ферме
family-wildlife = Дикие животные
family-ungulates = Копытные
family-herbivores = Травоядные
family-carnivores = Хищники
family-mythical = Мифические существа
family-halloween = Хэллоуин
family-christmas = Рождество
family-winter = Зима
family-astronomy = Астрономия
family-moon-phases = Фазы луны
family-vegetables = Овощи
family-drinks = Напитки
family-desserts = Десерты
family-breakfast = Завтрак
family-handheld = Еда в руке
family-sports = Спорт
family-music = Инструменты
family-technology = Технологии
family-health = Здоровье
family-faces = Лица
family-cat-faces = Кошачьи мордочки
family-hands = Жесты
family-night-out = Вечеринка
family-amusement-park = Парк развлечений
family-office = Офис
family-street-signs = Дорожные знаки
family-red = Красные фигуры
family-blue = Синие фигуры
family-green = Зелёные фигуры
family-orange = Оранжевые фигуры
family-purple = Фиолетовые фигуры
family-yellow = Жёлтые фигуры

board-label = Поле
cell-answered = { $family }, позиция { $position }: { $tile }.
cell-given = { $family }, позиция { $position }: { $tile }, открытая подсказка.
cell-open =
    { $family }, позиция { $position }: { $count ->
        [one] { $count } кандидат
        [few] { $count } кандидата
       *[other] { $count } кандидатов
    }.
cell-detail = Кандидаты: { $tiles }. Подходящие подсказки: { $clues }.
cell-detail-none = Кандидатов не осталось.
candidate-open = { $tile }, кандидат
candidate-in-clue = { $tile }, кандидат, в выделенной подсказке
candidate-before-in-clue = { $tile }, кандидат, левая фишка выделенной подсказки
candidate-after-in-clue = { $tile }, кандидат, правая фишка выделенной подсказки
candidate-before-in-clue-turned = { $tile }, кандидат, верхняя фишка выделенной подсказки
candidate-after-in-clue-turned = { $tile }, кандидат, нижняя фишка выделенной подсказки
cell-in-clue = { $cell } В выделенной подсказке.
cell-before-in-clue = { $cell } Левая фишка выделенной подсказки.
cell-after-in-clue = { $cell } Правая фишка выделенной подсказки.
cell-before-in-clue-turned = { $cell } Верхняя фишка выделенной подсказки.
cell-after-in-clue-turned = { $cell } Нижняя фишка выделенной подсказки.
candidate-hidden = { $tile }, скрыто
candidate-ruled-out = { $tile }, уже использовано в другой позиции этой категории
announce-chosen = Выбрано для { $family }, позиция { $position }: { $tile }.
announce-hidden = Скрыто: { $tile }.
announce-restored = Возвращено: { $tile }.
announce-cleared = Позиция { $position } ({ $family }) очищена.
announce-refused = Ничего не изменилось.
action-choose = Выбрать
action-hide = Скрыть
action-restore = Показать
action-clear = Очистить
action-close = Закрыть
action-cancel = Отмена
new-puzzle = Новая головоломка
try-again = Попробовать снова
clues-heading = Подсказки
puzzle-code = Код головоломки

clue-kind-near = Рядом с
clue-kind-directional = Слева от
clue-kind-directional-turned = Выше
clue-kind-vertical = Та же позиция
clue-kind-either = Одно из двух
clue-kind-between = Между
clue-kind-open = Открытая подсказка
clue-view-label = Вид подсказок
clue-view-pictures = Картинки
clue-view-words = Слова
clue-cross-out = Скрыть
clue-uncross = Показать
clue-lit = выделена
announce-undone = Отменено: { $what }
announce-clue-hidden = Подсказка скрыта. { $clue }
announce-clue-shown = Подсказка показана. { $clue }
dock-filters = Фильтры
dock-hidden-clues = Скрытые
dock-undo = отмена
dock-undo-label = Отменить последний ход
dock-previous = Предыдущие подсказки
dock-next = Следующие подсказки
dock-page = { $current } / { $total }
dock-page-label = Страница { $current } из { $total }
dock-show-all = Показать все
dock-filter-count = Осталось { $remaining } из { $total }
dock-hidden-count =
    { $count ->
        [one] { $count } скрытая подсказка
        [few] { $count } скрытые подсказки
       *[other] { $count } скрытых подсказок
    }
dock-none-match = Ни одна подсказка не подходит под эти фильтры. Включите фильтр снова, чтобы увидеть больше.
dock-all-hidden = Все подсказки скрыты. Включите «Скрытые», чтобы увидеть их.
clue-explain = Что это за подсказка?
clue-used = скрыто
clue-trial-used = скрыто в пробе
branch-cross-out = Вычеркнуть
branch-restore = Вернуть
branch-cross-out-label = Вычеркнуть: { $tile }
branch-restore-label = Вернуть: { $tile }
clue-with-branch-out = { $clue } Вычеркнуто: { $tile }.
clue-with-branch-tried-out = { $clue } Вычеркнуто в пробе: { $tile }.
clue-with-branch-tried-back = { $clue } Возвращено в пробе: { $tile }.
announce-branch-out = Вычеркнуто: { $tile }. { $clue }
announce-branch-restored = Возвращено: { $tile }. { $clue }
branch-try = Проверить:
branch-trying = Проверяем:
branch-try-label = Проверить: { $a } = { $b }
branch-trying-label = Проверяем: { $a } = { $b }
branch-unplaced = Ни одна из двух фишек ещё не поставлена.
branch-together = Обе фишки стоят вместе.
branch-place = Поставить на позицию { $position }: { $tile }
announce-branch-trying = Проверяем: { $clue }

setup-heading = Новая головоломка
setup-size = Размер поля
setup-size-preset-label = Выбрать размер поля
setup-size-small = Малый ({ $categories }×{ $positions })
setup-size-classic = Обычный ({ $categories }×{ $positions })
setup-size-large = Большой ({ $categories }×{ $positions })
setup-categories = Категории
setup-positions = Позиции
setup-step-down = { $what }: на одну меньше
setup-step-up = { $what }: на одну больше
setup-categories-most = До { $max } с вашими наборами фишек
setup-positions-most = До { $max }
setup-open = Открытые подсказки
setup-open-help = Подсказки, которые с самого начала показывают, куда ставится фишка. Чем меньше открытых подсказок, тем сложнее головоломка. Не более { $max } для этого размера поля.
setup-preset-label = Заполнить число открытых подсказок
setup-preset-many = Много
setup-preset-some = Несколько
setup-preset-none = Нет
setup-failure = Когда вы делаете неверный ход
setup-failure-note = Это нельзя изменить после начала головоломки.
failure-warning-only-help = Ход отклоняется с предупреждением. Можно играть дальше.
failure-loss-on-fail-help = Первый неверный ход заканчивает головоломку поражением.
failure-quiet-help = Ничего не проверяется, пока поле не заполнено. Затем — победа или поражение.
setup-start = Начать
setup-starting = Создаём головоломку…
setup-error-number = Введите целые числа для размера и открытых подсказок.
setup-error-too-few-categories = Для поля нужно не менее { $min } категорий.
setup-error-too-few-positions = Для поля нужно не менее { $min } позиций.
setup-error-too-large = На поле может быть не более { $categories } категорий и { $positions } позиций.
setup-error-too-many-open =
    { $max ->
        [one] Для такого размера поля подходит не более { $max } открытой подсказки.
       *[other] Для такого размера поля подходит не более { $max } открытых подсказок.
    }
setup-error-no-puzzle = Головоломка с такими настройками не найдена. Попробуйте меньше открытых подсказок.
setup-error-internal = При создании головоломки что-то пошло не так. Попробуйте другие настройки.

data-heading = Ваши данные
data-local-only = Ваши данные хранятся только на этом устройстве, в вашем браузере. Ничего никуда не отправляется. Очистка данных браузера удаляет их.
data-tilesets = Наборы фишек
data-tilesets-all = Выбрать все
data-tilesets-none = Снять все
tileset-shapes = Цветные фигуры
tileset-help = Каждая категория на поле берётся из одного из включённых наборов.
tileset-most = Хватит на поле, где категорий не больше { $max }.
tileset-count = Включено { $on } из { $total }
tileset-group-creatures = Животные и существа
tileset-group-food = Еда и напитки
tileset-group-nature = Природа и времена года
tileset-group-things = Вещи и места
tileset-group-people = Люди и лица
data-export = Экспорт
data-export-download = Скачать ваши данные
data-export-note = Всё с этой страницы и ваша статистика в одном файле.
data-import = Импорт
data-import-label = Вставьте сюда экспортированный файл
data-import-preview = Предпросмотр
data-import-apply = Заменить мои данные этим файлом
data-import-summary =
    В этом файле: { $wins ->
        [one] { $wins } победа
        [few] { $wins } победы
       *[other] { $wins } побед
    }, { $losses ->
        [one] { $losses } поражение
        [few] { $losses } поражения
       *[other] { $losses } поражений
    }, { $sets ->
        [one] { $sets } набор фишек
        [few] { $sets } набора фишек
       *[other] { $sets } наборов фишек
    }, { $tips ->
        [one] { $tips } скрытый совет
        [few] { $tips } скрытых совета
       *[other] { $tips } скрытых советов
    }. Решено на время: { $timed }. Применение заменит ваши текущие данные.
data-import-done = Ваши данные заменены.
data-error-malformed = Это недопустимый файл данных: { $detail }
data-error-format = Этот файл не является файлом данных игры «Загадка зебры».
data-error-version = В этом файле более новая или неизвестная версия раздела { $section }.
data-error-invalid = В этом файле есть недопустимое значение: { $detail }
data-erase-heading = Удаление
data-erase = Стереть все мои данные
data-erased = Ваши данные стёрты с этого устройства. Экспортированные вами файлы и чужие копии не затронуты.
data-notice-unavailable = Браузер не позволяет этой странице хранить данные, поэтому ваши настройки и итоги не сохранятся.
data-notice-unreadable = Сохранённые данные не удалось прочитать, поэтому используются значения по умолчанию. Импорт файла или завершение головоломки заменит их.
data-notice-save-failed = Не удалось сохранить ваши данные на этом устройстве.
setup-error-tiles = Число категорий на поле — { $needed }, и нужно столько же семейств, которые можно играть вместе. Включённые наборы фишек дают только { $available }.
tileset-short-title = Этих наборов фишек не хватает для поля
tileset-clash = Наборы с общей фишкой никогда не бывают на одном поле:
tileset-pair = { $first } и { $second }
tileset-clash-more =
    { $count ->
        [one] И ещё { $count } пара
        [few] И ещё { $count } пары
       *[other] И ещё { $count } пар
    }
tileset-not-with = Не на одном поле с: { $sets }
tileset-enable-all = Включить все наборы
tileset-choose = Выбрать наборы фишек

menu-label = Меню
menu-settings = Настройки
settings-title = Настройки
settings-appearance = Внешний вид
settings-play = Во время игры
settings-stats = Статистика
theme-label = Тема
theme-system = Как на устройстве
theme-light = Светлая
theme-dark = Тёмная
language-label = Язык

sound-label = Звук
volume-label = Громкость
volume-percent = { $percent }%
timer-toggle = Засекать время решения
timer-help = Показывает, сколько времени вы играете, и хранит лучшее, среднее и общее время для каждого вида головоломки. Уже начатая головоломка не засекается. Если выключить таймер, сохранённое время будет скрыто; вы можете стереть его в разделе «Ваши данные».
timer-value = Время: { $time }
timer-average = Среднее для такого вида головоломки: { $time }

help-open = Как играть
help-label = Справка: { $topic }
help-close = Закрыть
help-example = Пример
help-for-example = Например:
help-position-line = { $tile }: позиция { $position }
help-page-title = Как играть
back-to-puzzle = Назад к головоломке
teach-goal-title = Цель
teach-goal-text = Расставьте фишки так, чтобы в каждой категории каждая фишка встречалась ровно один раз, а подсказки помогут понять, куда ставится каждая.
teach-goal-example = В решённой головоломке каждая фишка встречается ровно один раз в каждой категории, и все подсказки верны.
teach-board-title = Как пользоваться полем
teach-board-text = Коснитесь фишки внутри клетки, чтобы выбрать её для этой клетки или скрыть; коснитесь ещё раз, чтобы отменить.
teach-board-example = Здесь в клетке выбрана одна фишка, а остальные в её категории ещё не определены.
teach-near-title = Рядом с
teach-near-text = Две фишки стоят на соседних позициях, в любом порядке.
teach-directional-title = Слева от
teach-directional-text = Одна фишка находится где-то слева от другой, не обязательно рядом. Когда подсказка выделена, левая фишка указывает влево, а правая — вправо.
teach-directional-title-turned = Выше
teach-directional-text-turned = Одна фишка находится где-то выше другой, не обязательно рядом. Когда подсказка выделена, верхняя фишка указывает вверх, а нижняя — вниз.
teach-vertical-title = Та же позиция
teach-vertical-text = Две фишки из разных категорий стоят на одной позиции, одна над другой.
teach-vertical-text-turned = Две фишки из разных категорий стоят на одной позиции, рядом друг с другом.
teach-either-title = Одно из двух
teach-either-text = Одна фишка стоит на той же позиции, что и одна из двух фишек другой категории. Когда исключите одну из них, вычеркните её: в подсказке останется только то, что ещё возможно.
teach-between-title = Между
teach-between-text = Одна фишка стоит ровно между двумя другими, на расстоянии одной позиции от каждой. Две крайние могут стоять в любом порядке.
teach-open-title = Открытая подсказка
teach-open-text = Подсказка, которая с самого начала показывает, куда ставится фишка.
teach-order-either = В любом порядке
teach-order-fixed = Только в этом порядке
teach-scene-fits = Соответствует подсказке
teach-scene-swapped = Тоже подходит: в обратном порядке
teach-scene-apart = Тоже подходит: дальше друг от друга
teach-scene-elsewhere = Тоже подходит: на другой позиции
teach-scene-gap = Нарушает подсказку: слишком далеко
teach-scene-reversed = Нарушает подсказку: в обратном порядке
teach-scene-split = Нарушает подсказку: разные позиции
teach-failure-title = Неверные ходы
teach-failure-text = Что произойдёт после неверного хода, вы выбираете в начале головоломки, и это не меняется до её конца.
teach-failure-example = Предупреждение отклоняет ход и позволяет играть дальше; поражение заканчивает головоломку на первом неверном ходе; в тихом режиме проверка идёт, только когда поле заполнено.
note-first-board = Совет: коснитесь фишки, чтобы выбрать или скрыть её. Кнопки ? объясняют каждую часть.
note-first-warning = Предупреждение значит, что этот ход нарушил бы подсказку. Ничего не изменилось.
note-dismiss = Понятно
data-tips = Советы
data-tips-note = Снова показать советы, которые вы закрыли.
data-tips-reset = Снова показывать советы
data-tips-reset-done = Советы будут показаны снова.
data-stats-note = Удаляет все подсчёты и всё время, включая выключенные. Ваши настройки и наборы фишек останутся.
data-stats-clear = Стереть мою статистику
data-stats-cleared = Ваша статистика стёрта.
confirm-stats-title = Стереть вашу статистику?
confirm-erase-title = Стереть все ваши данные?
confirm-note = Это нельзя отменить. Если данные могут ещё понадобиться, сначала скачайте их.
data-erase-note = Это удалит всё, что хранится в этом браузере. Экспортированные файлы и копии в других местах не затрагиваются.

feedback-open = Отзыв
feedback-title = Заметки для отзыва
feedback-help = Записывайте всё, что заметите. Заметки сохраняются в этом браузере по мере ввода и никуда не отправляются.
feedback-placeholder = Пишите заметки здесь
feedback-diag-toggle = Сводка диагностики
feedback-diag-help = Ничего не отправляется автоматически. Проверьте точный текст ниже, прежде чем копировать или скачивать его для отчёта.
feedback-diag-include-seed = Включить сид головоломки (выключено по умолчанию)
feedback-diag-preview-label = Предпросмотр сводки диагностики
feedback-diag-copy = Скопировать сводку диагностики
feedback-diag-download = Скачать сводку
feedback-diag-copied = Сводка диагностики скопирована.
feedback-diag-copy-failed = Не удалось скопировать автоматически. Выделите текст выше и скопируйте его вручную.

stats-title = Статистика
stats-overall = Все головоломки
stats-by-kind = По видам головоломок
stats-size = Поле { $categories }×{ $positions }
stats-time = Время в игре
stats-played = Сыграно головоломок
stats-wins = Победы
stats-losses = Поражения
stats-win-rate = Доля побед
stats-percent = { $percent }%
stats-wrong = Неверные ходы
stats-flawless = Победы без ошибок
stats-best = Лучшее время
stats-average = Среднее время
stats-total = Общее время
stats-none = Пока нет
stats-unchecked = Без проверки
stats-empty = Пока нет законченных головоломок. Решите одну, и она появится здесь.
stats-note = Считаются только законченные головоломки. Брошенная на середине ничего не добавляет.
stats-times-note = Лучшее и среднее время — только для решённых головоломок. Время в игре учитывает и проигранные.
stats-quiet-note = Головоломки, которые проверяются только при заполненном поле, не учитываются в победах без ошибок и неверных ходах.
stats-toggle = Вести статистику
stats-toggle-help = Считает законченные головоломки на этом устройстве и добавляет страницу статистики в меню. Если выключено, ничего не считается, а страница скрыта. То, что уже есть, хранится, пока вы не сотрёте это в разделе «Ваши данные».
stats-results-toggle = Считать победы и поражения
stats-results-help = Показывает и долю побед, а также неверные ходы и победы без ошибок там, где неверный ход проигрывает головоломку.
stats-wrong-toggle = Считать неверные ходы
stats-wrong-help = Считает и победы без ошибок, то есть без единого неверного хода.
stats-choose = Что считать, вы выбираете в настройках. Время сохраняется, только пока таймер включён.

trial-start = Проверить путь
trial-short = Проба
trial-finish = Завершить путь
trial-finish-short = Итог
trial-resume = Вернуться к пути
trial-active = Проверка пути
trial-moves =
    { $count ->
        [one] { $count } изменение
        [few] { $count } изменения
       *[other] { $count } изменений
    }
trial-keep = Применить
trial-discard = Сбросить
trial-explain = Объяснить проверку пути
announce-trial-started = Проверка пути. Ходы не проверяются, пока вы их не примените.
announce-trial-discarded = Пробный путь сброшен.
announce-trial-kept = Пробный путь применён.
cell-trial-answered = { $family }, позиция { $position }: { $tile }, проба.
cell-trial-locked = { $family }, позиция { $position }: { $tile }, зафиксировано в пробе.
candidate-trial-hidden = { $tile }, скрыто в пробе
candidate-trial-locked = { $tile }, скрыто до пробы
candidate-trial-ruled-out = { $tile }, исключено в пробе
teach-trial-title = Проверить путь
teach-trial-text = Испытайте догадку на поле без сверки с решением. Сброс вернёт поле к началу пробы; применить выполнит изменения как обычные ходы.
teach-trial-example = Удобно, когда подсказка «Одно из двух» оставляет две ветки: проверьте одну ветку, пройдите по подсказкам и сбросьте, если зайдёте в тупик.

candidate-marked = { $label }, отмечено для скрытия
tutorial-list-or = { $first } или { $last }
tutorial-list-and = { $first } и { $second }
tutorial-at-position = { $a } в позиции { $position }
tutorial-reason-directional-after = Если { $a } окажется в позиции { $positions }, для { $b_of } не останется места правее.
tutorial-reason-directional-after-turned = Если { $a } окажется в позиции { $positions }, для { $b_of } не останется места ниже.
tutorial-reason-directional-before = Если { $a } окажется в позиции { $positions }, для { $b_of } не останется места левее.
tutorial-reason-directional-before-turned = Если { $a } окажется в позиции { $positions }, для { $b_of } не останется места выше.
tutorial-reason-vertical = { $b } не может быть в позиции { $positions }, а они стоят вместе, поэтому { $a } там тоже быть не может.
tutorial-reason-either-subject = Ни { $b }, ни { $c } не могут быть в позиции { $positions }, поэтому { $a } там быть не может.
tutorial-reason-either-branch =
    { $b } не может быть в одной позиции { $c_so ->
        [yes] со
       *[no] с
    } { $c_ins }, значит, остаётся пара { $a_so ->
        [yes] со
       *[no] с
    } { $a_ins }. В позиции { $positions } это невозможно.
tutorial-reason-either-other = В позиции { $positions } может быть только { $b } или { $c }, поэтому для { $a_of } там нет места.
tutorial-reason-near = Если { $a } окажется в позиции { $positions }, у { $b_of } не останется места рядом.
tutorial-reason-between-middle = Если { $a } окажется в позиции { $positions }, { $b } и { $c } не смогут стоять по обе стороны.
tutorial-reason-between-outer = Если { $a } окажется в позиции { $positions }, не хватит места для { $b_of } рядом и для { $c_of } следом.
tutorial-dead-vertical = Не осталось ни одной позиции, где { $a } и { $b } могут оказаться вместе.
tutorial-dead-clue = Это больше не может выполняться: { $clue }
tutorial-dead-no-place = Для { $a_of } больше не осталось места.
tutorial-still-fits = Не исключено: { $a } ещё подходит для позиции { $position }, например: { $others }.
tutorial-not-ruled-out-by-clue = Эта подсказка не исключает вариант, где { $a } стоит здесь, так что пока оставьте.
tutorial-no-clue-rules-out = Ни одна подсказка не исключает вариант, где { $a } стоит здесь. Скрывайте фишку, только когда подсказка доказывает, что она не подходит.
tutorial-suppose-why =
    { $a } в одной позиции { $b_so ->
        [yes] со
       *[no] с
    } { $b_ins } или { $c_so ->
        [yes] со
       *[no] с
    } { $c_ins }, но пока не понять, какая ветка верна. Выберите любую и посмотрите, к чему она приведёт. На пробном пути ничего не окончательно.
tutorial-dead-branch =
    { $reason } Значит, { $a } не может быть в одной позиции { $b_so ->
        [yes] со
       *[no] с
    } { $b_ins }.
tutorial-cross-why =
    { $a } не может быть в одной позиции { $b_so ->
        [yes] со
       *[no] с
    } { $b_ins }, значит, верна другая ветка подсказки.
tutorial-cross-do = Нажмите на выделенную подсказку, затем «Вычеркнуть: { $tile }».
tutorial-unproved-why = Вариант «{ $tile }» ещё возможен. Вычёркивайте ветку, только когда она невозможна.
tutorial-unproved-do = Нажмите на выделенную подсказку, затем «Вернуть: { $tile }».
tutorial-forced-filled = Для { $a_of } осталась одна позиция, поэтому фишка встала автоматически.
tutorial-compare-ask = Может ли { $a } совпасть с любой из веток? Сверьте каждую ветку с остальными подсказками.
tutorial-compare-solved =
    { $clues } Значит, { $a } не может быть в одной позиции { $b_so ->
        [yes] со
       *[no] с
    } { $b_ins }.
tutorial-compare-cant-tell-wrong = На этот раз определить можно. Представьте, что { $a } совпадает с каждой веткой по очереди, и перечитайте остальные подсказки.
tutorial-compare-wrong-branch = Вариант «{ $tile }» ещё возможен. Вычёркивайте ветку, только когда ей противоречит другая подсказка.

tutorial-welcome-title = Впервые здесь?
tutorial-welcome-text = Изучите подсказки, решив небольшую головоломку вместе с наставником.
tutorial-welcome-start = Начать с обучающей головоломки
tutorial-welcome-dismiss = Закрыть предложение
tutorial-help-title = Учитесь в игре
tutorial-help-text = Решите небольшую головоломку с наставником или потренируйте каждый вид подсказок отдельно.
tutorial-help-guided = Пройти обучающую головоломку
tutorial-help-drills = Потренировать все подсказки
tutorial-practice-clue = Потренировать эту подсказку
tutorial-try-in-guided = Попробовать в обучающей головоломке
tutorial-back-help = Вернуться к правилам
tutorial-back-setup = Вернуться к новой головоломке
tutorial-guided-title = Обучающая головоломка
tutorial-drills-title = Тренировка подсказок
tutorial-coach-label = Наставник
tutorial-lesson-label = Урок
tutorial-chapters-label = Виды подсказок
tutorial-round-label = Раунд { $number }
tutorial-how-to-hide = Скройте каждую фишку со знаком ✕: нажмите на неё, затем «Скрыть».
tutorial-habit-near = Спросите себя: если эта фишка здесь, есть ли свободное место прямо рядом?
tutorial-habit-directional = Сначала проверьте края. Первая фишка не бывает в самом конце, а вторая — в самом начале.
tutorial-habit-vertical = Сравните две фишки. Где исключена одна, там исключена и другая.
tutorial-habit-either = Ищите позицию, где не может быть ни одной из двух. Как только одна исключена, подсказка превращается в «ту же позицию».
tutorial-habit-between = Средняя фишка не бывает с краю, а две крайние всегда стоят ровно через одну позицию.
tutorial-verdict-choose = Верно. Это следует из подсказки: { $clue }
tutorial-verdict-unproved = Верно, но ни одна подсказка сама по себе ещё не доказывает это. Если это была догадка, отмените ход и найдите доказывающую подсказку.
tutorial-verdict-wrong-choose = Подсказки не ставят эту фишку сюда. Сначала скройте неподходящее, и ответ останется сам.
tutorial-stage-suppose = Ни одна подсказка сама по себе не помогает. Пора проверить путь
tutorial-stage-dead = Тупик
tutorial-stage-fits = Всё сходится
tutorial-stage-loose = Этот путь ничего не доказывает
tutorial-stage-cross = Теперь вы знаете больше
tutorial-stage-unproved = Эта ветка ещё не исключена
tutorial-stage-on-path = На пробном пути: что следует дальше?
tutorial-stage-one-branch = Осталась одна ветка, теперь это «та же позиция»
tutorial-stage-new-kind = Новый вид подсказки: { $kind }
tutorial-stage-how = Вот как это работает: { $kind }
tutorial-stage-again = Снова «{ $kind }». Что она исключает?
tutorial-stage-alone = Ваш ход. Какая подсказка сейчас что-то исключает?
tutorial-alone-tip = Нажмите на подсказку, чтобы выделить её фишки на поле.
tutorial-suppose-do = Нажмите на выделенную подсказку и выберите «Проверить» для любой ветки.
tutorial-dead-do = Нажмите «{ $finish }», затем «{ $discard }». Вы вернётесь туда, откуда начали.
tutorial-fits-why = Все клетки заполнены и все подсказки верны — это решение.
tutorial-fits-do = Нажмите «{ $finish }», затем «{ $keep }».
tutorial-loose-why = Противоречий нет, но это ещё не доказывает, что ветка верна. Доказывает только тупик.
tutorial-loose-do = Нажмите «{ $finish }», затем «{ $discard }». Затем проверьте другую ветку.
tutorial-more-which = Какая подсказка?
tutorial-more-show = Показать
tutorial-guided-done-text = Каждый шаг вытекал из подсказки. Когда ни одна не помогала сама по себе, вы проверили путь.
tutorial-guided-done-drills = Потренировать каждый вид подсказок
tutorial-drill-title-watch = Посмотрите, как это работает
tutorial-drill-title-turn = Ваш ход
tutorial-drill-title-alone = Теперь без помощи
tutorial-drill-task = Скройте все фишки, которые исключает эта подсказка.
tutorial-drill-done = Это всё, что исключает эта подсказка.
tutorial-drill-wrong-choose = Пока рано: эта подсказка ещё оставляет другие места для этой фишки. Сначала скройте неподходящее.
tutorial-drill-next = Далее
tutorial-drill-again = Ещё раз
tutorial-drill-done-one-title = Это была подсказка «{ $kind }».
tutorial-drill-done-one-text = Вернитесь назад и найдите похожую или пройдите эти раунды снова.
tutorial-drill-done-all-title = Вы знаете все виды подсказок.
tutorial-drill-done-all-text = В обычной головоломке они работают вместе: то, что исключает одна, помогает следующей. Когда ни одна не помогает, можно проверить путь. Обучающая головоломка показывает как.
tutorial-drill-done-all-guided = Применить в небольшой головоломке
tutorial-compare-title = Сравните подсказки
tutorial-compare-cant-tell = Пока не понять
tutorial-compare-one-left = Осталась одна ветка, так что теперь это «та же позиция». Проверять путь не нужно.
tutorial-compare-both-fit-1 = Верно: обе ветки ещё возможны. Пока оставьте подсказку и вернитесь позже.
tutorial-compare-both-fit-2 = Если и другие подсказки не помогут, тогда пора проверить путь.
tutorial-broken = Не удалось загрузить этот урок.
