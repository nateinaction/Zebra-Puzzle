//! The built-in tiles: their emoji and shapes, and what each is called in every
//! language.
//!
//! A name is written as a short spec, `text|gender|nominative|genitive|dative|
//! instrumental`:
//!
//! - `gender` is `m`, `f` or `n`, with a trailing `'` when an article elides
//!   before the name (French `ours|m'`). Left out, the name has no gender.
//! - each form is left empty where the language does not use it, and is then
//!   the plain text.
//!
//! The six specs of a tile are in the order of [`Language::ALL`]: English,
//! Spanish, French, German, Portuguese, Russian.

use crate::tiles::{
    Art, Color, Family, Forms, Gender, Name, Names, Shape, TileDef, TileSet, SCHEMA_VERSION,
};

/// One tile's six name specs, in the order of `Language::ALL`.
type Specs = [&'static str; 6];

/// An emoji and what it is called.
type EmojiRow = (&'static str, Specs);

/// Reads a name spec. A part that is missing or empty falls back as described
/// in the module docs, so a malformed spec still gives a usable name.
fn spec(text: &str) -> Name {
    let mut parts = text.split('|');
    let plain = parts.next().unwrap_or_default();
    let token = parts.next().unwrap_or_default();
    let gender = match token.chars().next() {
        Some('m') => Gender::Masculine,
        Some('f') => Gender::Feminine,
        // Neuter, or no gender at all, as in English.
        _ => Gender::Neuter,
    };
    let mut form = || {
        parts
            .next()
            .filter(|p| !p.is_empty())
            .unwrap_or(plain)
            .to_string()
    };
    let forms = Forms {
        nominative: form(),
        genitive: form(),
        dative: form(),
        instrumental: form(),
    };
    Name {
        text: plain.to_string(),
        gender,
        elides: token.ends_with('\''),
        forms,
    }
}

fn names_of(specs: &Specs) -> Names {
    let [english, spanish, french, german, portuguese, russian] = specs.map(spec);
    Names {
        english,
        spanish,
        french,
        german,
        portuguese,
        russian,
    }
}

fn family(id: &str, tiles: Vec<TileDef>) -> Family {
    Family {
        id: id.to_string(),
        tiles,
    }
}

// Emoji made of several code points are written out, so the file is never at
// the mercy of an editor that drops an invisible joiner.
const FIREFIGHTER: &str = "\u{1F9D1}\u{200D}\u{1F692}";
const COOK: &str = "\u{1F9D1}\u{200D}\u{1F373}";
const ASTRONAUT: &str = "\u{1F9D1}\u{200D}\u{1F680}";
const DOCTOR: &str = "\u{1F9D1}\u{200D}\u{2695}\u{FE0F}";
const FARMER: &str = "\u{1F9D1}\u{200D}\u{1F33E}";
const TEACHER: &str = "\u{1F9D1}\u{200D}\u{1F3EB}";
const MECHANIC: &str = "\u{1F9D1}\u{200D}\u{1F527}";
const ARTIST: &str = "\u{1F9D1}\u{200D}\u{1F3A8}";
const PILOT: &str = "\u{1F9D1}\u{200D}\u{2708}\u{FE0F}";
const PHOENIX: &str = "\u{1F426}\u{200D}\u{1F525}";
const POLAR_BEAR: &str = "\u{1F43B}\u{200D}\u{2744}\u{FE0F}";
const DIZZY_FACE: &str = "\u{1F635}\u{200D}\u{1F4AB}";
const FLAG_JAPAN: &str = "\u{1F1EF}\u{1F1F5}";
const FLAG_BRAZIL: &str = "\u{1F1E7}\u{1F1F7}";
const FLAG_FRANCE: &str = "\u{1F1EB}\u{1F1F7}";
const FLAG_GERMANY: &str = "\u{1F1E9}\u{1F1EA}";
const FLAG_CANADA: &str = "\u{1F1E8}\u{1F1E6}";
const FLAG_UNITED_KINGDOM: &str = "\u{1F1EC}\u{1F1E7}";
const FLAG_INDIA: &str = "\u{1F1EE}\u{1F1F3}";
const FLAG_SPAIN: &str = "\u{1F1EA}\u{1F1F8}";
const FLAG_UNITED_STATES: &str = "\u{1F1FA}\u{1F1F8}";

/// Every emoji tile, once. A family lists the emoji it holds, so a tile that
/// belongs to several families is named in one place only.
#[rustfmt::skip]
const EMOJI: &[EmojiRow] = &[
    // Animals
    ("🐶", ["dog", "perro|m", "chien|m", "Hund|m", "cão|m", "собака|f||собаки||собакой"]),
    ("🐱", ["cat", "gato|m", "chat|m", "Katze|f", "gato|m", "кошка|f||кошки||кошкой"]),
    ("🐭", ["mouse", "ratón|m", "souris|f", "Maus|f", "rato|m", "мышь|f||мыши||мышью"]),
    ("🐰", ["rabbit", "conejo|m", "lapin|m", "Kaninchen|n", "coelho|m", "кролик|m||кролика||кроликом"]),
    ("🦊", ["fox", "zorro|m", "renard|m", "Fuchs|m", "raposa|f", "лиса|f||лисы||лисой"]),
    ("🐻", ["bear", "oso|m", "ours|m'", "Bär|m|||Bären", "urso|m", "медведь|m||медведя||медведем"]),
    ("🐼", ["panda", "panda|m", "panda|m", "Panda|m", "panda|m", "панда|f||панды||пандой"]),
    ("🐸", ["frog", "rana|f", "grenouille|f", "Frosch|m", "rã|f", "лягушка|f||лягушки||лягушкой"]),
    ("🐹", ["hamster", "hámster|m", "hamster|m", "Hamster|m", "hamster|m", "хомяк|m||хомяка||хомяком"]),
    // Fruit
    ("🍎", ["apple", "manzana|f", "pomme|f", "Apfel|m", "maçã|f", "яблоко|n||яблока||яблоком"]),
    ("🍌", ["banana", "plátano|m", "banane|f", "Banane|f", "banana|f", "банан|m||банана||бананом"]),
    ("🍇", ["grape", "uva|f", "raisin|m", "Traube|f", "uva|f", "виноград|m||винограда||виноградом"]),
    ("🍓", ["strawberry", "fresa|f", "fraise|f", "Erdbeere|f", "morango|m", "клубника|f||клубники||клубникой"]),
    ("🍊", ["orange", "naranja|f", "orange|f'", "Orange|f", "laranja|f", "апельсин|m||апельсина||апельсином"]),
    ("🍐", ["pear", "pera|f", "poire|f", "Birne|f", "pera|f", "груша|f||груши||грушей"]),
    ("🍒", ["cherry", "cereza|f", "cerise|f", "Kirsche|f", "cereja|f", "вишня|f||вишни||вишней"]),
    ("🍍", ["pineapple", "piña|f", "ananas|m'", "Ananas|f", "abacaxi|m", "ананас|m||ананаса||ананасом"]),
    ("🍉", ["watermelon", "sandía|f", "pastèque|f", "Wassermelone|f", "melancia|f", "арбуз|m||арбуза||арбузом"]),
    // Food
    ("🍕", ["pizza", "pizza|f", "pizza|f", "Pizza|f", "pizza|f", "пицца|f||пиццы||пиццей"]),
    ("🍔", ["burger", "hamburguesa|f", "hamburger|m", "Burger|m", "hambúrguer|m", "бургер|m||бургера||бургером"]),
    ("🍞", ["bread", "pan|m", "pain|m", "Brot|n", "pão|m", "хлеб|m||хлеба||хлебом"]),
    ("🧀", ["cheese", "queso|m", "fromage|m", "Käse|m", "queijo|m", "сыр|m||сыра||сыром"]),
    ("🍝", ["pasta", "pasta|f", "plat de pâtes|m", "Pasta|f", "massa|f", "паста|f||пасты||пастой"]),
    ("🥗", ["salad", "ensalada|f", "salade|f", "Salat|m", "salada|f", "салат|m||салата||салатом"]),
    ("🍣", ["sushi", "sushi|m", "sushi|m", "Sushi|n", "sushi|m", "суши|n"]),
    ("🍲", ["stew", "guiso|m", "ragoût|m", "Eintopf|m", "ensopado|m", "рагу|n"]),
    ("🥩", ["steak", "filete|m", "steak|m", "Steak|n", "bife|m", "стейк|m||стейка||стейком"]),
    // Vehicles
    ("🚗", ["car", "coche|m", "voiture|f", "Auto|n", "carro|m", "машина|f||машины||машиной"]),
    ("🚲", ["bicycle", "bicicleta|f", "vélo|m", "Fahrrad|n", "bicicleta|f", "велосипед|m||велосипеда||велосипедом"]),
    ("✈️", ["airplane", "avión|m", "avion|m'", "Flugzeug|n", "avião|m", "самолёт|m||самолёта||самолётом"]),
    ("🚂", ["train", "tren|m", "train|m", "Zug|m", "trem|m", "поезд|m||поезда||поездом"]),
    ("⛵", ["sailboat", "velero|m", "voilier|m", "Segelboot|n", "veleiro|m", "парусник|m||парусника||парусником"]),
    ("🚀", ["rocket", "cohete|m", "fusée|f", "Rakete|f", "foguete|m", "ракета|f||ракеты||ракетой"]),
    ("🚌", ["bus", "autobús|m", "bus|m", "Bus|m", "ônibus|m", "автобус|m||автобуса||автобусом"]),
    ("🛵", ["scooter", "moto|f", "scooter|m", "Roller|m", "moto|f", "скутер|m||скутера||скутером"]),
    ("🚁", ["helicopter", "helicóptero|m", "hélicoptère|m'", "Hubschrauber|m", "helicóptero|m", "вертолёт|m||вертолёта||вертолётом"]),
    // Plants
    ("🌳", ["tree", "árbol|m", "arbre|m'", "Baum|m", "árvore|f", "дерево|n||дерева||деревом"]),
    ("🌸", ["cherry blossom", "flor de cerezo|f", "fleur de cerisier|f", "Kirschblüte|f", "flor de cerejeira|f", "цветок сакуры|m||цветка сакуры||цветком сакуры"]),
    ("🍄", ["mushroom", "seta|f", "champignon|m", "Pilz|m", "cogumelo|m", "гриб|m||гриба||грибом"]),
    ("🌵", ["cactus", "cactus|m", "cactus|m", "Kaktus|m", "cacto|m", "кактус|m||кактуса||кактусом"]),
    ("🌻", ["sunflower", "girasol|m", "tournesol|m", "Sonnenblume|f", "girassol|m", "подсолнух|m||подсолнуха||подсолнухом"]),
    ("🍀", ["clover", "trébol|m", "trèfle|m", "Kleeblatt|n", "trevo|m", "клевер|m||клевера||клевером"]),
    ("🌴", ["palm tree", "palmera|f", "palmier|m", "Palme|f", "palmeira|f", "пальма|f||пальмы||пальмой"]),
    ("🌷", ["tulip", "tulipán|m", "tulipe|f", "Tulpe|f", "tulipa|f", "тюльпан|m||тюльпана||тюльпаном"]),
    ("🌹", ["rose", "rosa|f", "rose|f", "Rose|f", "rosa|f", "роза|f||розы||розой"]),
    // Weather
    ("☀️", ["sun", "sol|m", "soleil|m", "Sonne|f", "sol|m", "солнце|n||солнца||солнцем"]),
    ("☁️", ["cloud", "nube|f", "nuage|m", "Wolke|f", "nuvem|f", "облако|n||облака||облаком"]),
    ("🌧️", ["rain", "lluvia|f", "pluie|f", "Regen|m", "chuva|f", "дождь|m||дождя||дождём"]),
    ("⛈️", ["thunderstorm", "tormenta|f", "orage|m'", "Gewitter|n", "tempestade|f", "гроза|f||грозы||грозой"]),
    ("❄️", ["snowflake", "copo de nieve|m", "flocon de neige|m", "Schneeflocke|f", "floco de neve|m", "снежинка|f||снежинки||снежинкой"]),
    ("🌈", ["rainbow", "arcoíris|m", "arc-en-ciel|m'", "Regenbogen|m", "arco-íris|m", "радуга|f||радуги||радугой"]),
    ("🌪️", ["tornado", "tornado|m", "tornade|f", "Tornado|m", "tornado|m", "торнадо|n"]),
    ("💨", ["wind", "viento|m", "vent|m", "Wind|m", "vento|m", "ветер|m||ветра||ветром"]),
    ("⚡", ["lightning", "rayo|m", "éclair|m'", "Blitz|m", "raio|m", "молния|f||молнии||молнией"]),
    // Objects
    ("📚", ["book", "libro|m", "livre|m", "Buch|n", "livro|m", "книга|f||книги||книгой"]),
    ("🔑", ["key", "llave|f", "clé|f", "Schlüssel|m", "chave|f", "ключ|m||ключа||ключом"]),
    ("🎈", ["balloon", "globo|m", "ballon|m", "Luftballon|m", "balão|m", "воздушный шар|m||воздушного шара||воздушным шаром"]),
    ("🏆", ["trophy", "trofeo|m", "trophée|m", "Pokal|m", "troféu|m", "кубок|m||кубка||кубком"]),
    ("💡", ["light bulb", "bombilla|f", "ampoule|f'", "Glühbirne|f", "lâmpada|f", "лампочка|f||лампочки||лампочкой"]),
    ("✏️", ["pencil", "lápiz|m", "crayon|m", "Bleistift|m", "lápis|m", "карандаш|m||карандаша||карандашом"]),
    ("⏰", ["alarm clock", "despertador|m", "réveil|m", "Wecker|m", "despertador|m", "будильник|m||будильника||будильником"]),
    ("🧸", ["teddy bear", "osito de peluche|m", "ours en peluche|m'", "Teddybär|m|||Teddybären", "ursinho de pelúcia|m", "плюшевый мишка|m||плюшевого мишки||плюшевым мишкой"]),
    ("🎒", ["backpack", "mochila|f", "sac à dos|m", "Rucksack|m", "mochila|f", "рюкзак|m||рюкзака||рюкзаком"]),
    // Sea life
    ("🪼", ["jellyfish", "medusa|f", "méduse|f", "Qualle|f", "água-viva|f", "медуза|f||медузы||медузой"]),
    ("🐟", ["fish", "pez|m", "poisson|m", "Fisch|m", "peixe|m", "рыба|f||рыбы||рыбой"]),
    ("🐙", ["octopus", "pulpo|m", "pieuvre|f", "Oktopus|m", "polvo|m", "осьминог|m||осьминога||осьминогом"]),
    ("🦑", ["squid", "calamar|m", "calmar|m", "Kalmar|m", "lula|f", "кальмар|m||кальмара||кальмаром"]),
    ("🐬", ["dolphin", "delfín|m", "dauphin|m", "Delfin|m", "golfinho|m", "дельфин|m||дельфина||дельфином"]),
    ("🦀", ["crab", "cangrejo|m", "crabe|m", "Krabbe|f", "caranguejo|m", "краб|m||краба||крабом"]),
    ("🦈", ["shark", "tiburón|m", "requin|m", "Hai|m", "tubarão|m", "акула|f||акулы||акулой"]),
    ("🐳", ["whale", "ballena|f", "baleine|f", "Wal|m", "baleia|f", "кит|m||кита||китом"]),
    ("🦞", ["lobster", "langosta|f", "homard|m", "Hummer|m", "lagosta|f", "омар|m||омара||омаром"]),
    // Clothes
    ("👕", ["shirt", "camiseta|f", "t-shirt|m", "T-Shirt|n", "camiseta|f", "футболка|f||футболки||футболкой"]),
    ("👖", ["trousers", "pantalón|m", "pantalon|m", "Hose|f", "calça|f", "джинсы|n||джинсов||джинсами"]),
    ("🧢", ["cap", "gorra|f", "casquette|f", "Kappe|f", "boné|m", "кепка|f||кепки||кепкой"]),
    ("👟", ["sneaker", "zapatilla|f", "basket|f", "Turnschuh|m", "tênis|m", "кроссовок|m||кроссовка||кроссовком"]),
    ("🧦", ["sock", "calcetín|m", "chaussette|f", "Socke|f", "meia|f", "носок|m||носка||носком"]),
    ("🧤", ["glove", "guante|m", "gant|m", "Handschuh|m", "luva|f", "перчатка|f||перчатки||перчаткой"]),
    ("👒", ["hat", "sombrero|m", "chapeau|m", "Hut|m", "chapéu|m", "шляпа|f||шляпы||шляпой"]),
    ("🧣", ["scarf", "bufanda|f", "écharpe|f'", "Schal|m", "cachecol|m", "шарф|m||шарфа||шарфом"]),
    ("👗", ["dress", "vestido|m", "robe|f", "Kleid|n", "vestido|m", "платье|n||платья||платьем"]),
    // Weapons
    ("🗡️", ["dagger", "daga|f", "dague|f", "Dolch|m", "adaga|f", "кинжал|m||кинжала||кинжалом"]),
    ("🏹", ["bow", "arco|m", "arc|m'", "Bogen|m", "arco|m", "лук|m||лука||луком"]),
    ("⚔️", ["sword", "espada|f", "épée|f'", "Schwert|n", "espada|f", "меч|m||меча||мечом"]),
    ("🛡️", ["shield", "escudo|m", "bouclier|m", "Schild|m", "escudo|m", "щит|m||щита||щитом"]),
    ("💣", ["bomb", "bomba|f", "bombe|f", "Bombe|f", "bomba|f", "бомба|f||бомбы||бомбой"]),
    ("🔱", ["trident", "tridente|m", "trident|m", "Dreizack|m", "tridente|m", "трезубец|m||трезубца||трезубцем"]),
    ("🪃", ["boomerang", "bumerán|m", "boomerang|m", "Bumerang|m", "bumerangue|m", "бумеранг|m||бумеранга||бумерангом"]),
    ("🔫", ["water gun", "pistola de agua|f", "pistolet à eau|m", "Wasserpistole|f", "pistola de água|f", "водяной пистолет|m||водяного пистолета||водяным пистолетом"]),
    ("🪓", ["axe", "hacha|m", "hache|f", "Axt|f", "machado|m", "топор|m||топора||топором"]),
    // Birds
    ("🦆", ["duck", "pato|m", "canard|m", "Ente|f", "pato|m", "утка|f||утки||уткой"]),
    ("🦉", ["owl", "búho|m", "hibou|m", "Eule|f", "coruja|f", "сова|f||совы||совой"]),
    ("🦜", ["parrot", "loro|m", "perroquet|m", "Papagei|m", "papagaio|m", "попугай|m||попугая||попугаем"]),
    ("🦩", ["flamingo", "flamenco|m", "flamant rose|m", "Flamingo|m", "flamingo|m", "фламинго|m"]),
    ("🐧", ["penguin", "pingüino|m", "pingouin|m", "Pinguin|m", "pinguim|m", "пингвин|m||пингвина||пингвином"]),
    ("🦚", ["peacock", "pavo real|m", "paon|m", "Pfau|m", "pavão|m", "павлин|m||павлина||павлином"]),
    ("🦢", ["swan", "cisne|m", "cygne|m", "Schwan|m", "cisne|m", "лебедь|m||лебедя||лебедем"]),
    ("🕊️", ["dove", "paloma|f", "colombe|f", "Taube|f", "pomba|f", "голубь|m||голубя||голубем"]),
    ("🦅", ["eagle", "águila|m", "aigle|m'", "Adler|m", "águia|f", "орёл|m||орла||орлом"]),
    // Occupations
    (FIREFIGHTER, ["firefighter", "bombero|m", "pompier|m", "Feuerwehrmann|m", "bombeiro|m", "пожарный|m||пожарного||пожарным"]),
    (COOK, ["cook", "cocinero|m", "cuisinier|m", "Koch|m", "cozinheiro|m", "повар|m||повара||поваром"]),
    (ASTRONAUT, ["astronaut", "astronauta|m", "astronaute|m'", "Astronaut|m|||Astronauten", "astronauta|m", "космонавт|m||космонавта||космонавтом"]),
    (DOCTOR, ["doctor", "médico|m", "médecin|m", "Arzt|m", "médico|m", "врач|m||врача||врачом"]),
    (FARMER, ["farmer", "agricultor|m", "fermier|m", "Bauer|m|||Bauern", "fazendeiro|m", "фермер|m||фермера||фермером"]),
    (TEACHER, ["teacher", "maestro|m", "professeur|m", "Lehrer|m", "professor|m", "учитель|m||учителя||учителем"]),
    (MECHANIC, ["mechanic", "mecánico|m", "mécanicien|m", "Mechaniker|m", "mecânico|m", "механик|m||механика||механиком"]),
    (ARTIST, ["artist", "artista|m", "artiste|m'", "Künstler|m", "artista|m", "художник|m||художника||художником"]),
    (PILOT, ["pilot", "piloto|m", "pilote|m", "Pilot|m|||Piloten", "piloto|m", "пилот|m||пилота||пилотом"]),
    // Flags
    (FLAG_JAPAN, ["flag of Japan", "bandera de Japón|f", "drapeau du Japon|m", "Flagge Japans|f", "bandeira do Japão|f", "флаг Японии|m||флага Японии||флагом Японии"]),
    (FLAG_BRAZIL, ["flag of Brazil", "bandera de Brasil|f", "drapeau du Brésil|m", "Flagge Brasiliens|f", "bandeira do Brasil|f", "флаг Бразилии|m||флага Бразилии||флагом Бразилии"]),
    (FLAG_FRANCE, ["flag of France", "bandera de Francia|f", "drapeau de la France|m", "Flagge Frankreichs|f", "bandeira da França|f", "флаг Франции|m||флага Франции||флагом Франции"]),
    (FLAG_GERMANY, ["flag of Germany", "bandera de Alemania|f", "drapeau de l'Allemagne|m", "Flagge Deutschlands|f", "bandeira da Alemanha|f", "флаг Германии|m||флага Германии||флагом Германии"]),
    (FLAG_CANADA, ["flag of Canada", "bandera de Canadá|f", "drapeau du Canada|m", "Flagge Kanadas|f", "bandeira do Canadá|f", "флаг Канады|m||флага Канады||флагом Канады"]),
    (FLAG_UNITED_STATES, ["flag of the United States", "bandera de Estados Unidos|f", "drapeau des États-Unis|m", "Flagge der Vereinigten Staaten|f", "bandeira dos Estados Unidos|f", "флаг США|m||флага США||флагом США"]),
    (FLAG_UNITED_KINGDOM, ["flag of the United Kingdom", "bandera del Reino Unido|f", "drapeau du Royaume-Uni|m", "Flagge des Vereinigten Königreichs|f", "bandeira do Reino Unido|f", "флаг Великобритании|m||флага Великобритании||флагом Великобритании"]),
    (FLAG_INDIA, ["flag of India", "bandera de la India|f", "drapeau de l'Inde|m", "Flagge Indiens|f", "bandeira da Índia|f", "флаг Индии|m||флага Индии||флагом Индии"]),
    (FLAG_SPAIN, ["flag of Spain", "bandera de España|f", "drapeau de l'Espagne|m", "Flagge Spaniens|f", "bandeira da Espanha|f", "флаг Испании|m||флага Испании||флагом Испании"]),
    // Bugs
    ("🦋", ["butterfly", "mariposa|f", "papillon|m", "Schmetterling|m", "borboleta|f", "бабочка|f||бабочки||бабочкой"]),
    ("🐝", ["bee", "abeja|f", "abeille|f'", "Biene|f", "abelha|f", "пчела|f||пчелы||пчелой"]),
    ("🐞", ["ladybug", "mariquita|f", "coccinelle|f", "Marienkäfer|m", "joaninha|f", "божья коровка|f||божьей коровки||божьей коровкой"]),
    ("🐜", ["ant", "hormiga|f", "fourmi|f", "Ameise|f", "formiga|f", "муравей|m||муравья||муравьём"]),
    ("🕷️", ["spider", "araña|f", "araignée|f'", "Spinne|f", "aranha|f", "паук|m||паука||пауком"]),
    ("🐛", ["caterpillar", "oruga|f", "chenille|f", "Raupe|f", "lagarta|f", "гусеница|f||гусеницы||гусеницей"]),
    ("🦗", ["cricket", "grillo|m", "grillon|m", "Grille|f", "grilo|m", "сверчок|m||сверчка||сверчком"]),
    ("🦂", ["scorpion", "escorpión|m", "scorpion|m", "Skorpion|m", "escorpião|m", "скорпион|m||скорпиона||скорпионом"]),
    ("🐌", ["snail", "caracol|m", "escargot|m'", "Schnecke|f", "caracol|m", "улитка|f||улитки||улиткой"]),
    // Farm animals
    ("🐄", ["cow", "vaca|f", "vache|f", "Kuh|f", "vaca|f", "корова|f||коровы||коровой"]),
    ("🐖", ["pig", "cerdo|m", "cochon|m", "Schwein|n", "porco|m", "свинья|f||свиньи||свиньёй"]),
    ("🐑", ["sheep", "oveja|f", "mouton|m", "Schaf|n", "ovelha|f", "овца|f||овцы||овцой"]),
    ("🐔", ["chicken", "gallina|f", "poule|f", "Huhn|n", "galinha|f", "курица|f||курицы||курицей"]),
    ("🐐", ["goat", "cabra|f", "chèvre|f", "Ziege|f", "cabra|f", "коза|f||козы||козой"]),
    ("🐴", ["horse", "caballo|m", "cheval|m", "Pferd|n", "cavalo|m", "лошадь|f||лошади||лошадью"]),
    ("🦃", ["turkey", "pavo|m", "dinde|f", "Truthahn|m", "peru|m", "индюк|m||индюка||индюком"]),
    ("🐓", ["rooster", "gallo|m", "coq|m", "Hahn|m", "galo|m", "петух|m||петуха||петухом"]),
    // Wildlife
    ("🦁", ["lion", "león|m", "lion|m", "Löwe|m|||Löwen", "leão|m", "лев|m||льва||львом"]),
    ("🐯", ["tiger", "tigre|m", "tigre|m", "Tiger|m", "tigre|m", "тигр|m||тигра||тигром"]),
    ("🐘", ["elephant", "elefante|m", "éléphant|m'", "Elefant|m|||Elefanten", "elefante|m", "слон|m||слона||слоном"]),
    ("🦒", ["giraffe", "jirafa|f", "girafe|f", "Giraffe|f", "girafa|f", "жираф|m||жирафа||жирафом"]),
    ("🦓", ["zebra", "cebra|f", "zèbre|m", "Zebra|n", "zebra|f", "зебра|f||зебры||зеброй"]),
    ("🦍", ["gorilla", "gorila|m", "gorille|m", "Gorilla|m", "gorila|m", "горилла|f||гориллы||гориллой"]),
    ("🐺", ["wolf", "lobo|m", "loup|m", "Wolf|m", "lobo|m", "волк|m||волка||волком"]),
    ("🦘", ["kangaroo", "canguro|m", "kangourou|m", "Känguru|n", "canguru|m", "кенгуру|n"]),
    ("🦛", ["hippopotamus", "hipopótamo|m", "hippopotame|m'", "Nilpferd|n", "hipopótamo|m", "бегемот|m||бегемота||бегемотом"]),
    // Ungulates and more
    ("🦌", ["deer", "ciervo|m", "cerf|m", "Hirsch|m", "cervo|m", "олень|m||оленя||оленем"]),
    ("🐪", ["camel", "camello|m", "chameau|m", "Kamel|n", "camelo|m", "верблюд|m||верблюда||верблюдом"]),
    ("🦙", ["llama", "llama|f", "lama|m", "Lama|n", "lama|m", "лама|f||ламы||ламой"]),
    ("🦏", ["rhinoceros", "rinoceronte|m", "rhinocéros|m", "Nashorn|n", "rinoceronte|m", "носорог|m||носорога||носорогом"]),
    ("🐗", ["boar", "jabalí|m", "sanglier|m", "Wildschwein|n", "javali|m", "кабан|m||кабана||кабаном"]),
    ("🐃", ["water buffalo", "búfalo|m", "buffle|m", "Wasserbüffel|m", "búfalo|m", "буйвол|m||буйвола||буйволом"]),
    // Carnivores
    ("🦭", ["seal", "foca|f", "phoque|m", "Robbe|f", "foca|f", "тюлень|m||тюленя||тюленем"]),
    ("🦦", ["otter", "nutria|f", "loutre|f", "Otter|m", "lontra|f", "выдра|f||выдры||выдрой"]),
    ("🦡", ["badger", "tejón|m", "blaireau|m", "Dachs|m", "texugo|m", "барсук|m||барсука||барсуком"]),
    ("🐆", ["leopard", "leopardo|m", "léopard|m", "Leopard|m|||Leoparden", "leopardo|m", "леопард|m||леопарда||леопардом"]),
    // Mythical creatures
    ("🦄", ["unicorn", "unicornio|m", "licorne|f", "Einhorn|n", "unicórnio|m", "единорог|m||единорога||единорогом"]),
    ("🧟", ["zombie", "zombi|m", "zombie|m", "Zombie|m", "zumbi|m", "зомби|m"]),
    ("🧞", ["genie", "genio|m", "génie|m", "Dschinn|m", "gênio|m", "джинн|m||джинна||джинном"]),
    ("🐉", ["dragon", "dragón|m", "dragon|m", "Drache|m|||Drachen", "dragão|m", "дракон|m||дракона||драконом"]),
    ("🧜", ["mermaid", "sirena|f", "sirène|f", "Meerjungfrau|f", "sereia|f", "русалка|f||русалки||русалкой"]),
    ("🧛", ["vampire", "vampiro|m", "vampire|m", "Vampir|m", "vampiro|m", "вампир|m||вампира||вампиром"]),
    (PHOENIX, ["phoenix", "fénix|m", "phénix|m", "Phönix|m", "fênix|f", "феникс|m||феникса||фениксом"]),
    ("🧚", ["fairy", "hada|m", "fée|f", "Fee|f", "fada|f", "фея|f||феи||феей"]),
    ("🧙", ["wizard", "mago|m", "sorcier|m", "Zauberer|m", "mago|m", "волшебник|m||волшебника||волшебником"]),
    // Halloween
    ("🎃", ["pumpkin", "calabaza|f", "citrouille|f", "Kürbis|m", "abóbora|f", "тыква|f||тыквы||тыквой"]),
    ("👻", ["ghost", "fantasma|m", "fantôme|m", "Geist|m", "fantasma|m", "призрак|m||призрака||призраком"]),
    ("🦇", ["bat", "murciélago|m", "chauve-souris|f", "Fledermaus|f", "morcego|m", "летучая мышь|f||летучей мыши||летучей мышью"]),
    ("🕸️", ["spiderweb", "telaraña|f", "toile d'araignée|f", "Spinnennetz|n", "teia de aranha|f", "паутина|f||паутины||паутиной"]),
    ("💀", ["skull", "calavera|f", "crâne|m", "Totenkopf|m", "caveira|f", "череп|m||черепа||черепом"]),
    ("🍬", ["candy", "caramelo|m", "bonbon|m", "Bonbon|n", "doce|m", "конфета|f||конфеты||конфетой"]),
    ("🧹", ["broom", "escoba|f", "balai|m", "Besen|m", "vassoura|f", "метла|f||метлы||метлой"]),
    ("🕯️", ["candle", "vela|f", "bougie|f", "Kerze|f", "vela|f", "свеча|f||свечи||свечой"]),
    ("🔮", ["crystal ball", "bola de cristal|f", "boule de cristal|f", "Kristallkugel|f", "bola de cristal|f", "хрустальный шар|m||хрустального шара||хрустальным шаром"]),
    // Christmas
    ("🎄", ["Christmas tree", "árbol de Navidad|m", "sapin de Noël|m", "Weihnachtsbaum|m", "árvore de Natal|f", "ёлка|f||ёлки||ёлкой"]),
    ("🎅", ["Santa Claus", "Papá Noel|m", "père Noël|m", "Weihnachtsmann|m", "Papai Noel|m", "Дед Мороз|m||Деда Мороза||Дедом Морозом"]),
    ("🧝", ["elf", "elfo|m", "elfe|m'", "Elf|m|||Elfen", "elfo|m", "эльф|m||эльфа||эльфом"]),
    ("⛄", ["snowman", "muñeco de nieve|m", "bonhomme de neige|m", "Schneemann|m", "boneco de neve|m", "снеговик|m||снеговика||снеговиком"]),
    ("🎁", ["gift", "regalo|m", "cadeau|m", "Geschenk|n", "presente|m", "подарок|m||подарка||подарком"]),
    ("🔔", ["bell", "campana|f", "cloche|f", "Glocke|f", "sino|m", "колокольчик|m||колокольчика||колокольчиком"]),
    ("🌟", ["glowing star", "estrella brillante|f", "étoile brillante|f'", "leuchtender Stern|m|leuchtende Stern||leuchtenden Stern", "estrela brilhante|f", "сияющая звезда|f||сияющей звезды||сияющей звездой"]),
    ("👼", ["angel", "ángel|m", "ange|m'", "Engel|m", "anjo|m", "ангел|m||ангела||ангелом"]),
    // Winter
    ("🛷", ["sled", "trineo|m", "luge|f", "Schlitten|m", "trenó|m", "тобогган|m||тобоггана||тобогганом"]),
    ("⛸️", ["ice skate", "patín de hielo|m", "patin à glace|m", "Schlittschuh|m", "patim de gelo|m", "конёк|m||конька||коньком"]),
    ("⛷️", ["skier", "esquiador|m", "skieur|m", "Skifahrer|m", "esquiador|m", "лыжник|m||лыжника||лыжником"]),
    ("🏂", ["snowboarder", "snowboarder|m", "snowboardeur|m", "Snowboarder|m", "snowboarder|m", "сноубордист|m||сноубордиста||сноубордистом"]),
    ("🏔️", ["mountain", "montaña|f", "montagne|f", "Berg|m", "montanha|f", "гора|f||горы||горой"]),
    ("🧊", ["ice cube", "cubito de hielo|m", "glaçon|m", "Eiswürfel|m", "cubo de gelo|m", "кубик льда|m||кубика льда||кубиком льда"]),
    ("🌲", ["evergreen", "pino|m", "sapin|m", "Tanne|f", "pinheiro|m", "ель|f||ели||елью"]),
    (POLAR_BEAR, ["polar bear", "oso polar|m", "ours polaire|m'", "Eisbär|m|||Eisbären", "urso polar|m", "белый медведь|m||белого медведя||белым медведем"]),
    // Astronomy
    ("🌍", ["Earth", "Tierra|f", "Terre|f", "Erde|f", "Terra|f", "Земля|f||Земли||Землёй"]),
    ("🪐", ["planet", "planeta|m", "planète|f", "Planet|m|||Planeten", "planeta|m", "планета|f||планеты||планетой"]),
    ("☄️", ["comet", "cometa|m", "comète|f", "Komet|m|||Kometen", "cometa|m", "комета|f||кометы||кометой"]),
    ("⭐", ["star", "estrella|f", "étoile|f'", "Stern|m", "estrela|f", "звезда|f||звезды||звездой"]),
    ("🔭", ["telescope", "telescopio|m", "télescope|m", "Teleskop|n", "telescópio|m", "телескоп|m||телескопа||телескопом"]),
    ("🛰️", ["satellite", "satélite|m", "satellite|m", "Satellit|m|||Satelliten", "satélite|m", "спутник|m||спутника||спутником"]),
    ("🌌", ["galaxy", "galaxia|f", "galaxie|f", "Galaxie|f", "galáxia|f", "галактика|f||галактики||галактикой"]),
    ("🌠", ["shooting star", "estrella fugaz|f", "étoile filante|f'", "Sternschnuppe|f", "estrela cadente|f", "падающая звезда|f||падающей звезды||падающей звездой"]),
    // Moon phases
    ("🌑", ["new moon", "luna nueva|f", "nouvelle lune|f", "Neumond|m", "lua nova|f", "новолуние|n||новолуния||новолунием"]),
    ("🌒", ["waxing crescent", "luna creciente|f", "premier croissant|m", "zunehmende Sichel|f|||zunehmenden Sichel", "lua crescente|f", "растущий серп|m||растущего серпа||растущим серпом"]),
    ("🌓", ["first quarter", "cuarto creciente|m", "premier quartier|m", "erstes Viertel|n|erste Viertel||ersten Viertel", "quarto crescente|m", "первая четверть|f||первой четверти||первой четвертью"]),
    ("🌔", ["waxing gibbous", "gibosa creciente|f", "gibbeuse croissante|f", "zunehmender Mond|m|zunehmende Mond||zunehmenden Mond", "gibosa crescente|f", "растущая луна|f||растущей луны||растущей луной"]),
    ("🌕", ["full moon", "luna llena|f", "pleine lune|f", "Vollmond|m", "lua cheia|f", "полнолуние|n||полнолуния||полнолунием"]),
    ("🌖", ["waning gibbous", "gibosa menguante|f", "gibbeuse décroissante|f", "abnehmender Mond|m|abnehmende Mond||abnehmenden Mond", "gibosa minguante|f", "убывающая луна|f||убывающей луны||убывающей луной"]),
    ("🌗", ["last quarter", "cuarto menguante|m", "dernier quartier|m", "letztes Viertel|n|letzte Viertel||letzten Viertel", "quarto minguante|m", "последняя четверть|f||последней четверти||последней четвертью"]),
    ("🌘", ["waning crescent", "luna menguante|f", "dernier croissant|m", "abnehmende Sichel|f|||abnehmenden Sichel", "lua minguante|f", "убывающий серп|m||убывающего серпа||убывающим серпом"]),
    ("🌙", ["crescent moon", "media luna|f", "croissant de lune|m", "Mondsichel|f", "meia-lua|f", "полумесяц|m||полумесяца||полумесяцем"]),
    // Vegetables
    ("🥕", ["carrot", "zanahoria|f", "carotte|f", "Karotte|f", "cenoura|f", "морковь|f||моркови||морковью"]),
    ("🌽", ["corn", "maíz|m", "maïs|m", "Mais|m", "milho|m", "кукуруза|f||кукурузы||кукурузой"]),
    ("🥦", ["broccoli", "brócoli|m", "brocoli|m", "Brokkoli|m", "brócolis|m", "брокколи|f"]),
    ("🍅", ["tomato", "tomate|m", "tomate|f", "Tomate|f", "tomate|m", "помидор|m||помидора||помидором"]),
    ("🥔", ["potato", "patata|f", "pomme de terre|f", "Kartoffel|f", "batata|f", "картофель|m||картофеля||картофелем"]),
    ("🍆", ["aubergine", "berenjena|f", "aubergine|f'", "Aubergine|f", "berinjela|f", "баклажан|m||баклажана||баклажаном"]),
    ("🥒", ["cucumber", "pepino|m", "concombre|m", "Gurke|f", "pepino|m", "огурец|m||огурца||огурцом"]),
    ("🧅", ["onion", "cebolla|f", "oignon|m'", "Zwiebel|f", "cebola|f", "луковица|f||луковицы||луковицей"]),
    ("🧄", ["garlic", "ajo|m", "ail|m'", "Knoblauch|m", "alho|m", "чеснок|m||чеснока||чесноком"]),
    // Drinks
    ("☕", ["coffee", "café|m", "café|m", "Kaffee|m", "café|m", "кофе|m"]),
    ("🍵", ["tea", "té|m", "thé|m", "Tee|m", "chá|m", "чай|m||чая||чаем"]),
    ("🥛", ["milk", "leche|f", "lait|m", "Milch|f", "leite|m", "молоко|n||молока||молоком"]),
    ("🧃", ["juice", "zumo|m", "jus|m", "Saft|m", "suco|m", "сок|m||сока||соком"]),
    ("🥤", ["soda", "refresco|m", "soda|m", "Limonade|f", "refrigerante|m", "газировка|f||газировки||газировкой"]),
    ("🧋", ["bubble tea", "té de burbujas|m", "thé aux perles|m", "Bubble Tea|m", "chá de bolhas|m", "бабл-ти|m"]),
    ("🍹", ["tropical drink", "cóctel tropical|m", "cocktail tropical|m", "Cocktail|m", "coquetel tropical|m", "коктейль|m||коктейля||коктейлем"]),
    ("🍷", ["wine", "vino|m", "vin|m", "Wein|m", "vinho|m", "вино|n||вина||вином"]),
    ("🍺", ["beer", "cerveza|f", "bière|f", "Bier|n", "cerveja|f", "пиво|n||пива||пивом"]),
    // Desserts
    ("🍰", ["cake", "tarta|f", "gâteau|m", "Kuchen|m", "bolo|m", "торт|m||торта||тортом"]),
    ("🍦", ["ice cream", "helado|m", "glace|f", "Eis|n", "sorvete|m", "мороженое|n||мороженого||мороженым"]),
    ("🍫", ["chocolate", "chocolate|m", "chocolat|m", "Schokolade|f", "chocolate|m", "шоколад|m||шоколада||шоколадом"]),
    ("🍩", ["donut", "rosquilla|f", "beignet|m", "Donut|m", "rosquinha|f", "пончик|m||пончика||пончиком"]),
    ("🧁", ["cupcake", "magdalena|f", "cupcake|m", "Cupcake|m", "cupcake|m", "капкейк|m||капкейка||капкейком"]),
    ("🥧", ["pie", "pastel|m", "tarte|f", "Obstkuchen|m", "torta|f", "пирог|m||пирога||пирогом"]),
    ("🍪", ["cookie", "galleta|f", "biscuit|m", "Keks|m", "biscoito|m", "печенье|n||печенья||печеньем"]),
    ("🍭", ["lollipop", "piruleta|f", "sucette|f", "Lutscher|m", "pirulito|m", "леденец|m||леденца||леденцом"]),
    ("🍮", ["pudding", "flan|m", "flan|m", "Pudding|m", "pudim|m", "пудинг|m||пудинга||пудингом"]),
    // Breakfast
    ("🍳", ["fried egg", "huevo frito|m", "œuf au plat|m'", "Spiegelei|n", "ovo frito|m", "яичница|f||яичницы||яичницей"]),
    ("🥓", ["bacon", "beicon|m", "bacon|m", "Speck|m", "bacon|m", "бекон|m||бекона||беконом"]),
    ("🥞", ["pancake", "tortita|f", "crêpe|f", "Pfannkuchen|m", "panqueca|f", "блин|m||блина||блином"]),
    ("🧇", ["waffle", "gofre|m", "gaufre|f", "Waffel|f", "waffle|m", "вафля|f||вафли||вафлей"]),
    ("🥐", ["croissant", "cruasán|m", "croissant|m", "Croissant|n", "croissant|m", "круассан|m||круассана||круассаном"]),
    ("🍯", ["honey", "miel|f", "miel|m", "Honig|m", "mel|m", "мёд|m||мёда||мёдом"]),
    ("🧈", ["butter", "mantequilla|f", "beurre|m", "Butter|f", "manteiga|f", "масло|n||масла||маслом"]),
    // Handheld food
    ("🌭", ["hot dog", "perrito caliente|m", "hot-dog|m", "Hotdog|m", "cachorro-quente|m", "хот-дог|m||хот-дога||хот-догом"]),
    ("🌮", ["taco", "taco|m", "taco|m", "Taco|m", "taco|m", "тако|n"]),
    ("🌯", ["burrito", "burrito|m", "burrito|m", "Burrito|m", "burrito|m", "буррито|n"]),
    ("🥪", ["sandwich", "sándwich|m", "sandwich|m", "Sandwich|n", "sanduíche|m", "сэндвич|m||сэндвича||сэндвичем"]),
    ("🥙", ["kebab", "kebab|m", "kebab|m", "Döner|m", "kebab|m", "шаурма|f||шаурмы||шаурмой"]),
    ("🥨", ["pretzel", "pretzel|m", "bretzel|m", "Brezel|f", "pretzel|m", "крендель|m||кренделя||кренделем"]),
    ("🥟", ["dumpling", "empanadilla|f", "chausson|m", "Teigtasche|f", "pastel|m", "пирожок|m||пирожка||пирожком"]),
    ("🍙", ["rice ball", "bola de arroz|f", "boulette de riz|f", "Reisball|m", "bolinho de arroz|m", "рисовый шарик|m||рисового шарика||рисовым шариком"]),
    ("🍗", ["drumstick", "muslo de pollo|m", "cuisse de poulet|f", "Hähnchenkeule|f", "coxa de frango|f", "куриная ножка|f||куриной ножки||куриной ножкой"]),
    // Sports
    ("⚽", ["soccer ball", "balón de fútbol|m", "ballon de football|m", "Fußball|m", "bola de futebol|f", "футбольный мяч|m||футбольного мяча||футбольным мячом"]),
    ("🏀", ["basketball", "balón de baloncesto|m", "ballon de basket|m", "Basketball|m", "bola de basquete|f", "баскетбольный мяч|m||баскетбольного мяча||баскетбольным мячом"]),
    ("🏈", ["football", "balón de fútbol americano|m", "ballon de football américain|m", "Football|m", "bola de futebol americano|f", "мяч для американского футбола|m||мяча для американского футбола||мячом для американского футбола"]),
    ("⚾", ["baseball", "pelota de béisbol|f", "balle de baseball|f", "Baseball|m", "bola de beisebol|f", "бейсбольный мяч|m||бейсбольного мяча||бейсбольным мячом"]),
    ("🎾", ["tennis ball", "pelota de tenis|f", "balle de tennis|f", "Tennisball|m", "bola de tênis|f", "теннисный мяч|m||теннисного мяча||теннисным мячом"]),
    ("🏐", ["volleyball", "balón de voleibol|m", "ballon de volley|m", "Volleyball|m", "bola de vôlei|f", "волейбольный мяч|m||волейбольного мяча||волейбольным мячом"]),
    ("🏉", ["rugby ball", "balón de rugby|m", "ballon de rugby|m", "Rugbyball|m", "bola de rugby|f", "мяч для регби|m||мяча для регби||мячом для регби"]),
    ("🏓", ["ping-pong ball", "pelota de ping-pong|f", "balle de ping-pong|f", "Tischtennisball|m", "bola de pingue-pongue|f", "мяч для пинг-понга|m||мяча для пинг-понга||мячом для пинг-понга"]),
    ("🎱", ["billiard ball", "bola de billar|f", "boule de billard|f", "Billardkugel|f", "bola de bilhar|f", "бильярдный шар|m||бильярдного шара||бильярдным шаром"]),
    // Instruments
    ("🎸", ["guitar", "guitarra|f", "guitare|f", "Gitarre|f", "guitarra|f", "гитара|f||гитары||гитарой"]),
    ("🎹", ["piano", "piano|m", "piano|m", "Klavier|n", "piano|m", "пианино|n"]),
    ("🥁", ["drum", "tambor|m", "tambour|m", "Trommel|f", "tambor|m", "барабан|m||барабана||барабаном"]),
    ("🎺", ["trumpet", "trompeta|f", "trompette|f", "Trompete|f", "trompete|f", "труба|f||трубы||трубой"]),
    ("🎻", ["violin", "violín|m", "violon|m", "Geige|f", "violino|m", "скрипка|f||скрипки||скрипкой"]),
    ("🎷", ["saxophone", "saxofón|m", "saxophone|m", "Saxophon|n", "saxofone|m", "саксофон|m||саксофона||саксофоном"]),
    ("🪕", ["banjo", "banjo|m", "banjo|m", "Banjo|n", "banjo|m", "банджо|n"]),
    ("🪘", ["conga drum", "conga|f", "conga|f", "Conga|f", "conga|f", "конга|f||конги||конгой"]),
    ("🪗", ["accordion", "acordeón|m", "accordéon|m'", "Akkordeon|n", "acordeão|m", "аккордеон|m||аккордеона||аккордеоном"]),
    // Technology
    ("💻", ["laptop", "portátil|m", "ordinateur portable|m'", "Laptop|m", "notebook|m", "ноутбук|m||ноутбука||ноутбуком"]),
    ("📱", ["phone", "teléfono|m", "téléphone|m", "Handy|n", "celular|m", "телефон|m||телефона||телефоном"]),
    ("⌨️", ["keyboard", "teclado|m", "clavier|m", "Tastatur|f", "teclado|m", "клавиатура|f||клавиатуры||клавиатурой"]),
    ("🖱️", ["computer mouse", "ratón de ordenador|m", "souris d'ordinateur|f", "Computermaus|f", "mouse|m", "компьютерная мышь|f||компьютерной мыши||компьютерной мышью"]),
    ("🎮", ["game controller", "mando|m", "manette|f", "Controller|m", "controle|m", "геймпад|m||геймпада||геймпадом"]),
    ("📷", ["camera", "cámara|f", "appareil photo|m'", "Kamera|f", "câmera|f", "фотоаппарат|m||фотоаппарата||фотоаппаратом"]),
    ("🔋", ["battery", "batería|f", "pile|f", "Batterie|f", "bateria|f", "батарейка|f||батарейки||батарейкой"]),
    ("🤖", ["robot", "robot|m", "robot|m", "Roboter|m", "robô|m", "робот|m||робота||роботом"]),
    ("📺", ["television", "televisor|m", "téléviseur|m", "Fernseher|m", "televisão|f", "телевизор|m||телевизора||телевизором"]),
    // Health
    ("💊", ["pill", "pastilla|f", "pilule|f", "Tablette|f", "comprimido|m", "таблетка|f||таблетки||таблеткой"]),
    ("💉", ["syringe", "jeringa|f", "seringue|f", "Spritze|f", "seringa|f", "шприц|m||шприца||шприцем"]),
    ("🩺", ["stethoscope", "estetoscopio|m", "stéthoscope|m", "Stethoskop|n", "estetoscópio|m", "стетоскоп|m||стетоскопа||стетоскопом"]),
    ("🩹", ["bandage", "tirita|f", "pansement|m", "Pflaster|n", "curativo|m", "пластырь|m||пластыря||пластырем"]),
    ("🌡️", ["thermometer", "termómetro|m", "thermomètre|m", "Thermometer|n", "termômetro|m", "термометр|m||термометра||термометром"]),
    ("🦷", ["tooth", "diente|m", "dent|f", "Zahn|m", "dente|m", "зуб|m||зуба||зубом"]),
    ("🦴", ["bone", "hueso|m", "os|m'", "Knochen|m", "osso|m", "кость|f||кости||костью"]),
    ("❤️", ["heart", "corazón|m", "cœur|m", "Herz|n|||Herzen", "coração|m", "сердце|n||сердца||сердцем"]),
    ("🧠", ["brain", "cerebro|m", "cerveau|m", "Gehirn|n", "cérebro|m", "мозг|m||мозга||мозгом"]),
    // Faces
    ("😍", ["heart-eyes face", "cara enamorada|f", "visage amoureux|m", "verliebtes Gesicht|n|verliebte Gesicht||verliebten Gesicht", "rosto apaixonado|m", "влюблённое лицо|n||влюблённого лица||влюблённым лицом"]),
    ("😎", ["sunglasses face", "cara con gafas de sol|f", "visage à lunettes de soleil|m", "Gesicht mit Sonnenbrille|n", "rosto de óculos escuros|m", "лицо в тёмных очках|n||лица в тёмных очках||лицом в тёмных очках"]),
    ("😡", ["angry face", "cara enfadada|f", "visage en colère|m", "wütendes Gesicht|n|wütende Gesicht||wütenden Gesicht", "rosto zangado|m", "сердитое лицо|n||сердитого лица||сердитым лицом"]),
    ("😴", ["sleeping face", "cara dormida|f", "visage endormi|m", "schlafendes Gesicht|n|schlafende Gesicht||schlafenden Gesicht", "rosto adormecido|m", "спящее лицо|n||спящего лица||спящим лицом"]),
    ("😱", ["screaming face", "cara de terror|f", "visage terrifié|m", "schreiendes Gesicht|n|schreiende Gesicht||schreienden Gesicht", "rosto apavorado|m", "кричащее лицо|n||кричащего лица||кричащим лицом"]),
    ("🤔", ["thinking face", "cara pensativa|f", "visage pensif|m", "nachdenkliches Gesicht|n|nachdenkliche Gesicht||nachdenklichen Gesicht", "rosto pensativo|m", "задумчивое лицо|n||задумчивого лица||задумчивым лицом"]),
    ("😂", ["laughing face", "cara de risa|f", "visage rieur|m", "lachendes Gesicht|n|lachende Gesicht||lachenden Gesicht", "rosto risonho|m", "смеющееся лицо|n||смеющегося лица||смеющимся лицом"]),
    ("🤓", ["nerd face", "cara de empollón|f", "visage de geek|m", "Strebergesicht|n", "rosto de nerd|m", "лицо ботаника|n||лица ботаника||лицом ботаника"]),
    ("😇", ["angel face", "cara de ángel|f", "visage d'ange|m", "Engelsgesicht|n", "rosto de anjo|m", "лицо ангела|n||лица ангела||лицом ангела"]),
    // Cat faces
    ("😻", ["heart-eyes cat", "gato enamorado|m", "chat amoureux|m", "verliebte Katze|f|||verliebten Katze", "gato apaixonado|m", "влюблённая кошка|f||влюблённой кошки||влюблённой кошкой"]),
    ("🙀", ["scared cat", "gato asustado|m", "chat effrayé|m", "erschrockene Katze|f|||erschrockenen Katze", "gato assustado|m", "испуганная кошка|f||испуганной кошки||испуганной кошкой"]),
    ("😿", ["crying cat", "gato lloroso|m", "chat en pleurs|m", "weinende Katze|f|||weinenden Katze", "gato choroso|m", "плачущая кошка|f||плачущей кошки||плачущей кошкой"]),
    ("😾", ["grumpy cat", "gato enfadado|m", "chat grincheux|m", "wütende Katze|f|||wütenden Katze", "gato zangado|m", "сердитая кошка|f||сердитой кошки||сердитой кошкой"]),
    ("😹", ["laughing cat", "gato risueño|m", "chat rieur|m", "lachende Katze|f|||lachenden Katze", "gato risonho|m", "смеющаяся кошка|f||смеющейся кошки||смеющейся кошкой"]),
    ("😽", ["kissing cat", "gato besucón|m", "chat qui embrasse|m", "küssende Katze|f|||küssenden Katze", "gato beijoqueiro|m", "целующая кошка|f||целующей кошки||целующей кошкой"]),
    ("😼", ["smirking cat", "gato burlón|m", "chat narquois|m", "grinsende Katze|f|||grinsenden Katze", "gato maroto|m", "ухмыляющаяся кошка|f||ухмыляющейся кошки||ухмыляющейся кошкой"]),
    ("😺", ["smiling cat", "gato sonriente|m", "chat souriant|m", "lächelnde Katze|f|||lächelnden Katze", "gato sorridente|m", "улыбающаяся кошка|f||улыбающейся кошки||улыбающейся кошкой"]),
    ("😸", ["beaming cat", "gato radiante|m", "chat radieux|m", "strahlende Katze|f|||strahlenden Katze", "gato radiante|m", "сияющая кошка|f||сияющей кошки||сияющей кошкой"]),
    // Hand gestures
    ("👍", ["thumbs up", "pulgar arriba|m", "pouce levé|m", "Daumen hoch|m", "polegar para cima|m", "большой палец вверх|m||большого пальца вверх||большим пальцем вверх"]),
    ("✌️", ["peace sign", "signo de la victoria|m", "signe de la victoire|m", "Victory-Zeichen|n", "sinal da vitória|m", "знак победы|m||знака победы||знаком победы"]),
    ("👌", ["OK sign", "gesto de OK|m", "signe OK|m", "OK-Zeichen|n", "sinal de OK|m", "жест «окей»|m||жеста «окей»||жестом «окей»"]),
    ("✊", ["fist", "puño|m", "poing|m", "Faust|f", "punho|m", "кулак|m||кулака||кулаком"]),
    ("🤘", ["rock sign", "gesto de rock|m", "signe du rock|m", "Metal-Zeichen|n", "sinal do rock|m", "жест рокера|m||жеста рокера||жестом рокера"]),
    ("👋", ["waving hand", "mano que saluda|f", "main qui salue|f", "winkende Hand|f|||winkenden Hand", "mão acenando|f", "машущая рука|f||машущей руки||машущей рукой"]),
    ("☝️", ["pointing finger", "dedo índice|m", "index|m'", "Zeigefinger|m", "dedo indicador|m", "указательный палец|m||указательного пальца||указательным пальцем"]),
    ("🤙", ["shaka sign", "gesto shaka|m", "signe shaka|m", "Shaka-Zeichen|n", "sinal de hang loose|m", "жест «шака»|m||жеста «шака»||жестом «шака»"]),
    ("👎", ["thumbs down", "pulgar abajo|m", "pouce baissé|m", "Daumen runter|m", "polegar para baixo|m", "большой палец вниз|m||большого пальца вниз||большим пальцем вниз"]),
    // Night out
    ("🪩", ["disco ball", "bola de discoteca|f", "boule à facettes|f", "Discokugel|f", "bola de discoteca|f", "диско-шар|m||диско-шара||диско-шаром"]),
    ("🥂", ["champagne toast", "brindis|m", "coupe de champagne|f", "Sektglas|n", "brinde|m", "бокал шампанского|m||бокала шампанского||бокалом шампанского"]),
    ("🥴", ["drunk face", "cara de borracho|f", "visage ivre|m", "betrunkenes Gesicht|n|betrunkene Gesicht||betrunkenen Gesicht", "rosto bêbado|m", "пьяное лицо|n||пьяного лица||пьяным лицом"]),
    ("🤢", ["queasy face", "cara de náuseas|f", "visage nauséeux|m", "grünes Gesicht|n|grüne Gesicht||grünen Gesicht", "rosto enjoado|m", "позеленевшее лицо|n||позеленевшего лица||позеленевшим лицом"]),
    ("🤮", ["puking face", "cara de vómito|f", "visage qui vomit|m", "kotzendes Gesicht|n|kotzende Gesicht||kotzenden Gesicht", "rosto vomitando|m", "блюющее лицо|n||блюющего лица||блюющим лицом"]),
    (DIZZY_FACE, ["dizzy face", "cara mareada|f", "visage étourdi|m", "schwindliges Gesicht|n|schwindlige Gesicht||schwindligen Gesicht", "rosto tonto|m", "одуревшее лицо|n||одуревшего лица||одуревшим лицом"]),
    ("🚕", ["taxi", "taxi|m", "taxi|m", "Taxi|n", "táxi|m", "такси|n"]),
    ("🛌", ["bed", "cama|f", "lit|m", "Bett|n", "cama|f", "кровать|f||кровати||кроватью"]),
    ("🤕", ["hungover face", "cara de resaca|f", "visage bandé|m", "verkatertes Gesicht|n|verkaterte Gesicht||verkaterten Gesicht", "rosto de ressaca|m", "лицо с похмелья|n||лица с похмелья||лицом с похмелья"]),
    // Amusement park
    ("🎢", ["roller coaster", "montaña rusa|f", "grand huit|m", "Achterbahn|f", "montanha-russa|f", "горка|f||горки||горкой"]),
    ("🎡", ["Ferris wheel", "noria|f", "grande roue|f", "Riesenrad|n", "roda-gigante|f", "колесо обозрения|n||колеса обозрения||колесом обозрения"]),
    ("🎠", ["carousel", "tiovivo|m", "manège|m", "Karussell|n", "carrossel|m", "карусель|f||карусели||каруселью"]),
    ("🎪", ["circus tent", "carpa de circo|f", "chapiteau|m", "Zirkuszelt|n", "tenda de circo|f", "цирковой шатёр|m||циркового шатра||цирковым шатром"]),
    ("🎟️", ["ticket", "entrada|f", "ticket|m", "Eintrittskarte|f", "ingresso|m", "билет|m||билета||билетом"]),
    ("🍿", ["popcorn", "cubo de palomitas|m", "pop-corn|m", "Popcorn|n", "pipoca|f", "попкорн|m||попкорна||попкорном"]),
    ("🤡", ["clown", "payaso|m", "clown|m", "Clown|m", "palhaço|m", "клоун|m||клоуна||клоуном"]),
    ("🎯", ["target", "diana|f", "cible|f", "Zielscheibe|f", "alvo|m", "мишень|f||мишени||мишенью"]),
    ("🎆", ["firework", "fuego artificial|m", "feu d'artifice|m", "Feuerwerk|n", "fogo de artifício|m", "фейерверк|m||фейерверка||фейерверком"]),
    // Office
    ("📎", ["paperclip", "clip|m", "trombone|m", "Büroklammer|f", "clipe de papel|m", "скрепка|f||скрепки||скрепкой"]),
    ("🖨️", ["printer", "impresora|f", "imprimante|f'", "Drucker|m", "impressora|f", "принтер|m||принтера||принтером"]),
    ("📌", ["pushpin", "chincheta|f", "punaise|f", "Reißzwecke|f", "tachinha|f", "кнопка|f||кнопки||кнопкой"]),
    ("📁", ["folder", "carpeta|f", "dossier|m", "Ordner|m", "pasta|f", "папка|f||папки||папкой"]),
    ("💼", ["briefcase", "maletín|m", "mallette|f", "Aktenkoffer|m", "maleta|f", "портфель|m||портфеля||портфелем"]),
    ("📊", ["bar chart", "gráfico|m", "graphique|m", "Balkendiagramm|n", "gráfico|m", "диаграмма|f||диаграммы||диаграммой"]),
    ("📅", ["calendar", "calendario|m", "calendrier|m", "Kalender|m", "calendário|m", "календарь|m||календаря||календарём"]),
    ("🗑️", ["wastebasket", "papelera|f", "corbeille|f", "Papierkorb|m", "lixeira|f", "корзина|f||корзины||корзиной"]),
    ("🪑", ["chair", "silla|f", "chaise|f", "Stuhl|m", "cadeira|f", "стул|m||стула||стулом"]),
    // Street signs
    ("🛑", ["stop sign", "señal de stop|f", "panneau stop|m", "Stoppschild|n", "placa de pare|f", "знак «стоп»|m||знака «стоп»||знаком «стоп»"]),
    ("🚦", ["traffic light", "semáforo|m", "feu tricolore|m", "Ampel|f", "semáforo|m", "светофор|m||светофора||светофором"]),
    ("🚧", ["roadblock", "barrera de obras|f", "barrière de chantier|f", "Absperrung|f", "barreira de obras|f", "дорожное ограждение|n||дорожного ограждения||дорожным ограждением"]),
    ("⚠️", ["warning sign", "señal de advertencia|f", "panneau d'avertissement|m", "Warnschild|n", "placa de advertência|f", "предупреждающий знак|m||предупреждающего знака||предупреждающим знаком"]),
    ("🚸", ["children crossing sign", "señal de cruce escolar|f", "panneau de passage d'enfants|m", "Kinderschild|n", "placa de travessia escolar|f", "знак «дети»|m||знака «дети»||знаком «дети»"]),
    ("🅿️", ["parking sign", "señal de aparcamiento|f", "panneau de parking|m", "Parkschild|n", "placa de estacionamento|f", "знак парковки|m||знака парковки||знаком парковки"]),
    ("🚏", ["bus stop", "parada de autobús|f", "arrêt de bus|m'", "Bushaltestelle|f", "ponto de ônibus|m", "автобусная остановка|f||автобусной остановки||автобусной остановкой"]),
    ("🚳", ["no bicycles sign", "señal de bicicletas prohibidas|f", "panneau interdit aux vélos|m", "Fahrradverbotsschild|n", "placa de proibido bicicletas|f", "знак «без велосипедов»|m||знака «без велосипедов»||знаком «без велосипедов»"]),
    ("⛔", ["no entry sign", "señal de prohibido el paso|f", "panneau sens interdit|m", "Einfahrtsverbotsschild|n", "placa de entrada proibida|f", "знак «въезд запрещён»|m||знака «въезд запрещён»||знаком «въезд запрещён»"]),
];

/// The themed emoji sets, in the order a player sees them. Each is one family
/// of at least nine tiles, and a player turns each on or off by itself.
#[rustfmt::skip]
const THEMES: &[(&str, &[&str])] = &[
    ("animals", &["🐶", "🐱", "🐭", "🐰", "🦊", "🐻", "🐼", "🐸", "🐹"]),
    ("fruit", &["🍎", "🍌", "🍇", "🍓", "🍊", "🍐", "🍒", "🍍", "🍉"]),
    ("food", &["🍕", "🍔", "🍞", "🧀", "🍝", "🥗", "🍣", "🍲", "🥩"]),
    ("vehicles", &["🚗", "🚲", "✈️", "🚂", "⛵", "🚀", "🚌", "🛵", "🚁"]),
    ("plants", &["🌳", "🌸", "🍄", "🌵", "🌻", "🍀", "🌴", "🌷", "🌹"]),
    ("weather", &["☀️", "☁️", "🌧️", "⛈️", "❄️", "🌈", "🌪️", "💨", "⚡"]),
    ("objects", &["📚", "🔑", "🎈", "🏆", "💡", "✏️", "⏰", "🧸", "🎒"]),
    ("sea", &["🪼", "🐟", "🐙", "🦑", "🐬", "🦀", "🦈", "🐳", "🦞"]),
    ("clothes", &["👕", "👖", "🧢", "👟", "🧦", "🧤", "👒", "🧣", "👗"]),
    ("weapons", &["🗡️", "🏹", "⚔️", "🛡️", "💣", "🔱", "🪃", "🔫", "🪓"]),
    ("birds", &["🦆", "🦉", "🦜", "🦩", "🐧", "🦚", "🦢", "🕊️", "🦅"]),
    ("occupations", &[FIREFIGHTER, COOK, ASTRONAUT, DOCTOR, FARMER, TEACHER, MECHANIC, ARTIST, PILOT]),
    // No two may look alike at tile size, which rules out Mexico and Italy beside France.
    ("flags", &[FLAG_JAPAN, FLAG_BRAZIL, FLAG_UNITED_STATES, FLAG_FRANCE, FLAG_CANADA, FLAG_GERMANY, FLAG_INDIA, FLAG_SPAIN, FLAG_UNITED_KINGDOM]),
    ("bugs", &["🦋", "🐝", "🐞", "🐜", "🕷️", "🐛", "🦗", "🦂", "🐌"]),
    ("farm", &["🐄", "🐖", "🐑", "🐔", "🐐", "🐴", "🦆", "🦃", "🐓"]),
    ("wildlife", &["🦁", "🐯", "🐘", "🦒", "🦓", "🦍", "🐺", "🦘", "🦛"]),
    ("ungulates", &["🐴", "🦌", "🐪", "🦙", "🦒", "🦓", "🦏", "🐗", "🐃"]),
    ("herbivores", &["🐘", "🦒", "🦓", "🐄", "🐑", "🦌", "🐰", "🐼", "🐪"]),
    ("carnivores", &["🦁", "🐯", "🐺", "🐆", "🦭", "🦦", POLAR_BEAR, "🦊", "🦡"]),
    ("mythical", &["🦄", "🧟", "🧞", "🧛", "🐉", "🧜", PHOENIX, "🧚", "🧙"]),
    ("halloween", &["🎃", "👻", "🦇", "🕸️", "💀", "🍬", "🧹", "🕯️", "🔮"]),
    ("christmas", &["🎄", "🎅", "🧝", "⛄", "🎁", "🔔", "🦌", "🌟", "👼"]),
    ("winter", &["🛷", "⛸️", "⛷️", "🏂", "🏔️", "🧊", "🌲", "🐧", POLAR_BEAR]),
    ("astronomy", &["☀️", "🌍", "🪐", "☄️", "⭐", "🔭", "🛰️", "🌌", "🌠"]),
    ("moon-phases", &["🌑", "🌒", "🌓", "🌔", "🌕", "🌖", "🌗", "🌘", "🌙"]),
    ("vegetables", &["🥕", "🌽", "🥦", "🍅", "🥔", "🍆", "🥒", "🧅", "🧄"]),
    ("drinks", &["☕", "🍵", "🥛", "🧃", "🥤", "🧋", "🍹", "🍷", "🍺"]),
    ("desserts", &["🍰", "🍦", "🍫", "🍩", "🧁", "🥧", "🍪", "🍭", "🍮"]),
    ("breakfast", &["🍳", "🥓", "🥞", "🧇", "🥐", "🍞", "🍌", "🍯", "🧈"]),
    ("handheld", &["🌭", "🌮", "🌯", "🥪", "🥙", "🥨", "🥟", "🍙", "🍗"]),
    ("sports", &["⚽", "🏀", "🏈", "⚾", "🎾", "🏐", "🏉", "🏓", "🎱"]),
    ("music", &["🎸", "🎹", "🥁", "🎺", "🎻", "🎷", "🪗", "🪕", "🪘"]),
    ("technology", &["💻", "📱", "⌨️", "🖱️", "🎮", "📷", "🔋", "🤖", "📺"]),
    ("health", &["💊", "💉", "🩺", "🩹", "🌡️", "🦷", "🦴", "❤️", "🧠"]),
    ("faces", &["😍", "😎", "😡", "😴", "😱", "🤔", "😂", "🤓", "😇"]),
    ("cat-faces", &["😻", "🙀", "😿", "😾", "😹", "😽", "😼", "😺", "😸"]),
    ("hands", &["👍", "✌️", "👌", "✊", "🤘", "👋", "☝️", "🤙", "👎"]),
    // Told in order, from the first dance to the morning after.
    ("night-out", &["🪩", "🥂", "🥴", "🤢", "🤮", DIZZY_FACE, "🚕", "🛌", "🤕"]),
    ("amusement-park", &["🎢", "🎡", "🎠", "🎪", "🎟️", "🍿", "🤡", "🎯", "🎆"]),
    ("office", &["📎", "🖨️", "📌", "📁", "💼", "📊", "📅", "🗑️", "🪑"]),
    ("street-signs", &["🛑", "🚦", "🚧", "⚠️", "🚸", "🅿️", "🚏", "🚳", "⛔"]),
];

/// Identifiers of every built-in tile set, in display order: themed emoji sets
/// followed by the colored shapes set.
pub(crate) const BUILTIN_IDS: &[&str] = &[
    "animals",
    "fruit",
    "food",
    "vehicles",
    "plants",
    "weather",
    "objects",
    "sea",
    "clothes",
    "weapons",
    "birds",
    "occupations",
    "flags",
    "bugs",
    "farm",
    "wildlife",
    "ungulates",
    "herbivores",
    "carnivores",
    "mythical",
    "halloween",
    "christmas",
    "winter",
    "astronomy",
    "moon-phases",
    "vegetables",
    "drinks",
    "desserts",
    "breakfast",
    "handheld",
    "sports",
    "music",
    "technology",
    "health",
    "faces",
    "cat-faces",
    "hands",
    "night-out",
    "amusement-park",
    "office",
    "street-signs",
    "shapes",
];

fn emoji_tile(glyph: &str) -> Option<TileDef> {
    EMOJI
        .iter()
        .find(|(g, _)| *g == glyph)
        .map(|(g, specs)| TileDef {
            art: Art::Emoji((*g).to_string()),
            names: names_of(specs),
        })
}

/// The emoji tile sets: one per theme, each a single family.
pub(crate) fn emoji_sets() -> Vec<TileSet> {
    THEMES
        .iter()
        .map(|(id, glyphs)| TileSet {
            version: SCHEMA_VERSION,
            id: (*id).to_string(),
            families: vec![family(
                id,
                glyphs.iter().filter_map(|g| emoji_tile(g)).collect(),
            )],
        })
        .collect()
}

/// A shape and its noun in every language, as name specs.
#[rustfmt::skip]
const SHAPES: [(Shape, Specs); 9] = [
    (Shape::Circle, ["circle", "círculo|m", "cercle|m", "Kreis|m", "círculo|m", "круг|m||круга||кругом"]),
    (Shape::Square, ["square", "cuadrado|m", "carré|m", "Quadrat|n", "quadrado|m", "квадрат|m||квадрата||квадратом"]),
    (Shape::Triangle, ["triangle", "triángulo|m", "triangle|m", "Dreieck|n", "triângulo|m", "треугольник|m||треугольника||треугольником"]),
    (Shape::Diamond, ["diamond", "rombo|m", "losange|m", "Raute|f", "losango|m", "ромб|m||ромба||ромбом"]),
    (Shape::Pentagon, ["pentagon", "pentágono|m", "pentagone|m", "Fünfeck|n", "pentágono|m", "пятиугольник|m||пятиугольника||пятиугольником"]),
    (Shape::Hexagon, ["hexagon", "hexágono|m", "hexagone|m'", "Sechseck|n", "hexágono|m", "шестиугольник|m||шестиугольника||шестиугольником"]),
    (Shape::Star, ["star", "estrella|f", "étoile|f'", "Stern|m", "estrela|f", "звезда|f||звезды||звездой"]),
    (Shape::Cross, ["cross", "cruz|f", "croix|f", "Kreuz|n", "cruz|f", "крест|m||креста||крестом"]),
    (Shape::Semicircle, ["semicircle", "semicírculo|m", "demi-cercle|m", "Halbkreis|m", "semicírculo|m", "полукруг|m||полукруга||полукругом"]),
];

/// How a color is said in each language.
struct Hue {
    color: Color,
    english: &'static str,
    /// Spanish masculine and feminine.
    spanish: (&'static str, &'static str),
    /// French masculine and feminine.
    french: (&'static str, &'static str),
    /// The German stem, to which the ending for the case is added.
    german: &'static str,
    /// Portuguese masculine and feminine.
    portuguese: (&'static str, &'static str),
    /// The Russian stem, and whether it is a soft stem (синий).
    russian: (&'static str, bool),
}

#[rustfmt::skip]
const HUES: [Hue; Color::ALL.len()] = [
    Hue { color: Color::Red, english: "red", spanish: ("rojo", "roja"), french: ("rouge", "rouge"), german: "rot", portuguese: ("vermelho", "vermelha"), russian: ("красн", false) },
    Hue { color: Color::Blue, english: "blue", spanish: ("azul", "azul"), french: ("bleu", "bleue"), german: "blau", portuguese: ("azul", "azul"), russian: ("син", true) },
    Hue { color: Color::Green, english: "green", spanish: ("verde", "verde"), french: ("vert", "verte"), german: "grün", portuguese: ("verde", "verde"), russian: ("зелён", false) },
    Hue { color: Color::Orange, english: "orange", spanish: ("naranja", "naranja"), french: ("orange", "orange"), german: "orangefarben", portuguese: ("laranja", "laranja"), russian: ("оранжев", false) },
    Hue { color: Color::Purple, english: "purple", spanish: ("morado", "morada"), french: ("violet", "violette"), german: "violett", portuguese: ("roxo", "roxa"), russian: ("фиолетов", false) },
    Hue { color: Color::Yellow, english: "yellow", spanish: ("amarillo", "amarilla"), french: ("jaune", "jaune"), german: "gelb", portuguese: ("amarelo", "amarela"), russian: ("жёлт", false) },
];

fn plain_forms(text: &str) -> Forms {
    Forms {
        nominative: text.to_string(),
        genitive: text.to_string(),
        dative: text.to_string(),
        instrumental: text.to_string(),
    }
}

/// A noun and its adjective after it, the adjective agreeing in gender
/// (Spanish, French, Portuguese).
fn noun_then_adjective(noun: &Name, (masculine, feminine): (&str, &str)) -> Name {
    let adjective = if noun.gender == Gender::Feminine {
        feminine
    } else {
        masculine
    };
    let text = format!("{} {adjective}", noun.text);
    Name {
        forms: plain_forms(&text),
        text,
        ..noun.clone()
    }
}

/// German: the adjective stands before the noun and takes the ending of the
/// case and gender. By itself it is strong (roter Kreis); after the definite
/// article it is weak, -e in the nominative and -en in the dative.
fn german_shape(noun: &Name, stem: &str) -> Name {
    let strong = match noun.gender {
        Gender::Masculine => "er",
        Gender::Feminine => "e",
        Gender::Neuter => "es",
    };
    let text = format!("{stem}{strong} {}", noun.text);
    Name {
        forms: Forms {
            nominative: format!("{stem}e {}", noun.forms.nominative),
            genitive: text.clone(),
            dative: format!("{stem}en {}", noun.forms.dative),
            instrumental: text.clone(),
        },
        text,
        ..noun.clone()
    }
}

/// Russian: the adjective agrees with the noun in gender and case, and the
/// noun takes its own case form.
fn russian_shape(noun: &Name, (stem, soft): (&str, bool)) -> Name {
    let feminine = noun.gender == Gender::Feminine;
    // Nominative, genitive and instrumental endings, by gender (masculine or
    // feminine; no shape is neuter).
    let (nom_end, gen_end, ins_end) = match (soft, feminine) {
        (false, false) => ("ый", "ого", "ым"),
        (false, true) => ("ая", "ой", "ой"),
        (true, false) => ("ий", "его", "им"),
        (true, true) => ("яя", "ей", "ей"),
    };
    Name {
        text: format!("{stem}{nom_end} {}", noun.text),
        forms: Forms {
            nominative: format!("{stem}{nom_end} {}", noun.forms.nominative),
            genitive: format!("{stem}{gen_end} {}", noun.forms.genitive),
            dative: format!("{stem}{nom_end} {}", noun.forms.dative),
            instrumental: format!("{stem}{ins_end} {}", noun.forms.instrumental),
        },
        ..noun.clone()
    }
}

fn shape_names(specs: &Specs, hue: &Hue) -> Names {
    let [english, spanish, french, german, portuguese, russian] = specs.map(spec);
    let english_text = format!("{} {}", hue.english, english.text);
    Names {
        english: Name {
            forms: plain_forms(&english_text),
            text: english_text,
            ..english
        },
        spanish: noun_then_adjective(&spanish, hue.spanish),
        french: noun_then_adjective(&french, hue.french),
        german: german_shape(&german, hue.german),
        portuguese: noun_then_adjective(&portuguese, hue.portuguese),
        russian: russian_shape(&russian, hue.russian),
    }
}

/// The colored shapes tile set: one family per color.
pub(crate) fn shape_set() -> TileSet {
    let families = HUES
        .iter()
        .map(|hue| {
            let tiles = SHAPES
                .iter()
                .map(|(shape, specs)| TileDef {
                    art: Art::Shape(*shape, hue.color),
                    names: shape_names(specs, hue),
                })
                .collect();
            family(hue.color.id(), tiles)
        })
        .collect();
    TileSet {
        version: SCHEMA_VERSION,
        id: "shapes".to_string(),
        families,
    }
}

#[cfg(test)]
mod tests {
    use super::{emoji_tile, EMOJI, HUES, THEMES};
    use crate::tiles::Color;

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_shape_color_has_a_hue_entry() {
        let colors: Vec<Color> = HUES.iter().map(|h| h.color).collect();
        assert_eq!(colors.as_slice(), Color::ALL);
    }

    #[test]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn every_theme_glyph_is_defined_and_every_emoji_row_is_used() {
        for (id, glyphs) in THEMES {
            for glyph in *glyphs {
                assert!(
                    emoji_tile(glyph).is_some(),
                    "theme {id} references undefined emoji {glyph:?}"
                );
            }
        }
        for (glyph, _) in EMOJI {
            assert!(
                THEMES.iter().any(|(_, glyphs)| glyphs.contains(glyph)),
                "unused emoji row {glyph:?}"
            );
        }
    }
}
