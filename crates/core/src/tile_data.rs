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

#[rustfmt::skip]
const ANIMALS: [EmojiRow; 8] = [
    ("🐶", ["dog", "perro|m", "chien|m", "Hund|m", "cão|m", "собака|f||собаки||собакой"]),
    ("🐱", ["cat", "gato|m", "chat|m", "Katze|f", "gato|m", "кошка|f||кошки||кошкой"]),
    ("🐭", ["mouse", "ratón|m", "souris|f", "Maus|f", "rato|m", "мышь|f||мыши||мышью"]),
    ("🐰", ["rabbit", "conejo|m", "lapin|m", "Kaninchen|n", "coelho|m", "кролик|m||кролика||кроликом"]),
    ("🦊", ["fox", "zorro|m", "renard|m", "Fuchs|m", "raposa|f", "лиса|f||лисы||лисой"]),
    ("🐻", ["bear", "oso|m", "ours|m'", "Bär|m|||Bären", "urso|m", "медведь|m||медведя||медведем"]),
    ("🐼", ["panda", "panda|m", "panda|m", "Panda|m", "panda|m", "панда|f||панды||пандой"]),
    ("🐸", ["frog", "rana|f", "grenouille|f", "Frosch|m", "rã|f", "лягушка|f||лягушки||лягушкой"]),
];

#[rustfmt::skip]
const FRUIT: [EmojiRow; 8] = [
    ("🍎", ["apple", "manzana|f", "pomme|f", "Apfel|m", "maçã|f", "яблоко|n||яблока||яблоком"]),
    ("🍌", ["banana", "plátano|m", "banane|f", "Banane|f", "banana|f", "банан|m||банана||бананом"]),
    ("🍇", ["grape", "uva|f", "raisin|m", "Traube|f", "uva|f", "виноград|m||винограда||виноградом"]),
    ("🍓", ["strawberry", "fresa|f", "fraise|f", "Erdbeere|f", "morango|m", "клубника|f||клубники||клубникой"]),
    ("🍊", ["orange", "naranja|f", "orange|f'", "Orange|f", "laranja|f", "апельсин|m||апельсина||апельсином"]),
    ("🍐", ["pear", "pera|f", "poire|f", "Birne|f", "pera|f", "груша|f||груши||грушей"]),
    ("🍒", ["cherry", "cereza|f", "cerise|f", "Kirsche|f", "cereja|f", "вишня|f||вишни||вишней"]),
    ("🍍", ["pineapple", "piña|f", "ananas|m'", "Ananas|f", "abacaxi|m", "ананас|m||ананаса||ананасом"]),
];

#[rustfmt::skip]
const FOOD: [EmojiRow; 8] = [
    ("🍕", ["pizza", "pizza|f", "pizza|f", "Pizza|f", "pizza|f", "пицца|f||пиццы||пиццей"]),
    ("🍔", ["burger", "hamburguesa|f", "hamburger|m", "Burger|m", "hambúrguer|m", "бургер|m||бургера||бургером"]),
    ("🍞", ["bread", "pan|m", "pain|m", "Brot|n", "pão|m", "хлеб|m||хлеба||хлебом"]),
    ("🧀", ["cheese", "queso|m", "fromage|m", "Käse|m", "queijo|m", "сыр|m||сыра||сыром"]),
    ("🍩", ["donut", "rosquilla|f", "beignet|m", "Donut|m", "rosquinha|f", "пончик|m||пончика||пончиком"]),
    ("🍪", ["cookie", "galleta|f", "biscuit|m", "Keks|m", "biscoito|m", "печенье|n||печенья||печеньем"]),
    ("🥕", ["carrot", "zanahoria|f", "carotte|f", "Karotte|f", "cenoura|f", "морковь|f||моркови||морковью"]),
    ("🌽", ["corn", "maíz|m", "maïs|m", "Mais|m", "milho|m", "кукуруза|f||кукурузы||кукурузой"]),
];

#[rustfmt::skip]
const VEHICLES: [EmojiRow; 8] = [
    ("🚗", ["car", "coche|m", "voiture|f", "Auto|n", "carro|m", "машина|f||машины||машиной"]),
    ("🚲", ["bicycle", "bicicleta|f", "vélo|m", "Fahrrad|n", "bicicleta|f", "велосипед|m||велосипеда||велосипедом"]),
    ("✈️", ["airplane", "avión|m", "avion|m'", "Flugzeug|n", "avião|m", "самолёт|m||самолёта||самолётом"]),
    ("🚂", ["train", "tren|m", "train|m", "Zug|m", "trem|m", "поезд|m||поезда||поездом"]),
    ("⛵", ["sailboat", "velero|m", "voilier|m", "Segelboot|n", "veleiro|m", "парусник|m||парусника||парусником"]),
    ("🚀", ["rocket", "cohete|m", "fusée|f", "Rakete|f", "foguete|m", "ракета|f||ракеты||ракетой"]),
    ("🚌", ["bus", "autobús|m", "bus|m", "Bus|m", "ônibus|m", "автобус|m||автобуса||автобусом"]),
    ("🛵", ["scooter", "moto|f", "scooter|m", "Roller|m", "moto|f", "скутер|m||скутера||скутером"]),
];

