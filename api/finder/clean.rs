//! Turns the hand written `recorrido` of a route into a list of stops.

use regex::Regex;
use serde::Serialize;
use std::sync::LazyLock;

#[derive(Serialize, Debug, PartialEq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Street,
    Bridge,
    Roundabout,
    Turnaround,
    Note,
    Place,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Stop {
    pub name: String,
    pub kind: Kind,
}

#[derive(Serialize, Debug, Default)]
pub struct Itinerary {
    pub stops: Vec<Stop>,
    /// Text of the alternative ending some routes have
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub alternate: Vec<Stop>,
}

/// Mistakes found in the source, applied on the upper cased text
const TYPOS: [(&str, &str); 17] = [
    ("ISAN LUIS", "SAN LUIS"),
    ("CARREA ", "CARRERA "),
    ("TO,AR", "TOMAR"),
    ("M ISMO", "MISMO"),
    ("GLORITA", "GLORIETA"),
    ("GRACIA CADENA", "GARCÍA CADENA"),
    ("GARCIA CADENA", "GARCÍA CADENA"),
    ("BOULEVAR ", "BOULEVARD "),
    ("MIRADO DE", "MIRADOR DE"),
    ("DEL LLAMO", "DEL LLANO"),
    ("GALÁN.L", "GALÁN"),
    ("VÍAL", "VIAL"),
    ("VIA ", "VÍA "),
    ("CHIMITA", "CHIMITÁ"),
    ("CAMPOHERMOSO", "CAMPO HERMOSO"),
    ("CENTROABASTOS", "CENTRO ABASTOS"),
    ("VILLA ALÉGRIA", "VILLA ALEGRÍA"),
];

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("valid pattern")
}

/// Abbreviations and spacing, in order
static REWRITES: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    vec![
        (regex(r"\s+"), " "),
        (regex(r"\b(AVDA|AV)\b\.?"), "AVENIDA"),
        (regex(r"\bPTE\b\.?"), "PUENTE"),
        (regex(r"(\bC\.C\.|\bCC\b)"), "CENTRO COMERCIAL"),
        (regex(r"ª"), "A"),
        // CARRERA15 -> CARRERA 15
        (regex(r"\b(CALLE|CARRERA|DIAGONAL)(\d)"), "$1 $2"),
        // CARRERA 32 A -> CARRERA 32A, but not "CARRERA 44 A LA CARRETERA"
        (regex(r"\b(CALLE|CARRERA) (\d+) ([A-G])$"), "$1 $2$3"),
    ]
});

/// Two streets written without the hyphen between them: "CALLE 36 CALLE 35"
static TWO_STREETS: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"^((?:CALLE|CARRERA) \d+[A-Z]?) ((?:CALLE|CARRERA) \d+[A-Z]?)$")
});

static STREET: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"^(CALLE|CARRERA|DIAGONAL|TRANSVERSAL|AVENIDA|AUTOPISTA|ANILLO|VÍA|PARALELA|BOULEVARD|CARRETERA)\b")
});

static NOTE: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"^(A|AL|PARA|POR|Y|CON|DONDE|HASTA|SALIR|INICIO|CONTINUAR|CONTINUANDO|ALTERNANDO|GIRA|REGRESO|DIRECTO|RETORNANDO) ")
});

fn kind(name: &str) -> Kind {
    if NOTE.is_match(name) {
        Kind::Note
    } else if name.starts_with("RETORN") {
        Kind::Turnaround
    } else if name.starts_with("GLORIETA") {
        Kind::Roundabout
    } else if ["PUENTE ", "VIADUCTO ", "INTERCAMBIADOR", "DEPRIMIDO "].iter().any(|p| name.starts_with(p)) {
        Kind::Bridge
    } else if STREET.is_match(name) {
        Kind::Street
    } else {
        Kind::Place
    }
}

/// "CENTRO COMERCIAL DE LA CUESTA" -> "Centro Comercial de la Cuesta"
fn title_case(text: &str) -> String {
    text.split(' ')
        .enumerate()
        .map(|(i, word)| {
            let lower = word.to_lowercase();
            if i > 0 && ["de", "del", "la", "el", "los", "las", "a", "al", "con", "y", "por", "en"].contains(&lower.as_str()) {
                return lower;
            }
            if word == "UIS" || word == "II" || word.starts_with(|c: char| c.is_ascii_digit()) {
                return word.to_string();
            }
            let mut letters = lower.chars();
            letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn stops(text: &str) -> Vec<Stop> {
    let mut found: Vec<Stop> = Vec::new();

    // Hyphens of any length separate stops, parentheses enclose extra places
    for piece in text.split(['-', '–', '—', '(', ')']) {
        let mut name = piece.trim().to_string();
        for (pattern, replacement) in REWRITES.iter() {
            name = pattern.replace_all(&name, *replacement).into_owned();
        }
        // A space is added so that typos ending in one also match the last word
        name.push(' ');
        for (wrong, right) in TYPOS {
            name = name.replace(wrong, right);
        }
        let name = name.trim_matches([' ', '.', ',', ';', ':']);

        let names = match TWO_STREETS.captures(name) {
            Some(two) => vec![two[1].to_string(), two[2].to_string()],
            None => vec![name.to_string()],
        };
        for name in names.into_iter().filter(|n| !n.is_empty()) {
            let stop = Stop { kind: kind(&name), name: title_case(&name) };
            if found.last() != Some(&stop) {
                found.push(stop);
            }
        }
    }
    found
}

pub fn clean(recorrido: &str) -> Itinerary {
    let upper = recorrido.to_uppercase();
    let (main, alternate) = upper.split_once("DESTINO ALTERNO").unwrap_or((&upper, ""));
    Itinerary { stops: stops(main), alternate: stops(alternate) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<String> {
        clean(text).stops.into_iter().map(|s| s.name).collect()
    }

    #[test]
    fn splits_and_drops_empty_pieces() {
        assert_eq!(names("GALÁN - - CALLE 45 – CARRERA 9."), ["Galán", "Calle 45", "Carrera 9"]);
    }

    #[test]
    fn repairs_typos_and_spacing() {
        assert_eq!(
            names("CARREA 18 - CARRERA15 - CARRERA 32 A - CARRERA 22ª - AV. LA ROSITA -ISAN LUIS)"),
            ["Carrera 18", "Carrera 15", "Carrera 32A", "Carrera 22A", "Avenida la Rosita", "San Luis"]
        );
    }

    #[test]
    fn splits_streets_missing_the_hyphen() {
        assert_eq!(names("CALLE 36 CALLE 35"), ["Calle 36", "Calle 35"]);
    }

    #[test]
    fn keeps_the_alternate_apart() {
        let route = clean("CALLE 26 - DESTINO ALTERNO: COLSEGUROS - MIRAMAR");
        assert_eq!(route.stops.len(), 1);
        assert_eq!(route.alternate.len(), 2);
    }
}