#[rustfmt::skip]
const NATURE: [EmojiRow; 8] = [
    ("🌳", ["tree", "árbol|m", "arbre|m'", "Baum|m", "árvore|f", "дерево|n||дерева||деревом"]),
    ("🌸", ["flower", "flor|f", "fleur|f", "Blume|f", "flor|f", "цветок|m||цветка||цветком"]),
    ("🍄", ["mushroom", "seta|f", "champignon|m", "Pilz|m", "cogumelo|m", "гриб|m||гриба||грибом"]),
    ("🌵", ["cactus", "cactus|m", "cactus|m", "Kaktus|m", "cacto|m", "кактус|m||кактуса||кактусом"]),
    ("⭐", ["star", "estrella|f", "étoile|f'", "Stern|m", "estrela|f", "звезда|f||звезды||звездой"]),
    ("🌙", ["moon", "luna|f", "lune|f", "Mond|m", "lua|f", "луна|f||луны||луной"]),
    ("☀️", ["sun", "sol|m", "soleil|m", "Sonne|f", "sol|m", "солнце|n||солнца||солнцем"]),
    ("❄️", ["snowflake", "copo de nieve|m", "flocon de neige|m", "Schneeflocke|f", "floco de neve|m", "снежинка|f||снежинки||снежинкой"]),
];

#[rustfmt::skip]
const OBJECTS: [EmojiRow; 8] = [
    ("⚽", ["ball", "balón|m", "ballon de football|m", "Ball|m", "bola|f", "мяч|m||мяча||мячом"]),
    ("🎸", ["guitar", "guitarra|f", "guitare|f", "Gitarre|f", "guitarra|f", "гитара|f||гитары||гитарой"]),
    ("📚", ["book", "libro|m", "livre|m", "Buch|n", "livro|m", "книга|f||книги||книгой"]),
    ("🔑", ["key", "llave|f", "clé|f", "Schlüssel|m", "chave|f", "ключ|m||ключа||ключом"]),
    ("🎈", ["balloon", "globo|m", "ballon|m", "Luftballon|m", "balão|m", "воздушный шар|m||воздушного шара||воздушным шаром"]),
    ("🎁", ["gift", "regalo|m", "cadeau|m", "Geschenk|n", "presente|m", "подарок|m||подарка||подарком"]),
    ("🔔", ["bell", "campana|f", "cloche|f", "Glocke|f", "sino|m", "колокольчик|m||колокольчика||колокольчиком"]),
    ("🏆", ["trophy", "trofeo|m", "trophée|m", "Pokal|m", "troféu|m", "кубок|m||кубка||кубком"]),
];

#[rustfmt::skip]
const SEA: [EmojiRow; 8] = [
    ("🐟", ["fish", "pez|m", "poisson|m", "Fisch|m", "peixe|m", "рыба|f||рыбы||рыбой"]),
    ("🐙", ["octopus", "pulpo|m", "pieuvre|f", "Oktopus|m", "polvo|m", "осьминог|m||осьминога||осьминогом"]),
    ("🐢", ["turtle", "tortuga|f", "tortue|f", "Schildkröte|f", "tartaruga|f", "черепаха|f||черепахи||черепахой"]),
    ("🐬", ["dolphin", "delfín|m", "dauphin|m", "Delfin|m", "golfinho|m", "дельфин|m||дельфина||дельфином"]),
    ("🦀", ["crab", "cangrejo|m", "crabe|m", "Krabbe|f", "caranguejo|m", "краб|m||краба||крабом"]),
    ("🐚", ["shell", "concha|f", "coquillage|m", "Muschel|f", "concha|f", "ракушка|f||ракушки||ракушкой"]),
    ("🦈", ["shark", "tiburón|m", "requin|m", "Hai|m", "tubarão|m", "акула|f||акулы||акулой"]),
    ("🐳", ["whale", "ballena|f", "baleine|f", "Wal|m", "baleia|f", "кит|m||кита||китом"]),
];

#[rustfmt::skip]
const CLOTHES: [EmojiRow; 8] = [
    ("👕", ["shirt", "camiseta|f", "t-shirt|m", "T-Shirt|n", "camiseta|f", "футболка|f||футболки||футболкой"]),
    ("👖", ["trousers", "pantalón|m", "pantalon|m", "Hose|f", "calça|f", "джинсы|n||джинсов||джинсами"]),
    ("🧢", ["cap", "gorra|f", "casquette|f", "Kappe|f", "boné|m", "кепка|f||кепки||кепкой"]),
    ("👟", ["sneaker", "zapatilla|f", "basket|f", "Turnschuh|m", "tênis|m", "кроссовок|m||кроссовка||кроссовком"]),
    ("🧦", ["sock", "calcetín|m", "chaussette|f", "Socke|f", "meia|f", "носок|m||носка||носком"]),
    ("🧤", ["glove", "guante|m", "gant|m", "Handschuh|m", "luva|f", "перчатка|f||перчатки||перчаткой"]),
    ("👒", ["hat", "sombrero|m", "chapeau|m", "Hut|m", "chapéu|m", "шляпа|f||шляпы||шляпой"]),
    ("🧣", ["scarf", "bufanda|f", "écharpe|f'", "Schal|m", "cachecol|m", "шарф|m||шарфа||шарфом"]),
];

fn emoji_family(id: &str, rows: &[EmojiRow]) -> Family {
    family(
        id,
        rows.iter()
            .map(|(glyph, specs)| TileDef {
                art: Art::Emoji((*glyph).to_string()),
                names: names_of(specs),
            })
            .collect(),
    )
}

/// The emoji tile set.
pub(crate) fn emoji_set() -> TileSet {
    TileSet {
        version: SCHEMA_VERSION,
        id: "emoji".to_string(),
        families: vec![
            emoji_family("animals", &ANIMALS),
            emoji_family("fruit", &FRUIT),
            emoji_family("food", &FOOD),
            emoji_family("vehicles", &VEHICLES),
            emoji_family("nature", &NATURE),
            emoji_family("objects", &OBJECTS),
            emoji_family("sea", &SEA),
            emoji_family("clothes", &CLOTHES),
        ],
    }
}

/// A shape and its noun in every language, as name specs.
#[rustfmt::skip]
const SHAPES: [(Shape, Specs); 8] = [
    (Shape::Circle, ["circle", "círculo|m", "cercle|m", "Kreis|m", "círculo|m", "круг|m||круга||кругом"]),
    (Shape::Square, ["square", "cuadrado|m", "carré|m", "Quadrat|n", "quadrado|m", "квадрат|m||квадрата||квадратом"]),
    (Shape::Triangle, ["triangle", "triángulo|m", "triangle|m", "Dreieck|n", "triângulo|m", "треугольник|m||треугольника||треугольником"]),
    (Shape::Diamond, ["diamond", "rombo|m", "losange|m", "Raute|f", "losango|m", "ромб|m||ромба||ромбом"]),
    (Shape::Pentagon, ["pentagon", "pentágono|m", "pentagone|m", "Fünfeck|n", "pentágono|m", "пятиугольник|m||пятиугольника||пятиугольником"]),
    (Shape::Hexagon, ["hexagon", "hexágono|m", "hexagone|m'", "Sechseck|n", "hexágono|m", "шестиугольник|m||шестиугольника||шестиугольником"]),
    (Shape::Star, ["star", "estrella|f", "étoile|f'", "Stern|m", "estrela|f", "звезда|f||звезды||звездой"]),
    (Shape::Cross, ["cross", "cruz|f", "croix|f", "Kreuz|n", "cruz|f", "крест|m||креста||крестом"]),
];

/// How a color is said in each language.
struct Hue {
    color: Color,
    family: &'static str,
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
const HUES: [Hue; 6] = [
    Hue { color: Color::Red, family: "red", english: "red", spanish: ("rojo", "roja"), french: ("rouge", "rouge"), german: "rot", portuguese: ("vermelho", "vermelha"), russian: ("красн", false) },
    Hue { color: Color::Blue, family: "blue", english: "blue", spanish: ("azul", "azul"), french: ("bleu", "bleue"), german: "blau", portuguese: ("azul", "azul"), russian: ("син", true) },
    Hue { color: Color::Green, family: "green", english: "green", spanish: ("verde", "verde"), french: ("vert", "verte"), german: "grün", portuguese: ("verde", "verde"), russian: ("зелён", false) },
    Hue { color: Color::Orange, family: "orange", english: "orange", spanish: ("naranja", "naranja"), french: ("orange", "orange"), german: "orangefarben", portuguese: ("laranja", "laranja"), russian: ("оранжев", false) },
    Hue { color: Color::Purple, family: "purple", english: "purple", spanish: ("morado", "morada"), french: ("violet", "violette"), german: "violett", portuguese: ("roxo", "roxa"), russian: ("фиолетов", false) },
    Hue { color: Color::Yellow, family: "yellow", english: "yellow", spanish: ("amarillo", "amarilla"), french: ("jaune", "jaune"), german: "gelb", portuguese: ("amarelo", "amarela"), russian: ("жёлт", false) },
];

/// A noun and its adjective after it, the adjective agreeing in gender
/// (Spanish, French, Portuguese).
fn noun_then_adjective(noun: &Name, (masculine, feminine): (&str, &str)) -> Name {
    let adjective = if noun.gender == Gender::Feminine {
        feminine
    } else {
        masculine
    };
    Name {
        text: format!("{} {adjective}", noun.text),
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
    let with = |ending: &str| format!("{stem}{ending} {}", noun.text);
    Name {
        text: with(strong),
        forms: Forms {
            nominative: with("e"),
            dative: with("en"),
            ..noun.forms.clone()
        },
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
    Names {
        english: Name {
            text: format!("{} {}", hue.english, english.text),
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
            family(hue.family, tiles)
        })
        .collect();
    TileSet {
        version: SCHEMA_VERSION,
        id: "shapes".to_string(),
        families,
    }
}
